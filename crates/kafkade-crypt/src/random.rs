//! The only source of random bytes: the system's, through `getrandom` (plan P2). Tests can replace it with
//! fixed bytes to reproduce the vectors; that path exists only when this crate tests itself (FR-008).

use crate::CryptError;

/// Fills `buf` with random bytes, or fails without making anything.
pub(crate) fn fill(buf: &mut [u8]) -> Result<(), CryptError> {
    #[cfg(test)]
    if let Some(result) = fixed::take(buf) {
        return result;
    }
    getrandom::fill(buf).map_err(|_| CryptError::RandomUnavailable)
}

#[cfg(test)]
pub(crate) mod fixed {
    use crate::CryptError;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    enum Source {
        Bytes(VecDeque<u8>),
        Failing,
    }

    thread_local! {
        static SOURCE: RefCell<Option<Source>> = const { RefCell::new(None) };
    }

    pub(super) fn take(buf: &mut [u8]) -> Option<Result<(), CryptError>> {
        SOURCE.with(|cell| {
            let mut cell = cell.borrow_mut();
            match cell.as_mut()? {
                Source::Failing => Some(Err(CryptError::RandomUnavailable)),
                Source::Bytes(bytes) => {
                    assert!(bytes.len() >= buf.len(), "the fixed random bytes ran out");
                    for byte in buf.iter_mut() {
                        *byte = bytes.pop_front().expect("checked above");
                    }
                    Some(Ok(()))
                }
            }
        })
    }

    fn with<R>(source: Source, f: impl FnOnce() -> R) -> R {
        SOURCE.with(|cell| *cell.borrow_mut() = Some(source));
        // Clear the source even if `f` panics, so a later test on this thread draws real random bytes.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        let left = SOURCE.with(|cell| cell.borrow_mut().take());
        let result = result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        if let Some(Source::Bytes(bytes)) = left {
            assert!(
                bytes.is_empty(),
                "{} fixed random bytes were left over",
                bytes.len()
            );
        }
        result
    }

    /// Runs `f` drawing exactly `bytes`, in order.
    pub(crate) fn with_bytes<R>(bytes: Vec<u8>, f: impl FnOnce() -> R) -> R {
        with(Source::Bytes(bytes.into()), f)
    }

    /// Runs `f` with a random source that always fails.
    pub(crate) fn with_failing<R>(f: impl FnOnce() -> R) -> R {
        with(Source::Failing, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failing_source_stops_the_draw() {
        let mut buf = [0u8; 16];
        assert_eq!(
            fixed::with_failing(|| fill(&mut buf)),
            Err(CryptError::RandomUnavailable)
        );
    }

    #[test]
    fn the_system_source_fills_the_buffer() {
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        fill(&mut a).unwrap();
        fill(&mut b).unwrap();
        assert_ne!(a, b);
    }
}
