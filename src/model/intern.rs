//! Interning names and relative paths as dense symbols.

use std::{
    cell::Cell,
    fmt,
    hash::BuildHasher,
    io,
    num::NonZeroU32,
    str,
    sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard},
};

use super::hash::FastState;
use crate::sys::rt::{Budget, Charge};

/// An interned byte string. Equal symbols from one [`Interner`] mean equal
/// bytes, so comparing or hashing a `Sym` never touches the bytes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sym(NonZeroU32);

impl Sym {
    /// The raw index, dense from zero in interning order.
    pub const fn raw(self) -> u32 {
        self.0.get() - 1
    }
}

impl fmt::Debug for Sym {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sym({})", self.raw())
    }
}

/// Bytes in each chunk of string storage. A longer string takes a chunk of its own size.
const CHUNK: usize = 64 * 1024;

/// Stores each distinct byte string once and gives out [`Sym`]s. Names and relative paths are bytes, never assumed to
/// be UTF-8. A string never spans two chunks, so growth never copies bytes. Each chunk and table allocates from one
/// budget before the intern changes anything, so a refusal leaves the interner as it was. The list of the chunks takes
/// no charge: it holds 24 bytes for each chunk of at least 64 KiB.
pub struct Interner<S = FastState> {
    chunks: Vec<Vec<u8, Charge>>,
    places: Vec<Place, Charge>,
    hashes: Vec<u64, Charge>,
    /// The one-based symbol leaves zero for an empty slot.
    slots: Vec<Option<Sym>, Charge>,
    budget: Budget,
    state: S,
}

/// The bytes of one symbol: `start..end` in one chunk.
#[derive(Clone, Copy)]
struct Place {
    chunk: u32,
    start: u32,
    end: u32,
}

impl Interner {
    /// An empty interner with the process hasher, which charges each allocation to `budget`. It allocates nothing.
    #[must_use]
    pub fn new(budget: &Budget) -> Self {
        Self::with_hasher(budget, FastState::default())
    }
}

impl<S: BuildHasher> Interner<S> {
    /// An empty interner using `state` to hash strings, which charges each allocation to `budget`. It allocates
    /// nothing.
    pub fn with_hasher(budget: &Budget, state: S) -> Self {
        Self {
            chunks: Vec::new(),
            places: budget.empty(),
            hashes: budget.empty(),
            slots: budget.empty(),
            budget: budget.clone(),
            state,
        }
    }

    /// The symbol for `bytes`, interning them if they are new.
    ///
    /// # Errors
    ///
    /// The budget refuses an allocation, one string exceeds 4 GiB, or the symbols would reach `u32::MAX`. The
    /// interner then holds the strings that it held.
    pub fn intern(&mut self, bytes: &[u8]) -> io::Result<Sym> {
        self.intern_with(bytes, || Ok(()))
    }

    /// Reserve the caller's row only for a new symbol. A refusal must leave no key without a row.
    pub(crate) fn intern_with(&mut self, bytes: &[u8], reserve: impl FnOnce() -> io::Result<()>) -> io::Result<Sym> {
        self.intern_hashed(bytes, self.state.hash_one(bytes), reserve)
    }

    fn intern_hashed(&mut self, bytes: &[u8], hash: u64, reserve: impl FnOnce() -> io::Result<()>) -> io::Result<Sym> {
        let mut slot = match self.find(bytes, hash) {
            Ok(sym) => return Ok(sym),
            Err(slot) => slot,
        };
        reserve()?;
        // The limits and each allocation come before any string data changes, so an error leaves the contents as they
        // were.
        let limit = |what| io::Error::new(io::ErrorKind::OutOfMemory, what);
        let sym = u32::try_from(self.places.len() + 1)
            .and_then(NonZeroU32::try_from)
            .map(Sym)
            .map_err(|_| limit("the names reach u32::MAX symbols"))?;
        let size = u32::try_from(bytes.len()).map_err(|_| limit("a name exceeds 4 GiB"))?;
        if (self.places.len() + 1) * 4 > self.slots.len() * 3 {
            self.rehash((self.slots.len() * 2).max(16))?;
            slot = self.empty_slot(hash);
        }
        Charge::grow(&mut self.places, 1)?;
        Charge::grow(&mut self.hashes, 1)?;
        if self
            .chunks
            .last()
            .is_none_or(|chunk| chunk.capacity() - chunk.len() < bytes.len())
        {
            self.chunks.push(self.budget.vec(bytes.len().max(CHUNK))?);
        }
        let chunk = self.chunks.last_mut().expect("the last chunk has room");
        let start = u32::try_from(chunk.len()).expect("a chunk holds at most 4 GiB");
        chunk.extend_from_slice(bytes);
        self.places.push(Place {
            chunk: u32::try_from(self.chunks.len() - 1).expect("fewer than u32::MAX chunks"),
            start,
            end: start + size,
        });
        self.hashes.push(hash);
        self.slots[slot] = Some(sym);
        Ok(sym)
    }

    /// Makes room for `additional` more symbols. Interning them then grows only the string chunks.
    ///
    /// # Errors
    ///
    /// The budget refuses the room. The interner then holds the strings that it held.
    pub fn reserve(&mut self, additional: usize) -> io::Result<()> {
        Charge::grow_exact(&mut self.places, additional)?;
        Charge::grow_exact(&mut self.hashes, additional)?;
        // The table keeps at most three of each four slots full.
        let slots = (self.places.len() + additional)
            .saturating_mul(4)
            .div_ceil(3)
            .next_power_of_two();
        if slots > self.slots.len() {
            self.rehash(slots)?;
        }
        Ok(())
    }

    /// The symbol for `text`, interning it if it is new.
    ///
    /// # Errors
    ///
    /// As [`Interner::intern`].
    pub fn intern_str(&mut self, text: &str) -> io::Result<Sym> {
        self.intern(text.as_bytes())
    }

    /// The symbol for `bytes`, if they were interned. Never inserts.
    pub fn get(&self, bytes: &[u8]) -> Option<Sym> {
        self.find(bytes, self.state.hash_one(bytes)).ok()
    }

    /// The bytes of `sym`.
    ///
    /// # Panics
    ///
    /// Panics if `sym` came from a different interner and is out of range.
    pub fn resolve(&self, sym: Sym) -> &[u8] {
        let place = self.places[sym.raw() as usize];
        &self.chunks[place.chunk as usize][place.start as usize..place.end as usize]
    }

    /// The text of `sym`, which was interned as text.
    ///
    /// # Panics
    ///
    /// Panics if `sym` names bytes that are not UTF-8, or came from a different interner.
    pub fn text(&self, sym: Sym) -> &str {
        self.resolve_str(sym).expect("a name interned as text")
    }

    /// The text of `sym`, or `None` if its bytes are not UTF-8.
    ///
    /// # Panics
    ///
    /// Panics under the same condition as [`Interner::resolve`].
    pub fn resolve_str(&self, sym: Sym) -> Option<&str> {
        str::from_utf8(self.resolve(sym)).ok()
    }

    /// The number of distinct strings.
    pub fn len(&self) -> usize {
        self.places.len()
    }

    /// Whether nothing has been interned.
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// The first slot to probe for `hash`.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "truncating the hash to the table size is the point"
    )]
    fn home(&self, hash: u64) -> usize {
        hash as usize & self.mask()
    }

    fn mask(&self) -> usize {
        self.slots.len() - 1
    }

    /// A match or the first free slot. The load limit leaves a free slot within one circuit.
    fn find(&self, bytes: &[u8], hash: u64) -> Result<Sym, usize> {
        if self.slots.is_empty() {
            return Err(0);
        }
        let mut slot = self.home(hash);
        while let Some(sym) = self.slots[slot] {
            if self.hashes[sym.raw() as usize] == hash && self.resolve(sym) == bytes {
                return Ok(sym);
            }
            slot = (slot + 1) & self.mask();
        }
        Err(slot)
    }

    fn empty_slot(&self, hash: u64) -> usize {
        let mut slot = self.home(hash);
        while self.slots[slot].is_some() {
            slot = (slot + 1) & self.mask();
        }
        slot
    }

    /// Places each symbol again in a new table of `slots` slots, a power of two. A refusal keeps the old table.
    fn rehash(&mut self, slots: usize) -> io::Result<()> {
        let mut table = self.budget.vec(slots)?;
        table.resize(slots, None);
        self.slots = table;
        for (&hash, stored) in self.hashes.iter().zip(1..=u32::MAX) {
            let slot = self.empty_slot(hash);
            self.slots[slot] = NonZeroU32::new(stored).map(Sym);
        }
        Ok(())
    }
}

/// The names of one engine, shared with its worker jobs. Interning takes a short write lock. A reader takes a guard
/// for one encoding or one rendering, and never holds it across an await. Each allocation stays charged to the budget
/// of the names until its last owner drops, also an owner that outlives the engine.
#[derive(Debug)]
pub struct Names(RwLock<Interner>);

impl Names {
    /// No names, which charge each allocation to `budget`.
    #[must_use]
    pub fn new(budget: &Budget) -> Self {
        Self(RwLock::new(Interner::new(budget)))
    }

    /// The symbol for `text`, interning it if it is new.
    ///
    /// # Errors
    ///
    /// As [`Interner::intern`].
    pub fn intern(&self, text: &str) -> io::Result<Sym> {
        self.write().intern_str(text)
    }

    /// Every name, for a reader that does not intern.
    pub fn read(&self) -> RwLockReadGuard<'_, Interner> {
        // A panic cannot leave the interner half changed: it checks its limits before each change.
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Every name, for a decoder that interns what it reads.
    pub fn write(&self) -> RwLockWriteGuard<'_, Interner> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Each job remembers short names by length and the low three bits of the first byte.
/// A hit compares every byte without a lock or a hash. A miss uses the shared interner.
#[derive(Debug)]
pub struct Joining<'n> {
    names: &'n Names,
    state: FastState,
    joined: [[Recent; 8]; SHORT + 1],
}

const SHORT: usize = 16;
type Recent = Cell<Option<(Sym, [u8; SHORT])>>;

impl<'n> Joining<'n> {
    /// A job that has joined no name yet.
    #[must_use]
    pub fn new(names: &'n Names) -> Self {
        Self {
            names,
            state: FastState::default(),
            joined: Default::default(),
        }
    }

    /// The symbol for `bytes`, interning it if it is new.
    ///
    /// # Errors
    ///
    /// As [`Interner::intern`].
    pub fn intern(&self, bytes: &[u8]) -> io::Result<Sym> {
        let first = usize::from(bytes.first().copied().unwrap_or_default());
        let slot = self.joined.get(bytes.len()).map(|row| &row[first % row.len()]);
        if let Some((sym, name)) = slot.and_then(Cell::get)
            && &name[..bytes.len()] == bytes
        {
            return Ok(sym);
        }
        let hash = self.state.hash_one(bytes);
        let known = self.names.read().find(bytes, hash);
        let sym = match known {
            Ok(sym) => sym,
            // Another writer can insert this name or grow the table before we take the lock.
            Err(_) => self.names.write().intern_hashed(bytes, hash, || Ok(()))?,
        };
        if let Some(slot) = slot {
            let mut name = [0; SHORT];
            name[..bytes.len()].copy_from_slice(bytes);
            slot.set(Some((sym, name)));
        }
        Ok(sym)
    }
}

impl<S> fmt::Debug for Interner<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Interner")
            .field("len", &self.places.len())
            .field("chunks", &self.chunks.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{BuildHasherDefault, Hasher};

    use super::*;

    use crate::graph;

    /// Contract: interning the same bytes again returns the same symbol, and
    /// symbols are dense from 0 in first-seen order. `resolve` returns the
    /// bytes, and `get` never interns. Catches a duplicate symbol and a `get`
    /// that adds a name.
    #[test]
    fn interning_is_idempotent_and_dense() {
        let mut interner = Interner::new(&graph());
        let serde = interner.intern_str("serde").unwrap();
        let empty = interner.intern_str("").unwrap();
        let path = interner.intern(b"src/lib.rs").unwrap();
        assert_eq!((serde.raw(), empty.raw(), path.raw()), (0, 1, 2));
        assert_eq!(interner.intern_str("serde").unwrap(), serde);
        assert_eq!(interner.intern_str("").unwrap(), empty);
        assert_eq!(interner.resolve_str(serde), Some("serde"));
        assert_eq!(interner.resolve(empty), b"");
        assert_eq!(interner.get(b"src/lib.rs"), Some(path));
        assert_eq!(interner.get(b"missing"), None);
        assert_eq!(interner.len(), 3);
    }

    /// A job must check every byte, even after cache collisions. A path can contain non-UTF-8 bytes.
    #[test]
    fn non_utf8_bytes_round_trip() {
        let names = Names::new(&graph());
        let job = Joining::new(&names);
        for byte in 0..=u8::MAX {
            assert_eq!(job.intern(&[0xff, byte]).unwrap().raw(), u32::from(byte));
        }
        for byte in 0..=u8::MAX {
            let path = [0xff, byte];
            let sym = job.intern(&path).unwrap();
            assert_eq!(names.read().resolve(sym), path);
            assert_eq!(names.read().resolve_str(sym), None);
        }
    }

    /// Forces every string into one probe chain.
    #[derive(Default)]
    struct Collide;

    impl Hasher for Collide {
        fn finish(&self) -> u64 {
            7
        }

        fn write(&mut self, _: &[u8]) {}
    }

    /// Contract: every symbol stays reachable after the table grows, also when
    /// all hashes collide. Strings past the first chunk, and a string longer
    /// than a chunk, resolve to their bytes. Catches a probe sequence that stops
    /// early, an entry lost on resize, and a string read from the wrong chunk.
    #[test]
    fn growth_and_full_collisions_keep_every_symbol() {
        let mut interner = Interner::with_hasher(&graph(), BuildHasherDefault::<Collide>::default());
        let words: Vec<String> = (0..300).map(|n| format!("crate-{n}")).collect();
        let syms: Vec<Sym> = words.iter().map(|word| interner.intern_str(word).unwrap()).collect();
        for (word, &sym) in words.iter().zip(&syms) {
            assert_eq!(interner.get(word.as_bytes()), Some(sym));
            assert_eq!(interner.resolve_str(sym), Some(word.as_str()));
        }

        // 10,000 strings of 11 bytes fill more than one chunk.
        let mut seeded = Interner::new(&graph());
        let many: Vec<Sym> = (0..10_000)
            .map(|n| seeded.intern_str(&format!("crate-{n:05}")).unwrap())
            .collect();
        let long = "x".repeat(CHUNK + 1);
        let last = seeded.intern_str(&long).unwrap();
        assert_eq!(seeded.len(), 10_001);
        assert_eq!(seeded.get(b"crate-09999"), Some(many[9999]));
        assert_eq!(seeded.resolve_str(many[9999]), Some("crate-09999"));
        assert_eq!(seeded.resolve_str(last), Some(long.as_str()));
    }
}
