//! A reactive id set — the requests page's selection/processing markers
//! (dedup push, toggle, remove, clear over one `RwSignal<Vec<String>>`).

use leptos::prelude::*;

/// A reactive id set (selection / processing markers).
#[derive(Clone, Copy)]
pub(crate) struct IdSet(pub RwSignal<Vec<String>>);

impl IdSet {
    pub(super) fn new() -> Self {
        Self(RwSignal::new(Vec::new()))
    }
    pub(super) fn contains(&self, id: &str) -> bool {
        self.0.get().iter().any(|i| i == id)
    }
    pub(super) fn push(&self, id: &str) {
        self.0.update(|v| {
            if !v.iter().any(|i| i == id) {
                v.push(id.to_string());
            }
        });
    }
    pub(super) fn toggle(&self, id: &str) {
        self.0.update(|v| {
            if let Some(pos) = v.iter().position(|i| i == id) {
                v.remove(pos);
            } else {
                v.push(id.to_string());
            }
        });
    }
    pub(super) fn remove(&self, id: &str) {
        self.0.update(|v| v.retain(|i| i != id));
    }
    pub(super) fn clear(&self) {
        self.0.set(Vec::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_set_semantics() {
        let set = IdSet::new();
        assert!(!set.contains("a"));
        set.push("a");
        set.push("a"); // dedup
        assert!(set.contains("a"));
        set.toggle("a"); // removes
        assert!(!set.contains("a"));
        set.toggle("a"); // adds back
        set.remove("a");
        set.clear();
        assert!(set.0.get().is_empty());
    }
}
