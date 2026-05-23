//! kou-core — the framework brain.
//!
//! Owns the fiber tree, hook storage, scopes, reconciler and commit pipeline.
//! Renderers consume the [`Mutation`](kou_renderer::Mutation)s produced here;
//! hooks talk to the active runtime through this crate's `runtime` module.

#![deny(missing_debug_implementations)]

pub mod aria;
mod builder;
mod commit;
mod element;
mod fiber;
mod node_ref;
mod noop;
mod reconciler;
mod runtime;
pub mod scheduler;
mod scope;

pub use aria::{
    AriaAttributes, AriaAutocomplete, AriaCurrent, AriaHasPopup, AriaInvalid, AriaLive,
    AriaOrientation, AriaSort, AriaTristate, Role,
};
pub use builder::{
    // Tag-type ZSTs (the most commonly referenced ones — the rest stay
    // reachable via `kou_core::builder::…` if user code ever needs them).
    AElementType,
    AbbrElementType,
    AddressElementType,
    // Generic builder + marker types
    AnyElementType,
    AreaElementType,
    ArticleElementType,
    AsideElementType,
    AudioElementType,
    BElementType,
    BaseElementType,
    BlockquoteElementType,
    BodyElementType,
    BrElementType,
    ButtonElementType,
    CanvasElementType,
    CaptionElementType,
    CiteElementType,
    CodeElementType,
    ColElementType,
    ColgroupElementType,
    CommentElementType,
    CustomElementType,
    DatalistElementType,
    DdElementType,
    DelElementType,
    DetailsElementType,
    DialogElementType,
    DivElementType,
    DlElementType,
    DtElementType,
    ElementBuilder,
    ElementType,
    EmElementType,
    EmbedElementType,
    FieldsetElementType,
    FigcaptionElementType,
    FigureElementType,
    FooterElementType,
    FormElementType,
    FragmentElementType,
    H1ElementType,
    H2ElementType,
    H3ElementType,
    H4ElementType,
    H5ElementType,
    H6ElementType,
    HeadElementType,
    HeaderElementType,
    HrElementType,
    HtmlElementType,
    IElementType,
    IframeElementType,
    ImgElementType,
    InputElementType,
    InsElementType,
    IntoElement,
    KbdElementType,
    LabelElementType,
    LegendElementType,
    LiElementType,
    LinkElementType,
    MainElementType,
    MapElementType,
    MarkElementType,
    MetaElementType,
    MeterElementType,
    NavElementType,
    NoScriptElementType,
    ObjectElementType,
    OlElementType,
    OptgroupElementType,
    OptionElementType,
    OutputElementType,
    PElementType,
    PictureElementType,
    PortalElementType,
    PreElementType,
    ProgressElementType,
    QElementType,
    SElementType,
    SampElementType,
    ScriptElementType,
    SectionElementType,
    SelectElementType,
    SlotElementType,
    SmallElementType,
    SourceElementType,
    SpanElementType,
    StrongElementType,
    StyleElementType,
    SubElementType,
    SummaryElementType,
    SupElementType,
    SvgElementType,
    TableElementType,
    TbodyElementType,
    TdElementType,
    TemplateElementType,
    TextareaElementType,
    TfootElementType,
    ThElementType,
    TheadElementType,
    TimeElementType,
    TitleElementType,
    TrElementType,
    TrackElementType,
    UElementType,
    UlElementType,
    VarElementType,
    VideoElementType,
    WbrElementType,
};
pub use builder::{
    a, abbr, address, area, article, aside, audio, b, base, blockquote, body, br, button, canvas,
    caption, cite, code, col, colgroup, comment, custom, datalist, dd, del, details, dialog, div,
    dl, dt, em, embed, fieldset, figcaption, figure, footer, form, fragment, h1, h2, h3, h4, h5,
    h6, head, header, hr, html, i, iframe, img, input, ins, kbd, label, legend, li, link, main_,
    map_, mark, meta, meter, nav, noscript, object_, ol, optgroup, option, output, p, picture,
    portal, pre, progress, q, s, samp, script, section, select, slot, small, source, span, strong,
    style_, sub, summary, sup, svg, table, tbody, td, template, text, textarea, tfoot, th, thead,
    time, title, tr, track, u, ul, var_, video, wbr,
};
pub use commit::commit;
pub use element::{
    ComponentElement, ContextElement, ContextValue, Element, ErrorInfo, EventHandler, HostElement,
    PortalTarget, component, provide,
};
pub use fiber::{Fiber, FiberArena, FiberFlags, FiberId, FiberKind};
pub use node_ref::NodeRef;
pub use noop::NoOpRenderer;
pub use reconciler::Reconciler;
pub use runtime::{
    ActiveRender, ContextEntry, PendingUpdate, Runtime, RuntimeHandle, UpdateFn,
    current_render_runtime, current_render_scope, panic_message, with_active_hooks,
    with_active_render, with_active_render_data,
};
pub use scheduler::{
    Lane, SchedulerCallback, SchedulerRuntime, SyncRuntime, TransitionGuard, WorkBudget,
    current_lane, with_lane,
};
pub use scope::{HookSlot, HookStorage, ScopeId, ScopeState};

// Re-export the contract for downstream users.
pub use kou_events;
pub use kou_renderer;
pub use kou_style;

/// Re-export of [`kou_renderer::ValidityState`] — the contract type forms
/// pass to a future `useValidity` hook.
pub use kou_renderer::ValidityState;
