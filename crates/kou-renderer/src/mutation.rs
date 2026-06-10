//! Atomic host-tree edit operations.
//!
//! The reconciler produces a flat batch of [`Mutation`]s during commit; the
//! renderer applies them in order. Each variant is a single observable change
//! to the host tree — there's no "patch with options" knob hiding extra
//! behaviour.
//!
//! `Mutation<Id>` is generic over the host-node identifier type with a
//! default of [`crate::HostId`], so call sites that wrote `Mutation` keep
//! compiling unchanged.

use std::borrow::Cow;

use kou_events::EventKind;
use kou_style::Style;

use crate::HostId;
use crate::attr::AttrName;
use crate::tag::ElementTag;
use crate::value::AttrValue;

/// Reconciler-allocated identifier of a captured DOM ref. Distinct from a
/// host node id so the same node can be republished under different refs
/// during its lifetime (re-binding a `useRef` hook).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
pub struct RefId(pub u64);

/// Options forwarded to `addEventListener` on the web renderer.
///
/// Defaults are all `false`: a bubbling, non-passive, repeatable listener —
/// the safest behaviour for application code.
#[derive(Copy, Clone, Debug, Default)]
pub struct ListenerOptions {
    pub passive: bool,
    pub once: bool,
    pub capture: bool,
}

/// Atomic operations the core produces during commit phase.
///
/// The variant set is `#[non_exhaustive]` — renderers must use a wildcard
/// arm or the framework upgrade will fail to build the host.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Mutation<Id = HostId> {
    // ── Creation ───────────────────────────────────────────────────────
    CreateElement {
        id: Id,
        tag: ElementTag,
        namespace: Option<&'static str>,
    },
    CreateText {
        id: Id,
        text: String,
    },
    CreateComment {
        id: Id,
        text: String,
    },
    CreatePlaceholder {
        id: Id,
    },

    // ── Removal ────────────────────────────────────────────────────────
    RemoveNode {
        id: Id,
    },

    // ── Attributes ─────────────────────────────────────────────────────
    SetAttribute {
        id: Id,
        name: AttrName,
        value: AttrValue,
    },
    RemoveAttribute {
        id: Id,
        name: AttrName,
    },
    BatchSetAttributes {
        id: Id,
        pairs: Vec<(AttrName, AttrValue)>,
    },

    // ── Properties (controlled inputs, web components) ─────────────────
    SetProperty {
        id: Id,
        name: AttrName,
        value: AttrValue,
    },
    RemoveProperty {
        id: Id,
        name: AttrName,
    },

    // ── Text / content ─────────────────────────────────────────────────
    SetText {
        id: Id,
        text: String,
    },
    /// `element.innerHTML = html` — dangerously sets raw markup. The
    /// renderer is allowed to refuse for hosts that can't parse HTML.
    SetInnerHtml {
        id: Id,
        html: String,
    },

    // ── Style ──────────────────────────────────────────────────────────
    SetStyle {
        id: Id,
        /// Boxed: `Style` is ~2.7 KB and would otherwise dominate the
        /// size of every `Mutation` in the batch.
        style: Box<Style>,
    },
    SetStyleProperty {
        id: Id,
        name: &'static str,
        value: String,
    },
    RemoveStyleProperty {
        id: Id,
        name: &'static str,
    },

    // ── Class list ─────────────────────────────────────────────────────
    AddClass {
        id: Id,
        name: Cow<'static, str>,
    },
    RemoveClass {
        id: Id,
        name: Cow<'static, str>,
    },
    ToggleClass {
        id: Id,
        name: Cow<'static, str>,
    },
    SetClassList {
        id: Id,
        classes: Vec<Cow<'static, str>>,
    },

    // ── Children ───────────────────────────────────────────────────────
    AppendChild {
        parent: Id,
        child: Id,
    },
    InsertBefore {
        parent: Id,
        new_child: Id,
        anchor: Id,
    },
    InsertAfter {
        parent: Id,
        new_child: Id,
        anchor: Id,
    },
    RemoveChild {
        parent: Id,
        child: Id,
    },
    /// Move `child` to a new index under `parent` without re-creating the
    /// host node — keeps focus / scroll / animation state intact across
    /// keyed reorders.
    MoveChild {
        parent: Id,
        child: Id,
        to_index: u32,
    },
    ReplaceWith {
        id: Id,
        replacement: Id,
    },

    // ── Events ─────────────────────────────────────────────────────────
    AttachListener {
        id: Id,
        kind: EventKind,
        options: ListenerOptions,
    },
    DetachListener {
        id: Id,
        kind: EventKind,
    },

    // ── Refs ───────────────────────────────────────────────────────────
    PublishRef {
        id: Id,
        ref_id: RefId,
    },

    // ── SSR / hydration ────────────────────────────────────────────────
    Hydrate {
        id: Id,
        expected_tag: ElementTag,
    },
    Claim {
        id: Id,
    },
}
