//! The recovery code: 30 characters with typo detection
//! ([the code](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#the-code)).
//!
//! 150 bits = `code_version` (2 bits, 0) ‖ `secret` (128 random bits) ‖ `check` (20 bits), written as 30 Crockford
//! base32 characters, highest bits first. `check` is the first 20 bits of
//! `SHA-256(lp("kafkade/v1/recovery-check") ‖ code_version u8 ‖ secret)`.

use crate::derive::lp;
use crate::{CodeError, CryptError, random};
use core::fmt;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const QR_PREFIX: &str = "KAFKADE:R:";
const SYMBOLS: usize = 30;

/// A recovery code. The secret is wiped when this is dropped, and `Debug` never shows it.
pub struct RecoveryCode {
    secret: Zeroizing<[u8; 16]>,
}

/// Two codes are equal when their secrets are, compared in constant time (spec 012, O3).
impl PartialEq for RecoveryCode {
    fn eq(&self, other: &RecoveryCode) -> bool {
        bool::from(self.secret.as_ref().ct_eq(other.secret.as_ref()))
    }
}

impl Eq for RecoveryCode {}

impl RecoveryCode {
    /// Makes a new code from the system's random source.
    pub fn generate() -> Result<RecoveryCode, CryptError> {
        let mut secret = Zeroizing::new([0u8; 16]);
        random::fill(secret.as_mut())?;
        Ok(RecoveryCode { secret })
    }

    /// Reads a code a person typed: spaces and dashes are ignored, any case is accepted, `O` reads as `0`, and `I`
    /// or `L` as `1`.
    pub fn read_typed(text: &str) -> Result<RecoveryCode, CodeError> {
        let mut symbols = Zeroizing::new(Vec::with_capacity(SYMBOLS));
        for c in text.chars() {
            if c == ' ' || c == '-' {
                continue;
            }
            let c = match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                other => other,
            };
            let value = symbol_value(c).ok_or(CodeError::CheckTheCode)?;
            symbols.push(value);
        }
        if symbols.len() != SYMBOLS {
            return Err(CodeError::CheckTheCode);
        }
        decode(&symbols)
    }

    /// Reads the text of a recovery QR code: exactly `KAFKADE:R:` and 30 capitals, with none of the typing leniency.
    pub fn read_qr(text: &str) -> Result<RecoveryCode, CodeError> {
        let body = text
            .strip_prefix(QR_PREFIX)
            .ok_or(CodeError::NotARecoveryCode)?;
        if body.len() != SYMBOLS {
            return Err(CodeError::NotARecoveryCode);
        }
        let mut symbols = Zeroizing::new(Vec::with_capacity(SYMBOLS));
        for c in body.chars() {
            symbols.push(symbol_value(c).ok_or(CodeError::NotARecoveryCode)?);
        }
        decode(&symbols)
    }

    /// The code as a person sees it: six groups of five, joined by dashes. Show it, then drop it.
    pub fn display(&self) -> Zeroizing<String> {
        let symbols = encode(&self.secret);
        let mut out = Zeroizing::new(String::with_capacity(35));
        for (i, chunk) in symbols.chunks(5).enumerate() {
            if i > 0 {
                out.push('-');
            }
            out.extend(chunk.iter().map(|&v| ALPHABET[usize::from(v)] as char));
        }
        out
    }

    /// The text of the recovery QR code: `KAFKADE:R:` and the 30 characters in capitals.
    pub fn qr_text(&self) -> Zeroizing<String> {
        let symbols = encode(&self.secret);
        let mut out = Zeroizing::new(String::with_capacity(40));
        out.push_str(QR_PREFIX);
        out.extend(symbols.iter().map(|&v| ALPHABET[usize::from(v)] as char));
        out
    }

    pub(crate) fn secret(&self) -> &[u8; 16] {
        &self.secret
    }
}

impl fmt::Debug for RecoveryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryCode([redacted])")
    }
}

fn symbol_value(c: char) -> Option<u8> {
    let c = u8::try_from(c).ok()?;
    ALPHABET.iter().position(|&a| a == c).map(|i| i as u8)
}

fn check_bits(version: u8, secret: &[u8; 16]) -> u32 {
    let mut input = Vec::with_capacity(26 + 1 + 1 + 16);
    lp(&mut input, b"kafkade/v1/recovery-check");
    input.push(version);
    input.extend_from_slice(secret);
    let digest = Sha256::digest(&input);
    (u32::from(digest[0]) << 12) | (u32::from(digest[1]) << 4) | (u32::from(digest[2]) >> 4)
}

/// The 150 bits, highest first, as 30 five-bit symbols.
fn encode(secret: &[u8; 16]) -> Zeroizing<[u8; SYMBOLS]> {
    let check = check_bits(0, secret);
    let bit = |i: usize| -> u8 {
        if i < 2 {
            0
        } else if i < 130 {
            let j = i - 2;
            (secret[j / 8] >> (7 - j % 8)) & 1
        } else {
            ((check >> (19 - (i - 130))) & 1) as u8
        }
    };
    let mut out = Zeroizing::new([0u8; SYMBOLS]);
    for (s, symbol) in out.iter_mut().enumerate() {
        *symbol = (0..5).fold(0, |acc, b| (acc << 1) | bit(5 * s + b));
    }
    out
}

fn decode(symbols: &[u8]) -> Result<RecoveryCode, CodeError> {
    let bit = |i: usize| -> u8 { (symbols[i / 5] >> (4 - i % 5)) & 1 };
    let version = (bit(0) << 1) | bit(1);
    if version != 0 {
        return Err(CodeError::NewerAppNeeded);
    }
    let mut secret = Zeroizing::new([0u8; 16]);
    for j in 0..128 {
        secret[j / 8] |= bit(2 + j) << (7 - j % 8);
    }
    let check = (130..150).fold(0u32, |acc, i| (acc << 1) | u32::from(bit(i)));
    if !bool::from(check.ct_eq(&check_bits(version, &secret))) {
        return Err(CodeError::TypingError);
    }
    Ok(RecoveryCode { secret })
}
