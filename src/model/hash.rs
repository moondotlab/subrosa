//! The process key for in-memory tables. Table order never enters an output or a saved record.

use std::{hash::BuildHasher, io, sync::LazyLock};

use rscrypto::{RapidHash64, SipHash13, SipRandomState};

/// Each table borrows the same key. Copying a table builder copies one pointer.
/// Call [`Self::try_new`] at startup to handle a refusal before using [`Default`].
#[derive(Clone, Copy, Debug)]
pub struct FastState(&'static SipRandomState);

impl FastState {
    /// Get the process key. A fuzz run uses a fixed key for reproducible coverage.
    ///
    /// # Errors
    ///
    /// The host refused the random bytes for the key.
    pub fn try_new() -> io::Result<Self> {
        static STATE: LazyLock<Result<SipRandomState, &'static str>> = LazyLock::new(|| {
            SipRandomState::try_new_with(|key| {
                if cfg!(fuzzing) {
                    key.fill(0);
                } else if !crate::sys::entropy::fill(key) {
                    return Err("the host refused randomness for the hash key");
                }
                Ok(())
            })
        });
        STATE.as_ref().map(Self).map_err(|&message| io::Error::other(message))
    }
}

impl Default for FastState {
    #[inline]
    fn default() -> Self {
        Self::try_new().expect("startup checked the process hash key")
    }
}

impl BuildHasher for FastState {
    type Hasher = SipHash13;

    #[inline]
    fn build_hasher(&self) -> SipHash13 {
        self.0.build_hasher()
    }
}

/// A `HashMap` using [`FastState`].
#[expect(
    clippy::disallowed_types,
    reason = "the one table type, with the hasher of this module"
)]
pub type FastMap<K, V> = std::collections::HashMap<K, V, FastState>;

/// A `HashSet` using [`FastState`].
#[expect(
    clippy::disallowed_types,
    reason = "the one table type, with the hasher of this module"
)]
pub type FastSet<K> = std::collections::HashSet<K, FastState>;

/// The checksum of `bytes`: the rapidhash of rscrypto with its fixed seed. It finds damage, not attacks. It holds only
/// within one build of `sr`.
#[must_use]
pub fn checksum(bytes: &[u8]) -> u64 {
    RapidHash64::hash(bytes)
}
