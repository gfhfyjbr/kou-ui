//! Smoke tests for the Phase-1.5 builder surface: ZST-typed tag helpers,
//! ARIA attributes, controlled inputs, NodeRef bookkeeping.
//!
//! These tests run the reconciler against the no-op renderer and inspect
//! the produced mutations — the cheapest way to verify that builder calls
//! actually translate into the right host commands.

use std::cell::Cell;
use std::rc::Rc;

use kou_core::{
    AriaAttributes, NoOpRenderer, NodeRef, Reconciler, Role, a, button, comment, custom, dialog,
    div, fragment, h1, input, label, p, text,
};
use kou_renderer::{AttrName, AttrValue, ElementTag, Mutation, PropMode};

fn mount_and_capture(el: kou_core::Element) -> (Reconciler<NoOpRenderer>, Vec<Mutation>) {
    let mut reconciler = Reconciler::new(NoOpRenderer::default());
    reconciler.mount(el);
    let mutations = reconciler.renderer().mutations.clone();
    (reconciler, mutations)
}

#[test]
fn tag_helpers_emit_expected_tags() {
    let el = fragment([
        div().build(),
        a().href("https://example.com").build(),
        h1().child(text("title")).build(),
        button().build(),
        p().child(text("body")).build(),
    ]);
    let (_, mutations) = mount_and_capture(el);
    let tags: Vec<ElementTag> = mutations
        .iter()
        .filter_map(|m| match m {
            Mutation::CreateElement { tag, .. } => Some(*tag),
            _ => None,
        })
        .collect();
    assert!(tags.contains(&ElementTag::Div));
    assert!(tags.contains(&ElementTag::A));
    assert!(tags.contains(&ElementTag::H1));
    assert!(tags.contains(&ElementTag::Button));
    assert!(tags.contains(&ElementTag::P));
}

#[test]
fn aria_attributes_map_to_set_attribute() {
    let el = div()
        .role(Role::Button)
        .aria_label("close")
        .aria_pressed(kou_core::AriaTristate::True)
        .build();
    let (_, mutations) = mount_and_capture(el);
    let names: Vec<AttrName> = mutations
        .iter()
        .filter_map(|m| match m {
            Mutation::SetAttribute { name, .. } => Some(*name),
            _ => None,
        })
        .collect();
    assert!(names.contains(&AttrName::Role));
    assert!(names.contains(&AttrName::AriaLabel));
    assert!(names.contains(&AttrName::AriaPressed));
}

#[test]
fn controlled_input_value_goes_through_set_property() {
    let el = input().value("hello").build();
    let (_, mutations) = mount_and_capture(el);
    let saw_value_prop = mutations.iter().any(|m| {
        matches!(
            m,
            Mutation::SetProperty {
                name: AttrName::Value,
                ..
            }
        )
    });
    assert!(
        saw_value_prop,
        "expected SetProperty(Value, …) for a controlled input, got {mutations:?}"
    );
}

#[test]
fn default_value_uses_attribute_mode() {
    let el = input().default_value("hi").build();
    let (_, mutations) = mount_and_capture(el);
    let saw_attr = mutations.iter().any(|m| {
        matches!(
            m,
            Mutation::SetAttribute {
                name: AttrName::DefaultValue,
                ..
            }
        )
    });
    assert!(saw_attr, "expected SetAttribute(DefaultValue, …)");
}

#[test]
fn label_for_emits_for_attr() {
    let el = label().for_("email-field").child(text("Email")).build();
    let (_, mutations) = mount_and_capture(el);
    let value = mutations.iter().find_map(|m| match m {
        Mutation::SetAttribute {
            name: AttrName::For,
            value,
            ..
        } => Some(value.clone()),
        _ => None,
    });
    assert!(
        matches!(value, Some(AttrValue::Str(ref s)) if s == "email-field"),
        "got {value:?}"
    );
}

#[test]
fn dialog_open_attribute() {
    let el = dialog().open(true).build();
    let (_, mutations) = mount_and_capture(el);
    let saw_open = mutations.iter().any(|m| {
        matches!(
            m,
            Mutation::SetAttribute {
                name: AttrName::Open,
                ..
            }
        )
    });
    assert!(saw_open);
}

#[test]
fn comment_node_renders_as_text() {
    let el = comment(" hello ");
    let (_, mutations) = mount_and_capture(el);
    let saw_text = mutations
        .iter()
        .any(|m| matches!(m, Mutation::CreateText { text, .. } if text.contains("<!-- hello -->")));
    assert!(saw_text, "got {mutations:?}");
}

#[test]
fn custom_tag_is_addressable() {
    let el = custom("my-widget").attr_raw("foo", "bar").build();
    let (_, mutations) = mount_and_capture(el);
    let saw_custom = mutations.iter().any(|m| {
        matches!(
            m,
            Mutation::CreateElement {
                tag: ElementTag::Custom("my-widget"),
                ..
            }
        )
    });
    assert!(saw_custom);
}

#[test]
fn node_ref_is_bound_on_mount() {
    let captured = Rc::new(Cell::new(false));
    let r = NodeRef::new();
    let captured_clone = captured.clone();
    r.on_mount(move |_id| {
        captured_clone.set(true);
    });

    let el = div().node_ref(r.clone()).build();
    let (_recon, _muts) = mount_and_capture(el);

    assert!(captured.get(), "on_mount callback did not fire");
    assert!(r.current().is_some(), "host_id should be populated");
}

#[test]
fn attr_default_mode_matches_attrname_metadata() {
    // `Value` has `PropMode::PropertyVolatile`; `Placeholder` has the
    // default `PropMode::Auto`. Verify the builder picks the right mode
    // when caller doesn't override.
    assert!(matches!(
        AttrName::Value.prop_mode(),
        PropMode::PropertyVolatile
    ));
    assert!(matches!(AttrName::Placeholder.prop_mode(), PropMode::Auto));
}

fn host_node_count(mutations: &[Mutation]) -> usize {
    mutations
        .iter()
        .filter(|m| {
            matches!(
                m,
                Mutation::CreateElement { .. } | Mutation::CreateText { .. }
            )
        })
        .count()
}

#[test]
fn option_some_renders_inner_element() {
    let label: Option<&str> = Some("hello");
    let el = div().child(label).build();
    let (_, mutations) = mount_and_capture(el);
    let texts: Vec<String> = mutations
        .iter()
        .filter_map(|m| match m {
            Mutation::CreateText { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["hello".to_owned()]);
}

#[test]
fn option_none_renders_nothing() {
    // `div` itself = 1 host node; the `None` child must add zero.
    let none_str: Option<&str> = None;
    let el = div().child(none_str).build();
    let (_, mutations) = mount_and_capture(el);
    assert_eq!(
        host_node_count(&mutations),
        1,
        "None should not create any host nodes, got {mutations:?}"
    );
}

#[test]
fn unit_renders_nothing() {
    let el = div().child(()).build();
    let (_, mutations) = mount_and_capture(el);
    assert_eq!(
        host_node_count(&mutations),
        1,
        "() should not create any host nodes, got {mutations:?}"
    );
}

#[test]
fn option_works_inside_children_iterator() {
    // Mixed iterator: `Some("a")`, `None`, `Some("b")` — only "a" and "b"
    // must show up as text nodes, with no extra host children.
    let items: Vec<Option<&str>> = vec![Some("a"), None, Some("b")];
    let el = div().children(items).build();
    let (_, mutations) = mount_and_capture(el);
    let texts: Vec<String> = mutations
        .iter()
        .filter_map(|m| match m {
            Mutation::CreateText { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["a".to_owned(), "b".to_owned()]);
}

#[test]
fn option_of_builder_compiles_and_renders() {
    // Make sure `Option<ElementBuilder<…>>` also works — the generic
    // `T: IntoElement` blanket must cover builders too.
    let maybe_child: Option<_> = Some(p().child(text("inside")));
    let el = div().child(maybe_child).build();
    let (_, mutations) = mount_and_capture(el);
    let saw_p = mutations.iter().any(|m| {
        matches!(
            m,
            Mutation::CreateElement {
                tag: ElementTag::P,
                ..
            }
        )
    });
    assert!(saw_p, "expected <p> from Some(builder), got {mutations:?}");
}
