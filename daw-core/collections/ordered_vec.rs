//! A collection where keys increase, but removing items don't decrease the future keys

use std::ops::{Index, IndexMut};

/// A ordered collection of items, where removing one
/// doesn't change the index of the following items.
pub struct OrderedVec<T> {
    entries: Vec<(usize, T)>,
    next: usize,
}

impl<T> Default for OrderedVec<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> OrderedVec<T> {
    /// Creates a new [`OrderedVec`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
            next: 0,
        }
    }

    /// Creates a new [`OrderedVec`] with the given capacity.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            next: 0,
        }
    }

    /// Pushes an item into the collection.
    pub fn push(&mut self, item: T) {
        let free = self.next;
        self.next += 1;

        debug_assert!(self.entries.last().is_none_or(|(last_k, _)| free > *last_k));

        self.entries.push((free, item));
    }

    /// Returns a reference to the item at the index, if it exists.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&T> {
        self.entries
            .binary_search_by(|(k, _)| k.cmp(&index))
            .ok()
            .map(|idx| &self.entries[idx].1)
    }

    /// Returns a mutable reference to the item at the index, if it exists.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.entries
            .binary_search_by(|(k, _)| k.cmp(&index))
            .ok()
            .map(|idx| &mut self.entries[idx].1)
    }

    /// Iterates through the collection.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &T)> {
        self.entries.iter().map(|(index, item)| (*index, item))
    }

    /// Iterates mutably through the collection.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (usize, &mut T)> {
        self.entries.iter_mut().map(|(index, item)| (*index, item))
    }
}

impl<T> Index<usize> for OrderedVec<T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).unwrap()
    }
}

impl<T> IndexMut<usize> for OrderedVec<T> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_mut(index).unwrap()
    }
}
