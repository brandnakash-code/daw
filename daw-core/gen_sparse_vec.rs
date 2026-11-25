//! Fixed-capacity storage with generational handles.

use thiserror::Error;

/// An error type returned by a bad index.
#[derive(Debug, Error, Clone, Copy)]
pub enum HandleError {
    /// Returned if the handle doesn't match the generation.
    #[error("Handle is stale")]
    StaleHandle(GenHandle),

    /// Returned if the slot pointed at is empty.
    ///
    /// This should never happen when using one [`GenSparseVec`], as [`GenHandle`] should
    /// only be produced on insertion. However, if another [`GenSparseVec`]
    /// were to produce a handle used on a different [`GenSparseVec`],
    /// this may occur.
    #[error("Handle points to empty track")]
    EmptySlot(GenHandle),
}

/// A handle that lets you index [`GenSparseVec`].
#[derive(Debug, Clone, Copy)]
pub struct GenHandle {
    slot: usize,
    generation: u64,
}

impl GenHandle {
    const fn new(slot: usize, generation: u64) -> Self {
        Self { slot, generation }
    }

    /// A getter for the slot index.
    #[must_use]
    pub const fn slot(&self) -> usize {
        self.slot
    }

    /// A getter for the generation.
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }
}

/// A generationally indexed sparse collection that never allocates / deallocates.
pub struct GenSparseVec<T> {
    slots: Vec<T>,
    sparse: Box<[usize]>,
    dense: Vec<usize>,
    generations: Box<[u64]>,
    free: Vec<usize>,
}

impl<T> GenSparseVec<T> {
    /// The ID of an empty slot.
    pub const EMPTY_ID: usize = usize::MAX;

    /// The initializing function.
    ///
    /// # Panics
    /// Panics if the capacity is equal to [`usize::MAX`].
    ///
    /// This occurs because [`usize::MAX`] is used to represent an empty slot.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        assert!(capacity < usize::MAX);

        Self {
            slots: Vec::with_capacity(capacity),
            sparse: vec![Self::EMPTY_ID; capacity].into_boxed_slice(),
            dense: Vec::with_capacity(capacity),
            generations: vec![0; capacity].into_boxed_slice(),
            free: (0..capacity).rev().collect(),
        }
    }

    /// Inserts an item into the collection
    ///
    /// # Errors
    /// Returns the track if the collection is full.
    pub fn insert(&mut self, item: T) -> Result<GenHandle, T> {
        let Some(slot) = self.free.pop() else {
            return Err(item);
        };

        let dense_index = self.slots.len();
        self.slots.push(item);
        self.dense.push(slot);
        self.sparse[slot] = dense_index;

        Ok(GenHandle::new(slot, self.generations[slot]))
    }

    /// Returns a reference to the item at that handle, if the handle is valid.
    ///
    /// # Errors
    /// Returns a [`HandleError`] if the handle is stale or points to an empty slot.
    pub fn get(&self, handle: GenHandle) -> Result<&T, HandleError> {
        Ok(&self.slots[self.dense_index(handle)?])
    }

    /// Returns a mutable reference to the item at that handle,
    /// if the handle is valid.
    ///
    /// # Errors
    /// Returns a [`HandleError`] if the handle is stale or points to an empty slot.
    pub fn get_mut(&mut self, handle: GenHandle) -> Result<&mut T, HandleError> {
        let dense_index = self.dense_index(handle)?;
        Ok(&mut self.slots[dense_index])
    }

    /// Removes an item and returns it, if the handle is valid.
    ///
    /// The item is returned so no deallocation ever occurs.
    ///
    /// # Errors
    /// Returns a [`HandleError`] if the handle is stale or points to an empty slot.
    pub fn remove(&mut self, handle: GenHandle) -> Result<T, HandleError> {
        let dense_index = self.dense_index(handle)?;
        let slot = handle.slot();

        let removed = self.slots.swap_remove(dense_index);
        self.dense.swap_remove(dense_index);

        self.sparse[slot] = Self::EMPTY_ID;
        self.generations[slot] = self.generations[slot].wrapping_add(1);
        self.free.push(slot);

        if dense_index < self.slots.len() {
            let moved_slot = self.dense[dense_index];
            self.sparse[moved_slot] = dense_index;
        }

        Ok(removed)
    }

    /// Iterates through the slots.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.slots.iter()
    }

    /// Iterates mutably through the slots.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.slots.iter_mut()
    }

    fn dense_index(&self, handle: GenHandle) -> Result<usize, HandleError> {
        let slot = handle.slot();
        if self.generations.get(slot).copied() != Some(handle.generation()) {
            return Err(HandleError::StaleHandle(handle));
        }

        let dense_index = self.sparse[slot];
        if dense_index == Self::EMPTY_ID {
            return Err(HandleError::EmptySlot(handle));
        }

        Ok(dense_index)
    }
}
