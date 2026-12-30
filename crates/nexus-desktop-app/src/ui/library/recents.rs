//! Recent instruments (alias for FavoritesRecents recents list).

use crate::ui::library::favorites::FavoritesRecents;

/// Recent instruments view.
pub struct Recents {
    pub inner: FavoritesRecents,
}

impl Default for Recents {
    fn default() -> Self {
        Self::new()
    }
}

impl Recents {
    pub fn new() -> Self {
        Self {
            inner: FavoritesRecents::new(),
        }
    }

    pub fn add(&mut self, instrument_id: String) {
        self.inner.add_recent(instrument_id);
    }

    pub fn list(&self) -> &[String] {
        &self.inner.recents
    }
}
