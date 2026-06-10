//! End-to-end navigation: mount a router, click a link, assert the page
//! swap reached the host as `SetText` mutations.

use kou_core::{Element, NoOpRenderer, Reconciler, component, div, text};
use kou_events::{ClickEvent, DomEvent, EventKind, Modifiers, MouseButton};
use kou_renderer::{HostId, Mutation};
use kou_router::{Router, link, routes, use_back, use_navigate, use_params, use_route};

/// Borrowed helper: dispatch a click on a host node.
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

/// Find the host id of the *n*-th element to attach a Click listener,
/// matching `nth` is 1-indexed.
fn nth_click_target(mutations: &[Mutation], nth: usize) -> Option<HostId> {
    mutations
        .iter()
        .filter_map(|m| match m {
            Mutation::AttachListener {
                id,
                kind: EventKind::Click,
                ..
            } => Some(*id),
            _ => None,
        })
        .nth(nth.saturating_sub(1))
}

fn home() -> Element {
    div()
        .child(text("home-page"))
        .child(link("/about", text("go-about")))
        .child(link("/users/42", text("go-profile")))
        .build()
}

fn about() -> Element {
    div().child(text("about-page")).build()
}

fn profile() -> Element {
    let params = use_params();
    let id = params.get("id").unwrap_or("?").to_owned();
    div().child(text(format!("profile-page:{id}"))).build()
}

fn router_app() -> Element {
    Router::new(routes![
        "/" => home,
        "/about" => about,
        "/users/:id" => profile,
    ])
    .initial_path("/")
    .build()
}

#[test]
fn initial_render_shows_home() {
    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(router_app));
    let mutations = reconciler.renderer_mut().take_mutations();
    assert!(
        mutations
            .iter()
            .any(|m| matches!(m, Mutation::CreateText { text, .. } if text == "home-page")),
        "initial render must show the home page: {mutations:#?}",
    );
}

#[test]
fn link_click_navigates_and_swaps_page() {
    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(router_app));
    let initial = reconciler.renderer_mut().take_mutations();

    // Listener #1 is the first `<a>` in `home()` — the "go-about" link.
    let about_target = nth_click_target(&initial, 1).expect("first link must register a click");
    click(&mut reconciler, about_target);

    let after_click = reconciler.renderer_mut().take_mutations();
    let saw_about = after_click
        .iter()
        .any(|m| matches!(m, Mutation::CreateText { text, .. } if text == "about-page"))
        || after_click
            .iter()
            .any(|m| matches!(m, Mutation::SetText { text, .. } if text == "about-page"));
    assert!(
        saw_about,
        "click on /about link must publish the about page: {after_click:#?}",
    );
}

#[test]
fn link_click_with_params_captures_id() {
    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(router_app));
    let initial = reconciler.renderer_mut().take_mutations();
    let profile_target = nth_click_target(&initial, 2).expect("second link must register a click");
    click(&mut reconciler, profile_target);

    let after_click = reconciler.renderer_mut().take_mutations();
    let saw_profile = after_click.iter().any(|m| match m {
        Mutation::CreateText { text, .. } => text == "profile-page:42",
        Mutation::SetText { text, .. } => text == "profile-page:42",
        _ => false,
    });
    assert!(
        saw_profile,
        "profile page must show the captured `:id` param: {after_click:#?}",
    );
}

#[test]
fn use_route_yields_current_path() {
    // The probe records the path it sees through `use_route` into a
    // shared cell. We mount the router at `/about`, then assert the cell
    // contains `/about` — proving the hook reads the live snapshot.
    thread_local! {
        static OBSERVED: std::cell::RefCell<String> =
            const { std::cell::RefCell::new(String::new()) };
    }
    fn probe() -> Element {
        let path = use_route();
        OBSERVED.with(|o| *o.borrow_mut() = path);
        text("probe")
    }
    fn app() -> Element {
        Router::new(routes![
            "/about" => probe,
        ])
        .initial_path("/about")
        .build()
    }

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    assert_eq!(
        OBSERVED.with(|o| o.borrow().clone()),
        "/about",
        "use_route must yield the active path",
    );
}

#[test]
fn use_route_canonicalises_initial_path() {
    // Regression: the router used to seed its path state with the *raw*
    // `initial_path` string while the history canonicalised it — so
    // `use_route()` returned `"about/"` until the first navigation and
    // exact-match active-link comparisons failed.
    thread_local! {
        static OBSERVED: std::cell::RefCell<String> =
            const { std::cell::RefCell::new(String::new()) };
    }
    fn probe() -> Element {
        let path = use_route();
        OBSERVED.with(|o| *o.borrow_mut() = path);
        text("probe")
    }
    fn app() -> Element {
        Router::new(routes![
            "/about" => probe,
        ])
        .initial_path("about/")
        .build()
    }

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    assert_eq!(
        OBSERVED.with(|o| o.borrow().clone()),
        "/about",
        "use_route must yield the canonicalised initial path",
    );
}

#[test]
fn exact_route_beats_catch_all() {
    // Regression: the catch-all `/files/*rest` used to outrank the exact
    // `/files` route, so `/files` rendered the wildcard view.
    fn files_index() -> Element {
        div().child(text("files-index")).build()
    }
    fn files_catch_all() -> Element {
        div().child(text("files-catch-all")).build()
    }
    fn app() -> Element {
        Router::new(routes![
            "/files/*rest" => files_catch_all,
            "/files" => files_index,
        ])
        .initial_path("/files")
        .build()
    }

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    let mutations = reconciler.renderer_mut().take_mutations();
    assert!(
        mutations
            .iter()
            .any(|m| matches!(m, Mutation::CreateText { text, .. } if text == "files-index")),
        "exact /files route must win over the catch-all: {mutations:#?}",
    );
}

#[test]
fn use_navigate_imperatively() {
    // Capture the `navigate` callback as soon as it's rendered, hand it to
    // the outer scope, then trigger a navigation programmatically.
    thread_local! {
        static NAV: std::cell::RefCell<Option<kou_router::NavigateFn>> =
            const { std::cell::RefCell::new(None) };
    }
    fn capturing_home() -> Element {
        let nav = use_navigate();
        NAV.with(|cell| *cell.borrow_mut() = Some(nav));
        div().child(text("home-page")).build()
    }
    fn target_page() -> Element {
        div().child(text("about-page")).build()
    }
    fn app() -> Element {
        Router::new(routes![
            "/" => capturing_home,
            "/about" => target_page,
        ])
        .initial_path("/")
        .build()
    }

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    let _ = reconciler.renderer_mut().take_mutations();

    let nav = NAV.with(|c| c.borrow().clone().expect("navigate captured"));
    nav("/about");
    reconciler.tick();

    let after = reconciler.renderer_mut().take_mutations();
    let saw_about = after.iter().any(|m| match m {
        Mutation::CreateText { text, .. } => text == "about-page",
        Mutation::SetText { text, .. } => text == "about-page",
        _ => false,
    });
    assert!(
        saw_about,
        "imperative navigate must swap to /about: {after:#?}",
    );
}

#[test]
fn use_back_returns_to_previous_path() {
    thread_local! {
        static HANDLES: std::cell::RefCell<Option<(kou_router::NavigateFn, kou_router::HistoryFn)>> =
            const { std::cell::RefCell::new(None) };
    }
    fn root_page() -> Element {
        let nav = use_navigate();
        let back = use_back();
        HANDLES.with(|c| *c.borrow_mut() = Some((nav, back)));
        div().child(text("home-page")).build()
    }
    fn about() -> Element {
        div().child(text("about-page")).build()
    }
    fn app() -> Element {
        Router::new(routes![
            "/" => root_page,
            "/about" => about,
        ])
        .initial_path("/")
        .build()
    }

    let mut reconciler = Reconciler::new(NoOpRenderer::new());
    reconciler.mount(component(app));
    let _ = reconciler.renderer_mut().take_mutations();
    let (nav, back) = HANDLES.with(|c| c.borrow().clone().expect("handles captured"));

    nav("/about");
    reconciler.tick();
    let mid = reconciler.renderer_mut().take_mutations();
    assert!(
        mid.iter().any(|m| match m {
            Mutation::CreateText { text, .. } => text == "about-page",
            Mutation::SetText { text, .. } => text == "about-page",
            _ => false,
        }),
        "navigate must land on /about first: {mid:#?}",
    );

    let moved = back();
    reconciler.tick();
    let after_back = reconciler.renderer_mut().take_mutations();
    assert!(moved, "back() must report movement when there's history");
    assert!(
        after_back.iter().any(|m| match m {
            Mutation::CreateText { text, .. } => text == "home-page",
            Mutation::SetText { text, .. } => text == "home-page",
            _ => false,
        }),
        "back() must rewind to /: {after_back:#?}",
    );
}
