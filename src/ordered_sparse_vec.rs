use std::ops::{Index, IndexMut};

pub struct OrderedSparseVec<T> {
    entries: Vec<(usize, T)>,
    next: usize,
}

impl<T> OrderedSparseVec<T> {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            next: 0,
        }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            next: 0,
        }
    }

    pub fn push(&mut self, item: T) {
        let free = self.next;
        self.next += 1;

        debug_assert!(
            self.entries
                .last()
                .map_or(true, |(last_k, _)| free > *last_k)
        );

        self.entries.push((free, item));
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        self.entries
            .binary_search_by(|(k, _)| k.cmp(&index))
            .ok()
            .map(|idx| &self.entries[idx].1)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.entries
            .binary_search_by(|(k, _)| k.cmp(&index))
            .ok()
            .map(|idx| &mut self.entries[idx].1)
    }
}

impl<T> Index<usize> for OrderedSparseVec<T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).unwrap()
    }
}

impl<T> IndexMut<usize> for OrderedSparseVec<T> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_mut(index).unwrap()
    }
}
