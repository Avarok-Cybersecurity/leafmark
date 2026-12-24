//! The `threads` keyword: `None` means every core the process may use (documented at the API
//! boundary), `1` runs pages one after another on the calling thread, `n` runs them on a rayon
//! pool of `n` workers. Pools are built once per size and reused; the global rayon pool is never
//! touched, so leafmark does not change the scheduling of other rayon users in the process.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use leafmark::exec::{Executor, Sequential};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use rayon::prelude::*;
use rayon::ThreadPool;

/// How one call schedules its pages.
pub enum Exec {
    /// `threads=1`.
    Sequential,
    /// A dedicated pool.
    Pool(Arc<ThreadPool>),
}

impl Executor for Exec {
    fn map_pages<T, F>(&self, n: usize, f: F) -> Vec<T>
    where
        T: Send,
        F: Fn(usize) -> T + Sync + Send,
    {
        match self {
            Exec::Sequential => Sequential.map_pages(n, f),
            Exec::Pool(p) => p.install(|| (0..n).into_par_iter().map(f).collect()),
        }
    }
}

fn pools() -> &'static Mutex<HashMap<usize, Arc<ThreadPool>>> {
    static POOLS: OnceLock<Mutex<HashMap<usize, Arc<ThreadPool>>>> = OnceLock::new();
    POOLS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The worker count `threads=None` stands for.
pub fn all_cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// The executor for a `threads` value.
pub fn for_threads(threads: Option<usize>) -> PyResult<Exec> {
    let n = match threads {
        None => all_cores(),
        Some(0) => return Err(PyValueError::new_err("threads must be None or at least 1")),
        Some(n) => n,
    };
    if n == 1 {
        return Ok(Exec::Sequential);
    }
    let mut map = pools()
        .lock()
        .map_err(|_| PyRuntimeError::new_err("leafmark thread-pool registry poisoned"))?;
    if let Some(p) = map.get(&n) {
        return Ok(Exec::Pool(Arc::clone(p)));
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .thread_name(|i| format!("leafmark-{i}"))
        .build()
        .map_err(|e| PyRuntimeError::new_err(format!("cannot start {n} threads: {e}")))?;
    let pool = Arc::new(pool);
    map.insert(n, Arc::clone(&pool));
    Ok(Exec::Pool(pool))
}

/// Reads a `threads` argument: `None` or a positive integer.
pub fn threads_arg(obj: Option<&Bound<'_, PyAny>>) -> PyResult<Option<usize>> {
    match obj {
        None => Ok(None),
        Some(o) if o.is_none() => Ok(None),
        Some(o) => {
            let n: i64 = o.extract()?;
            usize::try_from(n)
                .ok()
                .filter(|&n| n > 0)
                .map(Some)
                .ok_or_else(|| PyValueError::new_err("threads must be None or at least 1"))
        }
    }
}
