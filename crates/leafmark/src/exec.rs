//! Executors: how per-page work is scheduled. The core never spawns threads itself; the caller
//! passes an executor (SBIO).

use alloc::vec::Vec;

/// `Send + Sync` with `std`, where work may cross threads; nothing without it, where the
/// document's caches are single-threaded and only [`Sequential`] exists.
#[cfg(feature = "std")]
pub trait Shareable: Send + Sync {}
#[cfg(feature = "std")]
impl<T: Send + Sync + ?Sized> Shareable for T {}
/// `Send + Sync` with `std`, where work may cross threads; nothing without it, where the
/// document's caches are single-threaded and only [`Sequential`] exists.
#[cfg(not(feature = "std"))]
pub trait Shareable {}
#[cfg(not(feature = "std"))]
impl<T: ?Sized> Shareable for T {}

/// `Send` with `std`, nothing without it (see [`Shareable`]).
#[cfg(feature = "std")]
pub trait Movable: Send {}
#[cfg(feature = "std")]
impl<T: Send + ?Sized> Movable for T {}
/// `Send` with `std`, nothing without it (see [`Shareable`]).
#[cfg(not(feature = "std"))]
pub trait Movable {}
#[cfg(not(feature = "std"))]
impl<T: ?Sized> Movable for T {}

/// Maps a function over page indices `0..n`, returning results in index order.
pub trait Executor {
    /// Runs `f(i)` for every `i` in `0..n`.
    fn map_pages<T, F>(&self, n: usize, f: F) -> Vec<T>
    where
        T: Movable,
        F: Fn(usize) -> T + Shareable;
}

/// One page after another on the calling thread.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sequential;

impl Executor for Sequential {
    fn map_pages<T, F>(&self, n: usize, f: F) -> Vec<T>
    where
        T: Movable,
        F: Fn(usize) -> T + Shareable,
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
        T: Movable,
        F: Fn(usize) -> T + Shareable,
    {
        use rayon::prelude::*;
        (0..n).into_par_iter().map(f).collect()
    }
}
