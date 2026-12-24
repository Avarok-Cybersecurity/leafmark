//! The per-document font cache: one slot per font object, filled once, read by every page.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;

use super::Font;

#[cfg(feature = "std")]
type Lock<T> = std::sync::RwLock<T>;
#[cfg(not(feature = "std"))]
type Lock<T> = core::cell::RefCell<T>;

/// Fonts keyed by (object number, generation).
#[derive(Default)]
pub struct FontCache {
    map: Lock<BTreeMap<(i32, i32), Arc<Font>>>,
}

impl FontCache {
    /// The cached font for `id`, building it with `make` on first use. Two threads racing on
    /// the same id may both build; the first insert wins and both get that value.
    pub fn get_or_insert(&self, id: (i32, i32), make: impl FnOnce() -> Font) -> Arc<Font> {
        if let Some(f) = self.read(id) {
            return f;
        }
        let font = Arc::new(make());
        self.write(id, font)
    }

    #[cfg(feature = "std")]
    fn read(&self, id: (i32, i32)) -> Option<Arc<Font>> {
        self.map
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .cloned()
    }

    #[cfg(feature = "std")]
    fn write(&self, id: (i32, i32), f: Arc<Font>) -> Arc<Font> {
        let mut m = self.map.write().unwrap_or_else(|e| e.into_inner());
        m.entry(id).or_insert(f).clone()
    }

    #[cfg(not(feature = "std"))]
    fn read(&self, id: (i32, i32)) -> Option<Arc<Font>> {
        self.map.borrow().get(&id).cloned()
    }

    #[cfg(not(feature = "std"))]
    fn write(&self, id: (i32, i32), f: Arc<Font>) -> Arc<Font> {
        self.map.borrow_mut().entry(id).or_insert(f).clone()
    }
}
