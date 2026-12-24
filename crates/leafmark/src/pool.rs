//! An executor on a dedicated rayon pool of a chosen size (feature `parallel`), for callers that
//! set a thread count instead of using rayon's global pool (the Python `threads=` keyword, the
//! CLI's `--threads`).

use alloc::string::ToString;
use alloc::vec::Vec;

use rayon::prelude::*;

use crate::exec::Executor;

/// Pages on a pool owned by this value.
#[derive(Debug)]
pub struct Pool(rayon::ThreadPool);

impl Pool {
    /// A pool of `threads` workers named `leafmark-<i>`; the error says why it could not start.
    pub fn new(threads: usize) -> Result<Self, alloc::string::String> {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| alloc::format!("leafmark-{i}"))
            .build()
            .map(Pool)
            .map_err(|e| e.to_string())
    }

    /// The number of workers.
    pub fn threads(&self) -> usize {
        self.0.current_num_threads()
    }
}

impl Executor for Pool {
    fn map_pages<T, F>(&self, n: usize, f: F) -> Vec<T>
    where
        T: Send,
        F: Fn(usize) -> T + Sync + Send,
    {
        self.0.install(|| (0..n).into_par_iter().map(f).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_keep_index_order_and_the_size_is_honoured() {
        let p = Pool::new(3).unwrap();
        assert_eq!(p.threads(), 3);
        assert_eq!(
            p.map_pages(100, |i| i * 2),
            (0..100).map(|i| i * 2).collect::<Vec<_>>()
        );
    }
}
