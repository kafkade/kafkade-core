use crate::StoreError;

/// One numbered step that changes a database's structure. Owned by the app.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// 1, 2, 3 … with no gaps or repeats.
    pub step: u32,
    /// For messages only, such as `"initial_schema"`.
    pub name: &'static str,
    /// Usually `include_str!` of the app's migration file.
    pub sql: &'static str,
}

/// An app's ordered migrations for one kind of database file.
#[derive(Debug, Clone, Copy)]
pub struct MigrationSet {
    pub(crate) name: &'static str,
    pub(crate) steps: &'static [Migration],
}

impl MigrationSet {
    /// A set's name never changes once released: it marks every file the set has touched.
    pub const fn new(name: &'static str, steps: &'static [Migration]) -> Self {
        Self { name, steps }
    }

    pub(crate) fn name(&self) -> &'static str {
        self.name
    }

    /// The last step the set knows, or 0 for an empty set: the step to create a library at with the whole set.
    pub fn last_step(&self) -> u32 {
        self.steps.last().map_or(0, |m| m.step)
    }

    pub(crate) fn last(&self) -> u32 {
        self.last_step()
    }

    /// Refuses an empty name, steps that aren't numbered 1, 2, 3 … in order, and SQL containing a
    /// NUL character.
    pub fn check(&self) -> Result<(), StoreError> {
        if self.name.is_empty() {
            return Err(StoreError::InvalidSet {
                reason: "the set has no name",
            });
        }
        for (expected, migration) in (1u32..).zip(self.steps) {
            if migration.step != expected {
                return Err(StoreError::InvalidSet {
                    reason: "steps must be numbered 1, 2, 3 … with no gaps or repeats",
                });
            }
            // SQLite would stop reading the step's SQL at the NUL and skip the rest.
            if migration.sql.contains('\0') {
                return Err(StoreError::InvalidSet {
                    reason: "a step's SQL contains a NUL character",
                });
            }
        }
        Ok(())
    }

    /// A fixed 64-bit fingerprint of each step's SQL exactly as written, for the app's test that
    /// released steps never change. It catches mistakes; it isn't meant to resist a deliberate edit.
    pub fn fingerprints(&self) -> Vec<(u32, u64)> {
        self.steps
            .iter()
            .map(|m| (m.step, fnv1a_64(m.sql.as_bytes())))
            .collect()
    }

    /// The value kept in the database's `application_id`. Never 0, which means "no set".
    pub(crate) fn mark(&self) -> u32 {
        nonzero_mark(fnv1a_32(self.name.as_bytes()))
    }
}

fn nonzero_mark(hash: u32) -> u32 {
    if hash == 0 { 1 } else { hash }
}

fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for &byte in bytes {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_match_the_published_values() {
        assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a_32(b""), 0x811c_9dc5);
        assert_eq!(fnv1a_32(b"a"), 0xe40c_292c);
    }

    #[test]
    fn a_mark_is_never_zero() {
        assert_eq!(nonzero_mark(0), 1);
        assert_eq!(nonzero_mark(7), 7);
    }

    const ONE: &[Migration] = &[Migration {
        step: 1,
        name: "first",
        sql: "CREATE TABLE widget (id INTEGER PRIMARY KEY);",
    }];
    const ONE_SPACED: &[Migration] = &[Migration {
        step: 1,
        name: "first",
        sql: "CREATE TABLE widget  (id INTEGER PRIMARY KEY);",
    }];

    #[test]
    fn fingerprints_are_stable_and_catch_one_character() {
        let set = MigrationSet::new("example-a", ONE);
        assert_eq!(set.fingerprints(), set.fingerprints());
        assert_eq!(
            set.fingerprints(),
            vec![(1, fnv1a_64(ONE[0].sql.as_bytes()))]
        );
        let edited = MigrationSet::new("example-a", ONE_SPACED);
        assert_ne!(set.fingerprints(), edited.fingerprints());
    }
}
