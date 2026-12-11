use thiserror::Error;

pub(crate) type DenseIndex = usize;
pub(crate) type SparseIndex = usize;
pub type Generation = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Error)]
pub enum HandleError {
    #[error("Handle was stale")]
    Stale,

    #[error("Handle pointed to empty slot")]
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Handle {
    index: SparseIndex,
    generation: Generation,
}

impl Handle {
    pub(crate) fn new(index: SparseIndex, generation: Generation) -> Self {
        Self { index, generation }
    }

    pub fn index(&self) -> SparseIndex {
        self.index
    }

    pub fn generation(&self) -> Generation {
        self.generation
    }

    pub fn unpack(self) -> (SparseIndex, Generation) {
        let Handle { index, generation } = self;
        (index, generation)
    }
}

#[derive(Debug)]
pub struct SlotMap<T> {
    dense: Vec<T>,
    dense_to_sparse: Vec<SparseIndex>,
    sparse: Box<[DenseIndex]>,
    free_indices: Vec<SparseIndex>,
    generations: Box<[Generation]>,
}

impl<T> SlotMap<T> {
    const EMPTY: DenseIndex = usize::MAX;

    pub fn with_capacity(capacity: usize) -> Self {
        assert!(
            capacity < Self::EMPTY,
            "capacity cannot exceed usize::MAX - 1"
        );

        Self {
            dense: Vec::with_capacity(capacity),
            dense_to_sparse: Vec::with_capacity(capacity),
            sparse: vec![Self::EMPTY; capacity].into_boxed_slice(),
            free_indices: (0..capacity).rev().collect(),
            generations: vec![0_u64; capacity].into_boxed_slice(),
        }
    }

    pub fn insert(&mut self, item: T) -> Result<Handle, T> {
        let Some(free_idx): Option<SparseIndex> = self.free_indices.pop() else {
            return Err(item);
        };

        self.sparse[free_idx] = self.dense.len();

        self.dense.push(item);
        self.dense_to_sparse.push(free_idx);
        let generation = self.generations[free_idx];
        Ok(Handle::new(free_idx, generation))
    }

    pub fn remove(&mut self, handle: Handle) -> Result<T, HandleError> {
        let (sparse_idx, generation) = handle.unpack();
        let &dense_idx = self.sparse.get(sparse_idx).ok_or(HandleError::Empty)?;

        if dense_idx == Self::EMPTY {
            return Err(HandleError::Empty);
        } else if self.generations[sparse_idx] != generation {
            return Err(HandleError::Stale);
        }

        self.sparse[sparse_idx] = Self::EMPTY;
        self.generations[sparse_idx] = self.generations[sparse_idx].wrapping_add(1);

        let removed = self.dense.swap_remove(dense_idx);
        self.dense_to_sparse.swap_remove(dense_idx);

        if dense_idx < self.dense.len() {
            let moved_idx = self.dense_to_sparse[dense_idx];
            self.sparse[moved_idx] = dense_idx;
        }

        self.free_indices.push(sparse_idx);
        Ok(removed)
    }

    pub fn get(&self, handle: Handle) -> Result<&T, HandleError> {
        let (sparse_idx, generation) = handle.unpack();
        let &dense_idx = self.sparse.get(sparse_idx).ok_or(HandleError::Empty)?;

        if dense_idx == Self::EMPTY {
            return Err(HandleError::Empty);
        } else if self.generations[sparse_idx] != generation {
            return Err(HandleError::Stale);
        }

        Ok(&self.dense[dense_idx])
    }

    pub fn get_mut(&mut self, handle: Handle) -> Result<&mut T, HandleError> {
        let (sparse_idx, generation) = handle.unpack();
        let &dense_idx = self.sparse.get(sparse_idx).ok_or(HandleError::Empty)?;

        if dense_idx == Self::EMPTY {
            return Err(HandleError::Empty);
        } else if self.generations[sparse_idx] != generation {
            return Err(HandleError::Stale);
        }

        Ok(&mut self.dense[dense_idx])
    }

    pub fn len(&self) -> usize {
        self.dense.len()
    }

    pub fn is_empty(&self) -> bool {
        self.dense.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.sparse.len()
    }

    pub fn iter(&self) -> SlotMapIter<'_, T> {
        self.into_iter()
    }

    pub fn iter_mut(&mut self) -> SlotMapIterMut<'_, T> {
        self.into_iter()
    }
}

pub struct IntoIter<T> {
    dense_to_sparse: std::vec::IntoIter<SparseIndex>,
    dense: std::vec::IntoIter<T>,
    generations: Box<[Generation]>,
}

impl<T> Iterator for IntoIter<T> {
    type Item = (Handle, T);

    fn next(&mut self) -> Option<Self::Item> {
        let sparse_idx = self.dense_to_sparse.next()?;
        let item = self.dense.next()?;
        Some((Handle::new(sparse_idx, self.generations[sparse_idx]), item))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.dense.size_hint()
    }
}

impl<T> ExactSizeIterator for IntoIter<T> {}
impl<T> std::iter::FusedIterator for IntoIter<T> {}

impl<T> IntoIterator for SlotMap<T> {
    type Item = (Handle, T);
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter {
            dense_to_sparse: self.dense_to_sparse.into_iter(),
            dense: self.dense.into_iter(),
            generations: self.generations,
        }
    }
}

pub struct SlotMapIter<'a, T> {
    dense_to_sparse: std::slice::Iter<'a, SparseIndex>,
    dense: std::slice::Iter<'a, T>,
    generations: &'a [Generation],
}

impl<'a, T> Iterator for SlotMapIter<'a, T> {
    type Item = (Handle, &'a T);

    fn next(&mut self) -> Option<Self::Item> {
        let &sparse_idx = self.dense_to_sparse.next()?;
        let item = self.dense.next()?;
        Some((Handle::new(sparse_idx, self.generations[sparse_idx]), item))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.dense.size_hint()
    }
}

impl<T> ExactSizeIterator for SlotMapIter<'_, T> {}
impl<T> std::iter::FusedIterator for SlotMapIter<'_, T> {}

impl<'a, T> IntoIterator for &'a SlotMap<T> {
    type Item = (Handle, &'a T);
    type IntoIter = SlotMapIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        SlotMapIter {
            dense_to_sparse: self.dense_to_sparse.iter(),
            dense: self.dense.iter(),
            generations: &self.generations,
        }
    }
}

pub struct SlotMapIterMut<'a, T> {
    dense_to_sparse: std::slice::Iter<'a, SparseIndex>,
    dense: std::slice::IterMut<'a, T>,
    generations: &'a [Generation],
}

impl<'a, T> Iterator for SlotMapIterMut<'a, T> {
    type Item = (Handle, &'a mut T);

    fn next(&mut self) -> Option<Self::Item> {
        let &sparse_idx = self.dense_to_sparse.next()?;
        let item = self.dense.next()?;
        Some((Handle::new(sparse_idx, self.generations[sparse_idx]), item))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.dense.size_hint()
    }
}

impl<T> ExactSizeIterator for SlotMapIterMut<'_, T> {}
impl<T> std::iter::FusedIterator for SlotMapIterMut<'_, T> {}

impl<'a, T> IntoIterator for &'a mut SlotMap<T> {
    type Item = (Handle, &'a mut T);
    type IntoIter = SlotMapIterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        SlotMapIterMut {
            dense_to_sparse: self.dense_to_sparse.iter(),
            dense: self.dense.iter_mut(),
            generations: &self.generations,
        }
    }
}
