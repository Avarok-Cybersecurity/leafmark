//! Page-level parallelism behind a trait (SBIO): the core never owns a thread pool. The binding
//! passes the executor explicitly; output is identical for every executor.

use alloc::vec::Vec;

/// Runs `f(0..n)` and returns the results in index order.
pub trait Executor {
    /// Map every index; results must come back in index order.
    fn map<T: Send, F: Fn(usize) -> T + Sync + Send>(&self, n: usize, f: F) -> Vec<T>;
}

/// One page after another on the calling thread.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sequential;

impl Executor for Sequential {
    fn map<T: Send, F: Fn(usize) -> T + Sync + Send>(&self, n: usize, f: F) -> Vec<T> {
        (0..n).map(f).collect()
    }
}

/// Pages on rayon's pool.
#[cfg(feature = "parallel")]
#[derive(Debug, Clone, Copy, Default)]
pub struct Rayon;

#[cfg(feature = "parallel")]
impl Executor for Rayon {
    fn map<T: Send, F: Fn(usize) -> T + Sync + Send>(&self, n: usize, f: F) -> Vec<T> {
        use rayon::prelude::*;
        (0..n).into_par_iter().map(f).collect()
    }
}
