//! `use_context` + `provide` integration.

use std::cell::Cell;
use std::rc::Rc;

use kou_core::{Element, NoOpRenderer, Reconciler, component, div, provide, text};
use kou_events::{ClickEvent, DomEvent, EventKind, Modifiers, MouseButton};
use kou_hooks::{use_context, use_state};
use kou_renderer::{HostId, Mutation};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Theme {
    accent: &'static str,
}

fn click(reconciler: &mut Reconciler<NoOpRenderer>, target: HostId) {
    reconciler
        .renderer_mut()
        .push_event(DomEvent::Click(ClickEvent::new(
            target,
            MouseButton::Left,
            Modifiers::empty(),
        )));
    reconciler.tick();
}

fn make_component<F>(render: F) -> impl Fn() -> Element + Copy + 'static
where
    F: Fn() -> Element + 'static,
{
    let leaked: &'static dyn Fn() -> Element = Box::leak(Box::new(render));
    move || leaked()
}

fn find_first_click(mutations: &[Mutation]) -> Option<HostId> {
    mutations.iter().find_map(|mutation| match mutation {
        Mutation::AttachListener {
            id,
            kind: EventKind::Click,
            ..
        } => Some(*id),
        _ => None,
    })
}

#[test]
fn use_context_returns_provided_value() {
    let observed = Rc::new(Cell::new(""));
    let observed_for_consumer = observed.clone();

    fn consumer_factory<F>(callback: F) -> impl Fn() -> Element + Copy + 'static
    where
        F: Fn(&'static str) + 'static,
    {
        let leaked: &'static dyn Fn(&'static str) = Box::leak(Box::new(callback));
        move || -> Element {
            let theme: Option<Theme> = use_context::<Theme>();
            let accent = theme.map(|t| t.accent).unwrap_or("none");
            leaked(accent);
            text(accent)
        }
    }

    let consumer = consumer_factory(move |accent| observed_for_consumer.set(accent));

    let app = make_component(move || -> Element {
        provide(
            Theme { accent: "red" },
            vec![div().child(component(consumer)).build()],
        )
    });

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    assert_eq!(
        observed.get(),
        "red",
        "consumer must see the provided theme"
    );
}

#[test]
fn use_context_returns_none_when_no_provider() {
    let observed = Rc::new(Cell::new(true));
    let observed_for_consumer = observed.clone();

    let app = make_component(move || -> Element {
        observed_for_consumer.set(use_context::<Theme>().is_some());
        text("done")
    });

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    assert!(!observed.get(), "no provider must yield None");
}

#[test]
fn provider_update_rerenders_subscribed_consumer() {
    // Outer component owns the theme as state, wraps a consumer in `provide`,
    // and re-renders the whole subtree when its own state flips. The
    // consumer prints the accent — we assert the second render emits a
    // SetText that contains the new accent.

    fn consumer() -> Element {
        let theme: Option<Theme> = use_context::<Theme>();
        let accent = theme.map(|t| t.accent).unwrap_or("none");
        text(format!("accent={accent}"))
    }

    fn app() -> Element {
        let (flag, set_flag) = use_state(|| false);
        let theme = Theme {
            accent: if *flag { "blue" } else { "red" },
        };
        provide(
            theme,
            vec![
                div()
                    .on_click(move |_| set_flag.update(|f| *f = !*f))
                    .child(component(consumer))
                    .build(),
            ],
        )
    }

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));

    let initial_mutations = reconciler.renderer_mut().take_mutations();
    let target = find_first_click(&initial_mutations).expect("button must register a click");
    assert!(
        initial_mutations
            .iter()
            .any(|m| matches!(m, Mutation::CreateText { text, .. } if text == "accent=red")),
        "initial render must show red accent: {initial_mutations:#?}",
    );

    click(&mut reconciler, target);
    let updated = reconciler.renderer_mut().take_mutations();
    assert!(
        updated
            .iter()
            .any(|m| matches!(m, Mutation::SetText { text, .. } if text == "accent=blue")),
        "provider update must propagate to consumer text: {updated:#?}",
    );
}
