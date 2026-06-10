//! Path pattern matching.
//!
//! Patterns are plain segment lists separated by `/`:
//!
//! * `"/"`               — root, matches only `"/"`.
//! * `"/about"`          — literal segment, exact match.
//! * `"/users/:id"`      — `:id` captures the segment into a named parameter.
//! * `"/files/*rest"`    — `*rest` is a wildcard that swallows the remaining
//!   path (zero or more segments) into a single named parameter. A wildcard
//!   is only meaningful as the **final** pattern segment; a pattern like
//!   `"/a/*x/b"` matches nothing.
//!
//! Matching is **exact** otherwise: trailing slashes don't count, two
//! consecutive slashes are collapsed, but a pattern of two segments will
//! never match a path of three (unless the last pattern segment is a
//! wildcard).

use std::fmt;

use rustc_hash::FxHashMap;

/// Captured route parameters: a parameter name → its raw string value.
///
/// Parameters live as plain owned [`String`]s; the framework hands the same
/// instance to every component that calls
/// [`use_params`](crate::hooks::use_params) on a given match.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Params {
    pairs: Vec<(String, String)>,
}

impl fmt::Debug for Params {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl Params {
    pub fn new() -> Self {
        Self::default()
    }

    /// Borrow the value bound to `name`, if any.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find_map(|(k, v)| (k == name).then_some(v.as_str()))
    }

    /// Iterate `(name, value)` pairs in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.pairs.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Number of parameter bindings.
    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    fn insert(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.pairs.push((name.into(), value.into()));
    }
}

impl FromIterator<(String, String)> for Params {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(iter: I) -> Self {
        Self {
            pairs: iter.into_iter().collect(),
        }
    }
}

impl<'a> FromIterator<(&'a str, &'a str)> for Params {
    fn from_iter<I: IntoIterator<Item = (&'a str, &'a str)>>(iter: I) -> Self {
        Self {
            pairs: iter
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
        }
    }
}

/// Strip leading/trailing slashes, collapse internal `//`, drop empty
/// segments. Returns an iterator the caller can collect or zip on.
pub(crate) fn split_segments(path: &str) -> Vec<&str> {
    path.split('/').filter(|seg| !seg.is_empty()).collect()
}

/// Try to match `pattern` against the concrete `path`.
///
/// Returns the captured [`Params`] on success; `None` on no match. The empty
/// pattern (`""`) and `"/"` both match only the root path.
pub fn match_path(pattern: &str, path: &str) -> Option<Params> {
    let pat_segs = split_segments(pattern);
    let path_segs = split_segments(path);

    let mut params = Params::default();
    let mut i = 0usize;

    while i < pat_segs.len() {
        let seg = pat_segs[i];

        // Wildcard: `*rest` (or bare `*`) consumes everything that follows
        // — including zero remaining segments. It is only valid as the
        // *final* pattern segment; `/a/*x/b` could never bind `x`
        // unambiguously, so such a pattern matches nothing.
        if let Some(name) = seg.strip_prefix('*') {
            if i + 1 != pat_segs.len() {
                return None;
            }
            let rest = if i < path_segs.len() {
                path_segs[i..].join("/")
            } else {
                String::new()
            };
            // `*` (no name) still binds — under the key `"rest"` by
            // convention, mirroring React Router's `splat`.
            let key = if name.is_empty() { "rest" } else { name };
            params.insert(key, rest);
            return Some(params);
        }

        if i >= path_segs.len() {
            return None;
        }

        if let Some(name) = seg.strip_prefix(':') {
            params.insert(name, path_segs[i]);
        } else if path_segs[i] != seg {
            return None;
        }

        i += 1;
    }

    // Pattern consumed every segment — the path must match in arity too,
    // otherwise we'd accept `/users/42/extra` against `/users/:id`.
    if path_segs.len() == pat_segs.len() {
        Some(params)
    } else {
        None
    }
}

/// Lexicographic ranking key produced by [`specificity`]:
/// `(literal_count, param_count, no_wildcard, segment_count)`.
pub(crate) type Specificity = (u32, u32, u32, u32);

/// Specificity key used when ranking competing routes. Compared
/// lexicographically — greater = wins. In order of priority:
///
/// 1. More literal segments win.
/// 2. More `:param` segments win.
/// 3. A pattern without a `*wildcard` beats one with (the catch-all is the
///    lowest-precedence escape hatch — `/files` must outrank `/files/*rest`).
/// 4. Longer patterns beat shorter on remaining ties.
///
/// Segments after a wildcard are dead weight ([`match_path`] rejects such
/// patterns outright), so scoring stops at the wildcard.
pub(crate) fn specificity(pattern: &str) -> Specificity {
    let segs = split_segments(pattern);
    let mut literals: u32 = 0;
    let mut params: u32 = 0;
    let mut no_wildcard: u32 = 1;
    let mut counted: u32 = 0;
    for seg in &segs {
        counted += 1;
        if seg.starts_with('*') {
            no_wildcard = 0;
            break;
        } else if seg.starts_with(':') {
            params += 1;
        } else {
            literals += 1;
        }
    }
    (literals, params, no_wildcard, counted)
}

/// `(index, params)` of the highest-specificity pattern that matches `path`.
///
/// Ties are broken by the patterns' original order — the earlier route wins,
/// matching the "list-comes-first" intuition users have for route tables.
pub(crate) fn match_first(patterns: &[&str], path: &str) -> Option<(usize, Params)> {
    let mut best: Option<(usize, Params, Specificity)> = None;
    for (idx, pattern) in patterns.iter().enumerate() {
        if let Some(params) = match_path(pattern, path) {
            let key = specificity(pattern);
            match &best {
                Some((_, _, best_key)) if *best_key >= key => {}
                _ => best = Some((idx, params, key)),
            }
        }
    }
    best.map(|(i, p, _)| (i, p))
}

// Re-export the typed map adapter for users that want a hash-flavoured view.
impl From<&Params> for FxHashMap<String, String> {
    fn from(params: &Params) -> Self {
        params
            .pairs
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_matches_root() {
        assert!(match_path("/", "/").is_some());
        assert!(match_path("/", "").is_some());
    }

    #[test]
    fn literal_segments() {
        assert!(match_path("/about", "/about").is_some());
        assert!(match_path("/about", "/about/").is_some());
        assert!(match_path("/about", "/contact").is_none());
        assert!(match_path("/a/b/c", "/a/b/c").is_some());
        assert!(match_path("/a/b/c", "/a/b").is_none());
    }

    #[test]
    fn param_captures_one_segment() {
        let p = match_path("/users/:id", "/users/42").unwrap();
        assert_eq!(p.get("id"), Some("42"));
        assert!(match_path("/users/:id", "/users").is_none());
        assert!(match_path("/users/:id", "/users/42/posts").is_none());
    }

    #[test]
    fn multiple_params() {
        let p = match_path("/users/:user/posts/:post", "/users/alice/posts/7").unwrap();
        assert_eq!(p.get("user"), Some("alice"));
        assert_eq!(p.get("post"), Some("7"));
    }

    #[test]
    fn wildcard_swallows_rest() {
        let p = match_path("/files/*rest", "/files/a/b/c.txt").unwrap();
        assert_eq!(p.get("rest"), Some("a/b/c.txt"));

        let p = match_path("/files/*rest", "/files").unwrap();
        assert_eq!(p.get("rest"), Some(""));
    }

    #[test]
    fn bare_wildcard_binds_to_rest() {
        let p = match_path("/*", "/a/b/c").unwrap();
        assert_eq!(p.get("rest"), Some("a/b/c"));
    }

    #[test]
    fn specificity_prefers_literals_over_params() {
        let routes = ["/users/:id", "/users/me"];
        let (idx, _) = match_first(&routes, "/users/me").unwrap();
        assert_eq!(idx, 1, "literal wins over param");

        let (idx, _) = match_first(&routes, "/users/42").unwrap();
        assert_eq!(idx, 0);
    }

    #[test]
    fn specificity_prefers_params_over_wildcards() {
        let routes = ["/files/*rest", "/files/:name"];
        let (idx, _) = match_first(&routes, "/files/readme.md").unwrap();
        assert_eq!(idx, 1, "param beats wildcard");
    }

    #[test]
    fn exact_literal_beats_trailing_wildcard() {
        // Regression: the old additive score let `/files/*rest` (catch-all)
        // outrank the exact `/files` route for the path `/files`.
        let routes = ["/files/*rest", "/files"];
        let (idx, _) = match_first(&routes, "/files").unwrap();
        assert_eq!(idx, 1, "exact literal must beat the catch-all");

        // …while deeper paths still fall through to the wildcard.
        let (idx, p) = match_first(&routes, "/files/a/b").unwrap();
        assert_eq!(idx, 0);
        assert_eq!(p.get("rest"), Some("a/b"));
    }

    #[test]
    fn non_terminal_wildcard_matches_nothing() {
        // Regression: `/a/*x/b` used to match *everything* under `/a` and
        // bind `x` to the remainder, silently ignoring the trailing `/b`.
        assert!(match_path("/a/*x/b", "/a/anything/b").is_none());
        assert!(match_path("/a/*x/b", "/a/b").is_none());
        assert!(match_path("/a/*x/b", "/a").is_none());
        assert!(match_path("/*x/b", "/x/b").is_none());
    }

    #[test]
    fn dead_segments_after_wildcard_do_not_inflate_rank() {
        assert_eq!(specificity("/a/*x/b/c/d"), specificity("/a/*x"));
    }

    #[test]
    fn first_match_wins_on_tie() {
        let routes = ["/a/:x", "/a/:y"];
        let (idx, _) = match_first(&routes, "/a/1").unwrap();
        assert_eq!(idx, 0);
    }

    #[test]
    fn no_match_returns_none() {
        assert!(match_first(&["/about", "/users/:id"], "/blog").is_none());
    }

    #[test]
    fn params_preserves_insertion_order() {
        let p = match_path("/:a/:b/:c", "/1/2/3").unwrap();
        let collected: Vec<_> = p.iter().collect();
        assert_eq!(collected, vec![("a", "1"), ("b", "2"), ("c", "3")],);
    }
}
