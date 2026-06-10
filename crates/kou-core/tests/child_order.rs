//! Host child *order* across re-renders — kind-change replacements and
//! fragment-level diffs must land at the old position, not at the end of
//! the host parent's child list.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use kou_core::{Element, IntoElement, NoOpRenderer, Reconciler, component, div, text};
use kou_hooks::{Setter, use_state};
use kou_renderer::{HostId, Mutation, ROOT_ID};

/// Minimal host-tree model: applies positional mutations the way real
/// renderers do (append/insert of an already-present child *moves* it).
#[derive(Default)]
struct HostModel {
    children: HashMap<HostId, Vec<HostId>>,
    texts: HashMap<HostId, String>,
}

impl HostModel {
    fn apply(&mut self, mutations: &[Mutation]) {
        for mutation in mutations {
            match mutation {
                Mutation::CreateText { id, text } => {
                    self.texts.insert(*id, text.clone());
                }
                Mutation::SetText { id, text } => {
                    self.texts.insert(*id, text.clone());
                }
                Mutation::AppendChild { parent, child } => {
                    self.detach(*child);
                    self.children.entry(*parent).or_default().push(*child);
                }
                Mutation::InsertBefore {
                    parent,
                    new_child,
                    anchor,
                } => {
                    self.detach(*new_child);
                    let list = self.children.entry(*parent).or_default();
                    let index = list
                        .iter()
                        .position(|c| c == anchor)
                        .unwrap_or(list.len());
                    list.insert(index, *new_child);
                }
                Mutation::RemoveNode { id } => {
                    self.detach(*id);
                    self.children.remove(id);
                    self.texts.remove(id);
                }
                _ => {}
            }
        }
    }

    fn detach(&mut self, id: HostId) {
        for list in self.children.values_mut() {
            list.retain(|c| *c != id);
        }
    }

    /// Rendered text leaves under `id`, in document order.
    fn texts_under(&self, id: HostId) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_texts(id, &mut out);
        out
    }

    fn collect_texts(&self, id: HostId, out: &mut Vec<String>) {
        if let Some(text) = self.texts.get(&id) {
            out.push(text.clone());
        }
        if let Some(children) = self.children.get(&id) {
            for child in children {
                self.collect_texts(*child, out);
            }
        }
    }
}

struct Driver<T: 'static> {
    state: Rc<RefCell<T>>,
    setter: Rc<RefCell<Option<Setter<u32>>>>,
}

impl<T: Clone + 'static> Driver<T> {
    fn new(initial: T) -> Self {
        Self {
            state: Rc::new(RefCell::new(initial)),
            setter: Rc::new(RefCell::new(None)),
        }
    }

    fn mutate(&self, value: T) {
        *self.state.borrow_mut() = value;
        if let Some(setter) = self.setter.borrow().as_ref() {
            setter.update(|n| *n += 1);
        }
    }
}

fn run(
    reconciler: &mut Reconciler<NoOpRenderer>,
    model: &mut HostModel,
) {
    reconciler.tick();
    let mutations = reconciler.renderer_mut().take_mutations();
    model.apply(&mutations);
}

#[test]
fn kind_change_replacement_keeps_position() {
    // [text a, text b, text c] → [text a, div(b), text c]: the middle child
    // changes kind and must be re-mounted *in the middle*, not appended.
    let driver: Driver<bool> = Driver::new(false);
    let app = {
        let flag = driver.state.clone();
        let setter_store = driver.setter.clone();
        let render = move || -> Element {
            let (_n, setter) = use_state(|| 0u32);
            *setter_store.borrow_mut() = Some(setter.clone());
            let middle: Element = if *flag.borrow() {
                div().child(text("b")).into_element()
            } else {
                text("b")
            };
            div().child(text("a")).child(middle).child(text("c")).build()
        };
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(render));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    let mut model = HostModel::default();
    reconciler.mount(component(app));
    model.apply(&reconciler.renderer_mut().take_mutations());
    assert_eq!(model.texts_under(ROOT_ID), ["a", "b", "c"]);

    driver.mutate(true);
    run(&mut reconciler, &mut model);
    assert_eq!(
        model.texts_under(ROOT_ID),
        ["a", "b", "c"],
        "kind-change replacement must keep its position in the child list",
    );
}

#[test]
fn unkeyed_fragment_growth_inserts_before_trailing_sibling() {
    // div(fragment(items…), footer): items added to the fragment must land
    // before the footer, not after it.
    let driver: Driver<Vec<&'static str>> = Driver::new(vec!["i1"]);
    let app = {
        let items = driver.state.clone();
        let setter_store = driver.setter.clone();
        let render = move || -> Element {
            let (_n, setter) = use_state(|| 0u32);
            *setter_store.borrow_mut() = Some(setter.clone());
            let list: Vec<Element> = items.borrow().iter().map(|i| text(*i)).collect();
            div()
                .child(Element::Fragment(list))
                .child(text("footer"))
                .build()
        };
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(render));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    let mut model = HostModel::default();
    reconciler.mount(component(app));
    model.apply(&reconciler.renderer_mut().take_mutations());
    assert_eq!(model.texts_under(ROOT_ID), ["i1", "footer"]);

    driver.mutate(vec!["i1", "i2", "i3"]);
    run(&mut reconciler, &mut model);
    assert_eq!(
        model.texts_under(ROOT_ID),
        ["i1", "i2", "i3", "footer"],
        "fragment growth must insert before the trailing sibling",
    );
}

#[test]
fn keyed_list_in_fragment_stays_before_trailing_sibling() {
    // div(fragment([keyed…]), footer): any re-render of the keyed list used
    // to drag the whole list past the footer via the AppendChild anchor.
    let driver: Driver<Vec<&'static str>> = Driver::new(vec!["a", "b"]);
    let app = {
        let items = driver.state.clone();
        let setter_store = driver.setter.clone();
        let render = move || -> Element {
            let (_n, setter) = use_state(|| 0u32);
            *setter_store.borrow_mut() = Some(setter.clone());
            let list: Vec<Element> = items
                .borrow()
                .iter()
                .map(|i| div().key(*i).child(text(*i)).into_element())
                .collect();
            div()
                .child(Element::Fragment(list))
                .child(text("footer"))
                .build()
        };
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(render));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    let mut model = HostModel::default();
    reconciler.mount(component(app));
    model.apply(&reconciler.renderer_mut().take_mutations());
    assert_eq!(model.texts_under(ROOT_ID), ["a", "b", "footer"]);

    // Re-render with identical children — order must be stable.
    driver.mutate(vec!["a", "b"]);
    run(&mut reconciler, &mut model);
    assert_eq!(
        model.texts_under(ROOT_ID),
        ["a", "b", "footer"],
        "no-op re-render of a keyed fragment must not move it past the footer",
    );

    // Reorder inside the fragment — footer still last.
    driver.mutate(vec!["b", "a"]);
    run(&mut reconciler, &mut model);
    assert_eq!(
        model.texts_under(ROOT_ID),
        ["b", "a", "footer"],
        "keyed reorder inside a fragment must keep the footer last",
    );
}

#[test]
fn component_root_kind_change_keeps_position() {
    // A component whose *root element* changes kind, sandwiched between two
    // host siblings — the replacement must stay in the middle.
    let driver: Driver<bool> = Driver::new(false);
    let inner = {
        let flag = driver.state.clone();
        let setter_store = driver.setter.clone();
        let render = move || -> Element {
            let (_n, setter) = use_state(|| 0u32);
            *setter_store.borrow_mut() = Some(setter.clone());
            if *flag.borrow() {
                div().child(text("mid")).into_element()
            } else {
                text("mid")
            }
        };
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(render));
        move || leaked()
    };
    let app = {
        let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(move || -> Element {
            div()
                .child(text("head"))
                .child(component(inner))
                .child(text("tail"))
                .build()
        }));
        move || leaked()
    };

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    let mut model = HostModel::default();
    reconciler.mount(component(app));
    model.apply(&reconciler.renderer_mut().take_mutations());
    assert_eq!(model.texts_under(ROOT_ID), ["head", "mid", "tail"]);

    driver.mutate(true);
    run(&mut reconciler, &mut model);
    assert_eq!(
        model.texts_under(ROOT_ID),
        ["head", "mid", "tail"],
        "component root kind change must keep its slot between siblings",
    );
}
