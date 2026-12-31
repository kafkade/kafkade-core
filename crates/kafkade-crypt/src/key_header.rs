//! The Protected key header: the vault key wrapped once for the password and once for the recovery code
//! ([Protected: the key header](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#protected-the-key-header)).
//!
//! ```text
//! "KHDR" ‖ version u8 ‖ policy u8 = 2 ‖ lp(app_id) ‖ library_id[16] ‖ key_version u32
//!        ‖ revision u32 ‖ commit[16] ‖ parent[16] ‖ created_ms u64
//!        ‖ password slot ‖ recovery slot ‖ mac[32]
//! ```
//!
//! Fields named in the slots' associated data keep the widths this layout gives them (spec 004, plan revision 4).

use crate::derive::{self, derive, lp};
use crate::keys::PROTECTED_KEY_VERSION;
use crate::password::{self, HashingSettings, NewPassword, Password};
use crate::{AppId, CryptError, LibraryId, RecoveryCode, VaultKey, random};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use core::fmt;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

const MARKER: &[u8; 4] = b"KHDR";
const VERSION: u8 = 0;
const POLICY_PROTECTED: u8 = 2;
const CONTENTS_LEN: usize = 4 + 4 + 4 + 32 + 24 + 48;
const RECOVERY_LEN: usize = 4 + 24 + 48;
const MAC_LABEL: &[u8] = b"kafkade/v1/key-header";
const PASSWORD_SLOT_LABEL: &[u8] = b"kafkade/v1/password-slot";
const RECOVERY_SLOT_LABEL: &[u8] = b"kafkade/v1/recovery-slot";

type HmacSha256 = Hmac<Sha256>;

/// The highest `revision` and its `commit` a device has seen. The app keeps it, in the database and in a
/// device-only Keychain item, and updates it only after an unlock of that header succeeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Remembered {
    /// The highest revision seen.
    pub revision: u32,
    /// That revision's commit.
    pub commit: [u8; 16],
}

/// A key header's password slot settings: its Argon2id settings and its salt. Neither is secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasswordSettings {
    pub settings: HashingSettings,
    pub salt: [u8; 32],
}

/// A new Protected vault, from [`create_vault`].
pub struct NewVault {
    /// The vault key. Keep it in a device-only Keychain item.
    pub vault_key: VaultKey,
    /// The library's id.
    pub library_id: LibraryId,
    /// The key header, in its complete form.
    pub header: KeyHeader,
    /// The recovery code. Show it once, have the person type it back, then drop it.
    pub code: RecoveryCode,
}

/// A key header, in its complete or recovery-only form.
///
/// Reading checks structure only: its library id, revision and commit aren't trusted until an unlock of this
/// header succeeds. Unlocking doesn't check for rollback; call [`KeyHeader::check_not_older`] and
/// [`KeyHeader::check_builds_on`].
#[derive(Clone, PartialEq, Eq)]
pub struct KeyHeader {
    app_id: Vec<u8>,
    library_id: [u8; 16],
    revision: u32,
    commit: [u8; 16],
    parent: [u8; 16],
    created_ms: u64,
    password_made_at: u32,
    password_hash: [u8; 32],
    password_contents: Option<[u8; CONTENTS_LEN]>,
    recovery_slot: [u8; RECOVERY_LEN],
    mac: [u8; 32],
}

impl fmt::Debug for KeyHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyHeader")
            .field("revision", &self.revision)
            .field("complete", &self.password_contents.is_some())
            .finish_non_exhaustive()
    }
}

/// Makes a new Protected vault: a vault key, a library id, a recovery code and the complete key header, with both
/// slots made at revision 1. `created_ms` is the time now, from the app.
pub fn create_vault(
    app: &AppId,
    password: &NewPassword,
    settings: HashingSettings,
    created_ms: u64,
) -> Result<NewVault, CryptError> {
    let library_id = LibraryId::generate()?;
    let vault_key = VaultKey::generate()?;
    let code = RecoveryCode::generate()?;
    let commit = random_array::<16>()?;
    let salt = random_array::<32>()?;
    let password_nonce = random_array::<24>()?;
    let recovery_nonce = random_array::<24>()?;

    let library = *library_id.as_bytes();
    let contents = password_contents(
        app,
        &library,
        1,
        &vault_key,
        password.as_bytes(),
        settings,
        &salt,
        &password_nonce,
    )?;
    let mut header = KeyHeader {
        app_id: app.as_bytes().to_vec(),
        library_id: library,
        revision: 1,
        commit,
        parent: [0; 16],
        created_ms,
        password_made_at: 1,
        password_hash: Sha256::digest(contents).into(),
        password_contents: Some(contents),
        recovery_slot: recovery_slot(app, &library, 1, &vault_key, code.secret(), &recovery_nonce)?,
        mac: [0; 32],
    };
    header.mac = header.mac_with(&vault_key, app);
    Ok(NewVault {
        vault_key,
        library_id,
        header,
        code,
    })
}

impl KeyHeader {
    /// Reads a key header in either form, from this device or the synced Keychain item.
    pub fn read(bytes: &[u8], app: &AppId) -> Result<KeyHeader, CryptError> {
        Self::parse(bytes, app)
    }

    /// Reads a key header that came from the cloud. It must be the recovery-only form (K6).
    pub fn read_from_cloud(bytes: &[u8], app: &AppId) -> Result<KeyHeader, CryptError> {
        let header = Self::parse(bytes, app)?;
        if header.password_contents.is_some() {
            return Err(CryptError::PasswordInCloudForm);
        }
        Ok(header)
    }

    /// The bytes of the form this header holds.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.body(true);
        out.extend_from_slice(&self.mac);
        out
    }

    /// The recovery-only form: the only one that may go to the cloud. Same `mac` as the complete form.
    pub fn recovery_only(&self) -> Vec<u8> {
        let mut out = self.body(false);
        out.extend_from_slice(&self.mac);
        out
    }

    /// Whether this is the complete form, with the password slot's contents.
    pub fn is_complete(&self) -> bool {
        self.password_contents.is_some()
    }

    /// The library's id. Untrusted until an unlock of this header succeeds.
    pub fn library_id(&self) -> LibraryId {
        LibraryId::from_bytes(self.library_id)
    }

    /// The header's revision. Untrusted until an unlock of this header succeeds.
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// The header's commit. Untrusted until an unlock of this header succeeds.
    pub fn commit(&self) -> [u8; 16] {
        self.commit
    }

    /// Unlocks with the password. A wrong password, a changed or foreign slot and a bad `mac` all give
    /// `UnlockFailed` (K2 to K4). The hashing settings and the slot's hash are checked before any hashing.
    pub fn unlock_with_password(
        &self,
        app: &AppId,
        password: &Password,
    ) -> Result<VaultKey, CryptError> {
        self.check_app(app)?;
        let contents = self
            .password_contents
            .as_ref()
            .ok_or(CryptError::NeedsCompleteHeader)?;
        let (settings, salt, nonce, wrapped) = split_contents(contents);
        password::check(settings.m_kib, settings.t, settings.p)?;
        let hash: [u8; 32] = Sha256::digest(contents).into();
        if !bool::from(hash.ct_eq(&self.password_hash)) {
            return Err(CryptError::UnlockFailed);
        }
        let password_key = argon2id(password.as_bytes(), salt, settings)?;
        let wrap = derive(
            password_key.as_ref(),
            &self.library_id,
            derive::PASSWORD_WRAP,
            app,
            &PROTECTED_KEY_VERSION.to_be_bytes(),
        );
        let aad = password_aad(app, &self.library_id, self.password_made_at, settings, salt);
        let vault_key = open(&wrap, nonce, &aad, wrapped).ok_or(CryptError::UnlockFailed)?;
        self.verify_mac(&vault_key, app)
            .map_err(|_| CryptError::UnlockFailed)?;
        Ok(vault_key)
    }

    /// Unlocks with the recovery code. A wrong or older code, a changed or foreign recovery slot and a bad `mac`
    /// all give `CodeDoesntOpen` (C4, C8, K4).
    pub fn unlock_with_code(
        &self,
        app: &AppId,
        code: &RecoveryCode,
    ) -> Result<VaultKey, CryptError> {
        self.check_app(app)?;
        let (made_at, nonce, wrapped) = split_recovery(&self.recovery_slot);
        let wrap = derive(
            code.secret(),
            &self.library_id,
            derive::RECOVERY_WRAP,
            app,
            &PROTECTED_KEY_VERSION.to_be_bytes(),
        );
        let aad = recovery_aad(app, &self.library_id, made_at);
        let vault_key = open(&wrap, nonce, &aad, wrapped).ok_or(CryptError::CodeDoesntOpen)?;
        self.verify_mac(&vault_key, app)
            .map_err(|_| CryptError::CodeDoesntOpen)?;
        Ok(vault_key)
    }

    /// Refuses this header if it is older than the one the device remembers, or the same revision with another
    /// commit (K5).
    pub fn check_not_older(&self, remembered: &Remembered) -> Result<(), CryptError> {
        if self.revision < remembered.revision
            || (self.revision == remembered.revision && self.commit != remembered.commit)
        {
            return Err(CryptError::RolledBack);
        }
        Ok(())
    }

    /// Refuses this header as a change unless it builds on `current`: same library, `parent` equal to its commit,
    /// and the revision one higher (K9).
    pub fn check_builds_on(&self, current: &KeyHeader) -> Result<(), CryptError> {
        if self.library_id != current.library_id
            || self.parent != current.commit
            || Some(self.revision) != current.revision.checked_add(1)
        {
            return Err(CryptError::NotCurrent);
        }
        Ok(())
    }

    /// A new header with a new password slot and the recovery slot unchanged. Works from either form and always
    /// returns the complete form. `UnlockFailed` if `vault_key` isn't this header's.
    pub fn with_new_password(
        &self,
        app: &AppId,
        vault_key: &VaultKey,
        password: &NewPassword,
        settings: HashingSettings,
        changed_ms: u64,
    ) -> Result<KeyHeader, CryptError> {
        self.check_app(app)?;
        self.verify_mac(vault_key, app)
            .map_err(|_| CryptError::UnlockFailed)?;
        let revision = self.next_revision()?;
        let commit = random_array::<16>()?;
        let salt = random_array::<32>()?;
        let nonce = random_array::<24>()?;
        let contents = password_contents(
            app,
            &self.library_id,
            revision,
            vault_key,
            password.as_bytes(),
            settings,
            &salt,
            &nonce,
        )?;
        let mut header = KeyHeader {
            revision,
            commit,
            parent: self.commit,
            created_ms: changed_ms,
            password_made_at: revision,
            password_hash: Sha256::digest(contents).into(),
            password_contents: Some(contents),
            ..self.clone()
        };
        header.mac = header.mac_with(vault_key, app);
        Ok(header)
    }

    /// A new header with a new recovery code, and the password slot unchanged. Needs the complete form.
    /// `UnlockFailed` if `vault_key` isn't this header's.
    pub fn with_new_code(
        &self,
        app: &AppId,
        vault_key: &VaultKey,
        changed_ms: u64,
    ) -> Result<(KeyHeader, RecoveryCode), CryptError> {
        self.check_app(app)?;
        if self.password_contents.is_none() {
            return Err(CryptError::NeedsCompleteHeader);
        }
        self.verify_mac(vault_key, app)
            .map_err(|_| CryptError::UnlockFailed)?;
        let revision = self.next_revision()?;
        let code = RecoveryCode::generate()?;
        let commit = random_array::<16>()?;
        let nonce = random_array::<24>()?;
        let mut header = KeyHeader {
            revision,
            commit,
            parent: self.commit,
            created_ms: changed_ms,
            recovery_slot: recovery_slot(
                app,
                &self.library_id,
                revision,
                vault_key,
                code.secret(),
                &nonce,
            )?,
            ..self.clone()
        };
        header.mac = header.mac_with(vault_key, app);
        Ok((header, code))
    }

    fn next_revision(&self) -> Result<u32, CryptError> {
        self.revision.checked_add(1).ok_or(CryptError::LimitReached)
    }

    /// Checks the header with a vault key the app already holds, such as one read from the Keychain after Face ID:
    /// its `mac`, and for a complete header the password slot's hash, as unlocking and joining do. Accepts only the
    /// header `vault_key` and `app` made; another key, another app or any change gives the one refusal,
    /// [`CryptError::UnlockFailed`]. It doesn't check for rollback: call [`KeyHeader::check_not_older`] and
    /// [`KeyHeader::check_builds_on`] (spec 012, O1).
    pub fn verify(&self, vault_key: &VaultKey, app: &AppId) -> Result<(), CryptError> {
        self.check_app(app).map_err(|_| CryptError::UnlockFailed)?;
        self.verify_mac(vault_key, app)
            .map_err(|_| CryptError::UnlockFailed)?;
        if let Some(contents) = &self.password_contents {
            let hash: [u8; 32] = Sha256::digest(contents).into();
            if !bool::from(hash.ct_eq(&self.password_hash)) {
                return Err(CryptError::UnlockFailed);
            }
        }
        Ok(())
    }

    /// The password slot's hashing settings and salt, as the header holds them; `None` for a recovery-only header.
    /// Trust them only after [`KeyHeader::verify`] or an unlock has accepted this header; unlocking also refuses
    /// settings outside the format's limits. The salt isn't secret (spec 012, O2).
    pub fn password_settings(&self) -> Option<PasswordSettings> {
        self.password_contents.as_ref().map(|contents| {
            let (settings, salt, _, _) = split_contents(contents);
            PasswordSettings {
                settings,
                salt: salt.try_into().expect("32 bytes"),
            }
        })
    }

    fn check_app(&self, app: &AppId) -> Result<(), CryptError> {
        if self.app_id == app.as_bytes() {
            Ok(())
        } else {
            Err(CryptError::NotThisApp)
        }
    }

    fn parse(bytes: &[u8], app: &AppId) -> Result<KeyHeader, CryptError> {
        if bytes.get(..4) != Some(MARKER.as_slice()) {
            return Err(CryptError::Unreadable);
        }
        if let Some(&version) = bytes.get(4)
            && version > VERSION
        {
            return Err(CryptError::Unsupported);
        }
        let mut r = Reader { bytes, pos: 4 };
        let version = r.u8()?;
        let policy = r.u8()?;
        let app_len = usize::from(r.u8()?);
        let app_id = r.take(app_len)?.to_vec();
        let library_id = r.array::<16>()?;
        let key_version = r.u32()?;
        let revision = r.u32()?;
        let commit = r.array::<16>()?;
        let parent = r.array::<16>()?;
        let created_ms = r.u64()?;
        let password_made_at = r.u32()?;
        let password_hash = r.array::<32>()?;
        let password_contents = match r.u8()? {
            0 => None,
            1 => Some(r.array::<CONTENTS_LEN>()?),
            _ => return Err(CryptError::Unreadable),
        };
        let recovery_slot = r.array::<RECOVERY_LEN>()?;
        let mac = r.array::<32>()?;
        if r.pos != bytes.len() || version != VERSION {
            return Err(CryptError::Unreadable);
        }
        if policy != POLICY_PROTECTED || app_id != app.as_bytes() {
            return Err(CryptError::NotThisApp);
        }
        if key_version != PROTECTED_KEY_VERSION
            || revision == 0
            || (revision == 1 && parent != [0; 16])
        {
            return Err(CryptError::Unreadable);
        }
        Ok(KeyHeader {
            app_id,
            library_id,
            revision,
            commit,
            parent,
            created_ms,
            password_made_at,
            password_hash,
            password_contents,
            recovery_slot,
            mac,
        })
    }

    /// The header without `mac`, in the complete form if `complete` and the contents are there.
    fn body(&self, complete: bool) -> Vec<u8> {
        let mut out = Vec::with_capacity(256);
        out.extend_from_slice(MARKER);
        out.push(VERSION);
        out.push(POLICY_PROTECTED);
        lp(&mut out, &self.app_id);
        out.extend_from_slice(&self.library_id);
        out.extend_from_slice(&PROTECTED_KEY_VERSION.to_be_bytes());
        out.extend_from_slice(&self.revision.to_be_bytes());
        out.extend_from_slice(&self.commit);
        out.extend_from_slice(&self.parent);
        out.extend_from_slice(&self.created_ms.to_be_bytes());
        out.extend_from_slice(&self.password_made_at.to_be_bytes());
        out.extend_from_slice(&self.password_hash);
        match (complete, &self.password_contents) {
            (true, Some(contents)) => {
                out.push(1);
                out.extend_from_slice(contents);
            }
            _ => out.push(0),
        }
        out.extend_from_slice(&self.recovery_slot);
        out
    }

    fn mac_key(vault_key: &VaultKey, library_id: &[u8; 16], app: &AppId) -> Zeroizing<[u8; 32]> {
        derive(
            vault_key.expose(),
            library_id,
            derive::HEADER_MAC,
            app,
            &PROTECTED_KEY_VERSION.to_be_bytes(),
        )
    }

    fn keyed_mac(&self, vault_key: &VaultKey, app: &AppId) -> HmacSha256 {
        let key = Self::mac_key(vault_key, &self.library_id, app);
        let mut mac = <HmacSha256 as hmac::KeyInit>::new_from_slice(key.as_ref())
            .expect("HMAC takes any key length");
        let mut prefix = Vec::with_capacity(1 + MAC_LABEL.len());
        lp(&mut prefix, MAC_LABEL);
        mac.update(&prefix);
        mac.update(&self.body(false));
        mac
    }

    fn mac_with(&self, vault_key: &VaultKey, app: &AppId) -> [u8; 32] {
        self.keyed_mac(vault_key, app)
            .finalize()
            .into_bytes()
            .into()
    }

    fn verify_mac(&self, vault_key: &VaultKey, app: &AppId) -> Result<(), ()> {
        self.keyed_mac(vault_key, app)
            .verify_slice(&self.mac)
            .map_err(|_| ())
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], CryptError> {
        let end = self.pos.checked_add(n).ok_or(CryptError::Unreadable)?;
        let out = self
            .bytes
            .get(self.pos..end)
            .ok_or(CryptError::Unreadable)?;
        self.pos = end;
        Ok(out)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], CryptError> {
        Ok(self.take(N)?.try_into().expect("take returned N bytes"))
    }

    fn u8(&mut self) -> Result<u8, CryptError> {
        Ok(self.array::<1>()?[0])
    }

    fn u32(&mut self) -> Result<u32, CryptError> {
        Ok(u32::from_be_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, CryptError> {
        Ok(u64::from_be_bytes(self.array()?))
    }
}

fn random_array<const N: usize>() -> Result<[u8; N], CryptError> {
    let mut out = [0u8; N];
    random::fill(&mut out)?;
    Ok(out)
}

fn argon2id(
    password: &[u8],
    salt: &[u8],
    settings: HashingSettings,
) -> Result<Zeroizing<[u8; 32]>, CryptError> {
    let params = Params::new(settings.m_kib, settings.t, settings.p, Some(32))
        .map_err(|_| CryptError::SettingsOutOfLimits)?;
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password, salt, out.as_mut())
        .map_err(|_| CryptError::SettingsOutOfLimits)?;
    Ok(out)
}

fn seal(
    key: &[u8; 32],
    nonce: &[u8; 24],
    aad: &[u8],
    vault_key: &VaultKey,
) -> Result<[u8; 48], CryptError> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).expect("a 32-byte key");
    let sealed = cipher
        .encrypt(
            &XNonce::from(*nonce),
            Payload {
                msg: vault_key.expose(),
                aad,
            },
        )
        .map_err(|_| CryptError::Unreadable)?;
    Ok(sealed
        .try_into()
        .expect("32 bytes of key and a 16-byte tag"))
}

fn open(key: &[u8; 32], nonce: &[u8; 24], aad: &[u8], wrapped: &[u8; 48]) -> Option<VaultKey> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).expect("a 32-byte key");
    let plain = Zeroizing::new(
        cipher
            .decrypt(&XNonce::from(*nonce), Payload { msg: wrapped, aad })
            .ok()?,
    );
    if plain.len() != 32 {
        return None;
    }
    let mut key = Zeroizing::new([0u8; 32]);
    key.copy_from_slice(&plain);
    Some(VaultKey::from_zeroizing(key))
}

fn password_aad(
    app: &AppId,
    library_id: &[u8; 16],
    made_at: u32,
    settings: HashingSettings,
    salt: &[u8],
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(128);
    lp(&mut aad, PASSWORD_SLOT_LABEL);
    aad.push(VERSION);
    aad.push(POLICY_PROTECTED);
    lp(&mut aad, app.as_bytes());
    aad.extend_from_slice(library_id);
    aad.extend_from_slice(&PROTECTED_KEY_VERSION.to_be_bytes());
    aad.extend_from_slice(&made_at.to_be_bytes());
    aad.extend_from_slice(&settings.m_kib.to_be_bytes());
    aad.extend_from_slice(&settings.t.to_be_bytes());
    aad.extend_from_slice(&settings.p.to_be_bytes());
    aad.extend_from_slice(salt);
    aad
}

fn recovery_aad(app: &AppId, library_id: &[u8; 16], made_at: u32) -> Vec<u8> {
    let mut aad = Vec::with_capacity(96);
    lp(&mut aad, RECOVERY_SLOT_LABEL);
    aad.push(VERSION);
    aad.push(POLICY_PROTECTED);
    lp(&mut aad, app.as_bytes());
    aad.extend_from_slice(library_id);
    aad.extend_from_slice(&PROTECTED_KEY_VERSION.to_be_bytes());
    aad.extend_from_slice(&made_at.to_be_bytes());
    aad
}

#[allow(clippy::too_many_arguments)]
fn password_contents(
    app: &AppId,
    library_id: &[u8; 16],
    made_at: u32,
    vault_key: &VaultKey,
    password: &[u8],
    settings: HashingSettings,
    salt: &[u8; 32],
    nonce: &[u8; 24],
) -> Result<[u8; CONTENTS_LEN], CryptError> {
    let password_key = argon2id(password, salt, settings)?;
    let wrap = derive(
        password_key.as_ref(),
        library_id,
        derive::PASSWORD_WRAP,
        app,
        &PROTECTED_KEY_VERSION.to_be_bytes(),
    );
    let wrapped = seal(
        &wrap,
        nonce,
        &password_aad(app, library_id, made_at, settings, salt),
        vault_key,
    )?;
    let mut out = [0u8; CONTENTS_LEN];
    out[0..4].copy_from_slice(&settings.m_kib.to_be_bytes());
    out[4..8].copy_from_slice(&settings.t.to_be_bytes());
    out[8..12].copy_from_slice(&settings.p.to_be_bytes());
    out[12..44].copy_from_slice(salt);
    out[44..68].copy_from_slice(nonce);
    out[68..116].copy_from_slice(&wrapped);
    Ok(out)
}

fn recovery_slot(
    app: &AppId,
    library_id: &[u8; 16],
    made_at: u32,
    vault_key: &VaultKey,
    secret: &[u8; 16],
    nonce: &[u8; 24],
) -> Result<[u8; RECOVERY_LEN], CryptError> {
    let wrap = derive(
        secret,
        library_id,
        derive::RECOVERY_WRAP,
        app,
        &PROTECTED_KEY_VERSION.to_be_bytes(),
    );
    let wrapped = seal(
        &wrap,
        nonce,
        &recovery_aad(app, library_id, made_at),
        vault_key,
    )?;
    let mut out = [0u8; RECOVERY_LEN];
    out[0..4].copy_from_slice(&made_at.to_be_bytes());
    out[4..28].copy_from_slice(nonce);
    out[28..76].copy_from_slice(&wrapped);
    Ok(out)
}

fn split_contents(contents: &[u8; CONTENTS_LEN]) -> (HashingSettings, &[u8], &[u8; 24], &[u8; 48]) {
    let u32_at = |i: usize| u32::from_be_bytes(contents[i..i + 4].try_into().expect("4 bytes"));
    let settings = HashingSettings {
        m_kib: u32_at(0),
        t: u32_at(4),
        p: u32_at(8),
    };
    (
        settings,
        &contents[12..44],
        contents[44..68].try_into().expect("24 bytes"),
        contents[68..116].try_into().expect("48 bytes"),
    )
}

fn split_recovery(slot: &[u8; RECOVERY_LEN]) -> (u32, &[u8; 24], &[u8; 48]) {
    (
        u32::from_be_bytes(slot[0..4].try_into().expect("4 bytes")),
        slot[4..28].try_into().expect("24 bytes"),
        slot[28..76].try_into().expect("48 bytes"),
    )
}
