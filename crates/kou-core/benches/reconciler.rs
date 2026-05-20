//! Reconciler micro-benchmarks.
//!
//! `js-framework-benchmark`-style scenarios run against [`NoOpRenderer`] so
//! we measure the diff/commit pipeline in isolation (no terminal, no GPU).

use std::cell::RefCell;
use std::rc::Rc;

use criterion::{Criterion, criterion_group, criterion_main};

use kou_core::{Element, IntoElement, NoOpRenderer, Reconciler, component, div, text};
use kou_hooks::{Setter, use_state};

const N: usize = 1_000;

type Items = Rc<RefCell<Vec<u32>>>;
type SetterStore = Rc<RefCell<Option<Setter<u32>>>>;

struct KeyedApp {
    render: fn() -> Element,
    items: Items,
    setter_store: SetterStore,
}

fn make_keyed_app() -> KeyedApp {
    let items: Items = Rc::new(RefCell::new((0..N as u32).collect()));
    let setter_store: SetterStore = Rc::new(RefCell::new(None));
    let items_for_app = items.clone();
    let setter_for_app = setter_store.clone();
    let render_closure = move || -> Element {
        let (_count, setter) = use_state(|| 0u32);
        *setter_for_app.borrow_mut() = Some(setter.clone());
        let snapshot = items_for_app.borrow().clone();
        let children: Vec<Element> = snapshot
            .into_iter()
            .map(|id| {
                div()
                    .key(id.to_string())
                    .child(text(format!("item {id}")))
                    .into_element()
            })
            .collect();
        div().children(children).build()
    };
    let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(render_closure));
    // Trampoline to a plain `fn` pointer so the component identity is
    // stable across benchmark iterations.
    fn render_trampoline() -> Element {
        TRAMPOLINE.with(|cell| {
            let function = cell
                .borrow()
                .expect("TRAMPOLINE installed by make_keyed_app");
            function()
        })
    }
    TRAMPOLINE.with(|cell| *cell.borrow_mut() = Some(leaked));
    KeyedApp {
        render: render_trampoline,
        items,
        setter_store,
    }
}

thread_local! {
    static TRAMPOLINE: RefCell<Option<&'static dyn Fn() -> Element>> = const { RefCell::new(None) };
}

fn bump(setter_store: &SetterStore) {
    if let Some(setter) = setter_store.borrow().as_ref() {
        setter.update(|n| *n += 1);
    }
}

fn keyed_mount(criterion: &mut Criterion) {
    criterion.bench_function("keyed_mount_1k", |bencher| {
        bencher.iter(|| {
            let KeyedApp { render, .. } = make_keyed_app();
            let mut reconciler = Reconciler::new(NoOpRenderer::new());
            reconciler.mount(component(render));
            std::hint::black_box(&reconciler);
        });
    });
}

fn keyed_swap_two(criterion: &mut Criterion) {
    criterion.bench_function("keyed_swap_two_of_1k", |bencher| {
        let KeyedApp {
            render,
            items,
            setter_store,
        } = make_keyed_app();
        let mut reconciler = Reconciler::new(NoOpRenderer::new());
        reconciler.mount(component(render));
        let _ = reconciler.renderer_mut().take_mutations();
        bencher.iter(|| {
            items.borrow_mut().swap(1, N - 2);
            bump(&setter_store);
            reconciler.tick();
            let _ = reconciler.renderer_mut().take_mutations();
        });
    });
}

fn keyed_full_reverse(criterion: &mut Criterion) {
    criterion.bench_function("keyed_reverse_1k", |bencher| {
        let KeyedApp {
            render,
            items,
            setter_store,
        } = make_keyed_app();
        let mut reconciler = Reconciler::new(NoOpRenderer::new());
        reconciler.mount(component(render));
        let _ = reconciler.renderer_mut().take_mutations();
        bencher.iter(|| {
            items.borrow_mut().reverse();
            bump(&setter_store);
            reconciler.tick();
            let _ = reconciler.renderer_mut().take_mutations();
        });
    });
}

fn keyed_remove_half(criterion: &mut Criterion) {
    criterion.bench_function("keyed_remove_half_1k", |bencher| {
        bencher.iter(|| {
            let KeyedApp {
                render,
                items,
                setter_store,
            } = make_keyed_app();
            let mut reconciler = Reconciler::new(NoOpRenderer::new());
            reconciler.mount(component(render));
            let _ = reconciler.renderer_mut().take_mutations();
            items.borrow_mut().retain(|value| value % 2 == 0);
            bump(&setter_store);
            reconciler.tick();
            std::hint::black_box(&reconciler);
        });
    });
}

criterion_group!(
    benches,
    keyed_mount,
    keyed_swap_two,
    keyed_full_reverse,
    keyed_remove_half,
);
criterion_main!(benches);
