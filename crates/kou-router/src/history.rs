//! Navigation history.
//!
//! Phase 7 ships an in-memory cursor — the same shape React Router calls a
//! `MemoryHistory`. The framework keeps a single instance behind the
//! `RouterContext`; navigation methods on the context push / pop through it.
//!
//! Web (`BrowserHistory`) and native backends plug in later by implementing
//! the [`History`] trait and handing an instance to
//! [`Router::history`](crate::Router::history).

use std::fmt;

/// Reason a navigation event was emitted — mirrors React Router's `Action`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum HistoryAction {
    /// Initial entry — the very first path the history was created with.
    Initial,
    /// `navigate(to)` pushed a new entry on top of the stack.
    Push,
    /// `replace(to)` rewrote the current entry without growing the stack.
    Replace,
    /// `back()` moved the cursor one step earlier in the stack.
    Back,
    /// `forward()` moved the cursor one step later in the stack.
    Forward,
}

/// Pluggable history backend. The [`MemoryHistory`] implementation is enough
/// for the TUI demo and unit tests; renderers ship their own (e.g. one that
/// shadows `window.history` on the web).
pub trait History: fmt::Debug + 'static {
    fn current(&self) -> &str;
    fn can_back(&self) -> bool;
    fn can_forward(&self) -> bool;

    fn push(&mut self, path: &str);
    fn replace(&mut self, path: &str);
    fn back(&mut self) -> bool;
    fn forward(&mut self) -> bool;

    /// Most recent navigation action — set by every mutator on this trait.
    fn last_action(&self) -> HistoryAction;
}

/// Stack-based history with a forward/back cursor.
#[derive(Clone)]
pub struct MemoryHistory {
    entries: Vec<String>,
    cursor: usize,
    last_action: HistoryAction,
}

impl fmt::Debug for MemoryHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryHistory")
            .field("entries", &self.entries)
            .field("cursor", &self.cursor)
            .field("last_action", &self.last_action)
            .finish()
    }
}

impl MemoryHistory {
    /// New history seeded with a single entry. The entry is canonicalised
    /// to always start with `/` so navigation comparisons stay simple.
    pub fn new(initial: impl Into<String>) -> Self {
        let entry = canonicalise(&initial.into());
        Self {
            entries: vec![entry],
            cursor: 0,
            last_action: HistoryAction::Initial,
        }
    }

    /// Snapshot of the full entry stack — handy for tests and devtools.
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }
}

impl History for MemoryHistory {
    fn current(&self) -> &str {
        &self.entries[self.cursor]
    }

    fn can_back(&self) -> bool {
        self.cursor > 0
    }

    fn can_forward(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    fn push(&mut self, path: &str) {
        let path = canonicalise(path);
        // Pushing collapses every "forward" entry — once you take a new
        // road, the future you abandoned is gone. Matches `window.history`.
        self.entries.truncate(self.cursor + 1);
        self.entries.push(path);
        self.cursor += 1;
        self.last_action = HistoryAction::Push;
    }

    fn replace(&mut self, path: &str) {
        let path = canonicalise(path);
        self.entries[self.cursor] = path;
        self.last_action = HistoryAction::Replace;
    }

    fn back(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.last_action = HistoryAction::Back;
        true
    }

    fn forward(&mut self) -> bool {
        if self.cursor + 1 >= self.entries.len() {
            return false;
        }
        self.cursor += 1;
        self.last_action = HistoryAction::Forward;
        true
    }

    fn last_action(&self) -> HistoryAction {
        self.last_action
    }
}

/// Ensure paths start with `/`, collapse runs of `/`, and never end with a
/// trailing `/` past the root. Empty input becomes `/`. Mirrors the
/// matcher's `split_segments`, which drops empty segments — so two paths
/// that match the same routes canonicalise to the same string.
pub(crate) fn canonicalise(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 1);
    out.push('/');
    for seg in path.split('/').filter(|seg| !seg.is_empty()) {
        if out.len() > 1 {
            out.push('/');
        }
        out.push_str(seg);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state() {
        let h = MemoryHistory::new("/");
        assert_eq!(h.current(), "/");
        assert!(!h.can_back());
        assert!(!h.can_forward());
        assert_eq!(h.last_action(), HistoryAction::Initial);
    }

    #[test]
    fn push_grows_stack() {
        let mut h = MemoryHistory::new("/");
        h.push("/about");
        assert_eq!(h.current(), "/about");
        assert!(h.can_back());
        assert!(!h.can_forward());
        assert_eq!(h.entries(), &["/", "/about"]);
    }

    #[test]
    fn back_and_forward() {
        let mut h = MemoryHistory::new("/");
        h.push("/a");
        h.push("/b");
        assert_eq!(h.current(), "/b");

        assert!(h.back());
        assert_eq!(h.current(), "/a");
        assert!(h.back());
        assert_eq!(h.current(), "/");
        assert!(!h.back());

        assert!(h.forward());
        assert_eq!(h.current(), "/a");
        assert!(h.forward());
        assert_eq!(h.current(), "/b");
        assert!(!h.forward());
    }

    #[test]
    fn push_after_back_clears_forward() {
        let mut h = MemoryHistory::new("/");
        h.push("/a");
        h.push("/b");
        h.back();
        h.push("/c");
        assert_eq!(h.current(), "/c");
        assert!(!h.can_forward());
        assert_eq!(h.entries(), &["/", "/a", "/c"]);
    }

    #[test]
    fn replace_does_not_grow_stack() {
        let mut h = MemoryHistory::new("/");
        h.replace("/login");
        assert_eq!(h.entries(), &["/login"]);
        assert_eq!(h.current(), "/login");
        assert_eq!(h.last_action(), HistoryAction::Replace);
    }

    #[test]
    fn canonicalises_path() {
        let mut h = MemoryHistory::new("home");
        assert_eq!(h.current(), "/home");
        h.push("about/");
        assert_eq!(h.current(), "/about");
    }

    #[test]
    fn canonicalise_strips_repeated_and_internal_slashes() {
        // Regression: only one trailing slash was stripped and internal
        // `//` survived, producing duplicate history entries and breaking
        // exact-match active links.
        assert_eq!(canonicalise("/a//"), "/a");
        assert_eq!(canonicalise("/a///"), "/a");
        assert_eq!(canonicalise("/a//b"), "/a/b");
        assert_eq!(canonicalise("a//b///c/"), "/a/b/c");
        assert_eq!(canonicalise("//"), "/");
        assert_eq!(canonicalise(""), "/");
        assert_eq!(canonicalise("/"), "/");
    }
}
