//! Executors: how per-page work is scheduled. The core never spawns threads itself; the caller
//! passes an executor (SBIO).

use alloc::vec::Vec;

/// Maps a function over page indices `0..n`, returning results in index order.
pub trait Executor {
    /// Runs `f(i)` for every `i` in `0..n`.
    fn map_pages<T, F>(&self, n: usize, f: F) -> Vec<T>
    where
        T: Send,
        F: Fn(usize) -> T + Sync + Send;
}

/// One page after another on the calling thread.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sequential;

impl Executor for Sequential {
    fn map_pages<T, F>(&self, n: usize, f: F) -> Vec<T>
    where
        T: Send,
        F: Fn(usize) -> T + Sync + Send,
    {
        (0..n).map(f).collect()
    }
}

/// Pages on rayon's global pool (feature `parallel`).
#[cfg(feature = "parallel")]
#[derive(Debug, Clone, Copy, Default)]
pub struct Rayon;

#[cfg(feature = "parallel")]
impl Executor for Rayon {
    fn map_pages<T, F>(&self, n: usize, f: F) -> Vec<T>
    where
        T: Send,
        F: Fn(usize) -> T + Sync + Send,
    {
        use rayon::prelude::*;
        (0..n).into_par_iter().map(f).collect()
    }
}
