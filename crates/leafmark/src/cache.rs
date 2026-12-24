//! Per-document caches: one slot per object, filled once, then read by every page (and thread).

use alloc::collections::BTreeMap;
use alloc::sync::Arc;

#[cfg(feature = "std")]
type Lock<T> = std::sync::RwLock<T>;
#[cfg(not(feature = "std"))]
type Lock<T> = core::cell::RefCell<T>;

/// Values keyed by `K`, each built at most once per winner.
pub struct Cache<K, V> {
    map: Lock<BTreeMap<K, Arc<V>>>,
}

impl<K, V> Default for Cache<K, V> {
    fn default() -> Self {
        Self {
            map: Lock::new(BTreeMap::new()),
        }
    }
}

impl<K: Ord + Copy, V> Cache<K, V> {
    /// The cached value for `id`, building it with `make` on first use. Two threads racing on
    /// the same id may both build; the first insert wins and both get that value.
    pub fn get_or_insert(&self, id: K, make: impl FnOnce() -> V) -> Arc<V> {
        if let Some(f) = self.read(id) {
            return f;
        }
        let v = Arc::new(make());
        self.write(id, v)
    }

    #[cfg(feature = "std")]
    fn read(&self, id: K) -> Option<Arc<V>> {
        self.map
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .cloned()
    }

    #[cfg(feature = "std")]
    fn write(&self, id: K, v: Arc<V>) -> Arc<V> {
        let mut m = self.map.write().unwrap_or_else(|e| e.into_inner());
        m.entry(id).or_insert(v).clone()
    }

    #[cfg(not(feature = "std"))]
    fn read(&self, id: K) -> Option<Arc<V>> {
        self.map.borrow().get(&id).cloned()
    }

    #[cfg(not(feature = "std"))]
    fn write(&self, id: K, v: Arc<V>) -> Arc<V> {
        self.map.borrow_mut().entry(id).or_insert(v).clone()
    }
}
