//! A harmless package for rehearsing a security release. It does nothing.

#![no_std]

/// This package's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    #[test]
    fn has_a_version() {
        assert_eq!(super::VERSION.split('.').count(), 3);
    }
}
