//! HTML / ARIA / framework attribute registry.
//!
//! [`AttrName`] enumerates the static set of attributes the framework knows
//! about (and can therefore type-check). Three escape hatches —
//! [`AttrName::Data`], [`AttrName::Aria`], [`AttrName::Custom`] — cover the
//! long tail of `data-*`, rare `aria-*` and arbitrary attribute names.
//!
//! Every variant exposes:
//!
//! * [`AttrName::name`] — the canonical kebab-case attribute name as written
//!   in HTML (`AriaLabel → "aria-label"`, `Data("foo") → "data-foo"`).
//! * [`AttrName::is_boolean`] — whether `false` means *absent*, not
//!   `="false"` (the 26 WHATWG boolean attributes).
//! * [`AttrName::prop_mode`] — whether the renderer should reach for
//!   `setAttribute` or assign to a JS property; see [`PropMode`].
//! * [`AttrName::is_volatile`] — `value` / `checked` / `selected` /
//!   `indeterminate` — must be re-applied every render to override user
//!   input on controlled components.

use std::borrow::Cow;

/// How a renderer should write an attribute onto the host node.
///
/// See the table in §2.6 of `PLAN-2_0.md` for the volatile property
/// whitelist (`value`, `checked`, `selected`, …).
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum PropMode {
    /// `element.setAttribute("name", value)` — the default.
    Attribute,
    /// `element.name = value` — bypasses the HTML attribute layer.
    Property,
    /// Normally an attribute, but force-overridden each render.
    AttributeVolatile,
    /// Normally a property, but force-overridden each render. Used for
    /// controlled `<input>`, `<textarea>`, `<select>` `value` / `checked`.
    PropertyVolatile,
    /// "Auto" — renderer picks based on its own whitelist. Acts like
    /// [`PropMode::Attribute`] when the renderer has no opinion.
    Auto,
}

/// Named attribute (HTML core + ARIA + framework-defined names).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
#[non_exhaustive]
pub enum AttrName {
    // ── Global core ────────────────────────────────────────────────────
    Id,
    Class,
    Title,
    Lang,
    Dir,
    Style,
    TabIndex,
    AccessKey,
    ContentEditable,
    Draggable,
    Hidden,
    Inert,
    InputMode,
    Is,
    Nonce,
    Slot,
    SpellCheck,
    Translate,
    AutoCapitalize,
    AutoCorrect,
    AutoFocus,
    EnterKeyHint,
    Popover,
    VirtualKeyboardPolicy,
    WritingSuggestions,

    // ── ARIA role ──────────────────────────────────────────────────────
    Role,

    // ── Link / anchor ──────────────────────────────────────────────────
    Href,
    Target,
    Rel,
    Download,
    HrefLang,
    Ping,
    ReferrerPolicy,

    // ── Form ───────────────────────────────────────────────────────────
    Name,
    Value,
    DefaultValue,
    Type,
    For,
    Form,
    Action,
    Method,
    EncType,
    NoValidate,
    AcceptCharset,
    AutoComplete,
    Disabled,
    ReadOnly,
    Required,
    Multiple,
    MinLength,
    MaxLength,
    Min,
    Max,
    Step,
    Pattern,
    Placeholder,
    Accept,
    Capture,
    Checked,
    DefaultChecked,
    Selected,
    DefaultSelected,
    Size,
    Cols,
    Rows,
    Wrap,
    List,
    FormAction,
    FormEncType,
    FormMethod,
    FormNoValidate,
    FormTarget,
    DirName,
    PopoverTarget,
    PopoverTargetAction,
    /// `indeterminate` exists only as a JS property on `<input type=checkbox>`.
    Indeterminate,

    // ── Media / image ──────────────────────────────────────────────────
    Src,
    SrcSet,
    Sizes,
    Alt,
    Width,
    Height,
    Loading,
    Decoding,
    CrossOrigin,
    Integrity,
    FetchPriority,
    Poster,
    Controls,
    ControlsList,
    AutoPlay,
    Loop,
    Muted,
    Preload,
    PlaysInline,
    DisablePictureInPicture,
    DisableRemotePlayback,
    Kind,
    SrcLang,
    Label,
    Default,
    Coords,
    Shape,
    UseMap,
    IsMap,

    // ── Iframe ─────────────────────────────────────────────────────────
    Sandbox,
    Allow,
    AllowFullscreen,
    SrcDoc,

    // ── Table ──────────────────────────────────────────────────────────
    ColSpan,
    RowSpan,
    Headers,
    Scope,
    Span,
    AbbrAttr,

    // ── Script ─────────────────────────────────────────────────────────
    Async,
    Defer,
    NoModule,
    Blocking,

    // ── Meta / Link ────────────────────────────────────────────────────
    HttpEquiv,
    Charset,
    Media,
    As,
    ImageSrcSet,
    ImageSizes,

    // ── Details / Dialog ───────────────────────────────────────────────
    Open,

    // ── Lists / time ───────────────────────────────────────────────────
    Reversed,
    Start,
    DateTime,
    Cite,

    // ── ARIA shortcuts ─────────────────────────────────────────────────
    AriaLabel,
    AriaLabelledBy,
    AriaDescribedBy,
    AriaHidden,
    AriaExpanded,
    AriaPressed,
    AriaChecked,
    AriaSelected,
    AriaCurrent,
    AriaLive,
    AriaAtomic,
    AriaBusy,
    AriaDisabled,
    AriaInvalid,
    AriaRequired,
    AriaReadOnly,
    AriaModal,
    AriaHasPopup,
    AriaControls,
    AriaOwns,
    AriaActiveDescendant,
    AriaRoleDescription,
    AriaValueMin,
    AriaValueMax,
    AriaValueNow,
    AriaValueText,
    AriaOrientation,
    AriaSort,
    AriaMultiline,
    AriaMultiSelectable,
    AriaPlaceholder,
    AriaLevel,
    AriaSetSize,
    AriaPosInSet,
    AriaColCount,
    AriaColIndex,
    AriaColSpan,
    AriaRowCount,
    AriaRowIndex,
    AriaRowSpan,
    AriaAutoComplete,
    AriaKeyShortcuts,
    AriaErrorMessage,
    AriaDetails,
    AriaFlowTo,
    AriaRelevant,
    AriaDescription,

    // ── Dynamic-name escape hatches ────────────────────────────────────
    /// `data-*` — name carries the suffix, e.g. `Data("foo")` ⇒ `data-foo`.
    Data(&'static str),
    /// `aria-*` — for the rare attributes not in the shortcut list above.
    Aria(&'static str),
    /// Fully custom name — used by web-components and unknown attributes.
    Custom(&'static str),
}

impl AttrName {
    /// Canonical attribute name as written in HTML markup.
    ///
    /// Returns `Cow::Borrowed` for the static variants — zero allocations —
    /// and `Cow::Owned` for the dynamic ones (`Data` / `Aria` / `Custom`),
    /// where the prefix has to be glued onto the suffix at runtime.
    pub fn name(&self) -> Cow<'static, str> {
        match self {
            AttrName::Data(suffix) => Cow::Owned(format!("data-{suffix}")),
            AttrName::Aria(suffix) => Cow::Owned(format!("aria-{suffix}")),
            AttrName::Custom(name) => Cow::Borrowed(name),
            other => Cow::Borrowed(other.static_name()),
        }
    }

    /// Static-name lookup for every non-dynamic variant. Returns `""` for
    /// `Data` / `Aria` / `Custom` — callers should go through
    /// [`AttrName::name`] instead.
    pub const fn static_name(&self) -> &'static str {
        match self {
            AttrName::Id => "id",
            AttrName::Class => "class",
            AttrName::Title => "title",
            AttrName::Lang => "lang",
            AttrName::Dir => "dir",
            AttrName::Style => "style",
            AttrName::TabIndex => "tabindex",
            AttrName::AccessKey => "accesskey",
            AttrName::ContentEditable => "contenteditable",
            AttrName::Draggable => "draggable",
            AttrName::Hidden => "hidden",
            AttrName::Inert => "inert",
            AttrName::InputMode => "inputmode",
            AttrName::Is => "is",
            AttrName::Nonce => "nonce",
            AttrName::Slot => "slot",
            AttrName::SpellCheck => "spellcheck",
            AttrName::Translate => "translate",
            AttrName::AutoCapitalize => "autocapitalize",
            AttrName::AutoCorrect => "autocorrect",
            AttrName::AutoFocus => "autofocus",
            AttrName::EnterKeyHint => "enterkeyhint",
            AttrName::Popover => "popover",
            AttrName::VirtualKeyboardPolicy => "virtualkeyboardpolicy",
            AttrName::WritingSuggestions => "writingsuggestions",

            AttrName::Role => "role",

            AttrName::Href => "href",
            AttrName::Target => "target",
            AttrName::Rel => "rel",
            AttrName::Download => "download",
            AttrName::HrefLang => "hreflang",
            AttrName::Ping => "ping",
            AttrName::ReferrerPolicy => "referrerpolicy",

            AttrName::Name => "name",
            AttrName::Value => "value",
            AttrName::DefaultValue => "defaultValue",
            AttrName::Type => "type",
            AttrName::For => "for",
            AttrName::Form => "form",
            AttrName::Action => "action",
            AttrName::Method => "method",
            AttrName::EncType => "enctype",
            AttrName::NoValidate => "novalidate",
            AttrName::AcceptCharset => "accept-charset",
            AttrName::AutoComplete => "autocomplete",
            AttrName::Disabled => "disabled",
            AttrName::ReadOnly => "readonly",
            AttrName::Required => "required",
            AttrName::Multiple => "multiple",
            AttrName::MinLength => "minlength",
            AttrName::MaxLength => "maxlength",
            AttrName::Min => "min",
            AttrName::Max => "max",
            AttrName::Step => "step",
            AttrName::Pattern => "pattern",
            AttrName::Placeholder => "placeholder",
            AttrName::Accept => "accept",
            AttrName::Capture => "capture",
            AttrName::Checked => "checked",
            AttrName::DefaultChecked => "defaultChecked",
            AttrName::Selected => "selected",
            AttrName::DefaultSelected => "defaultSelected",
            AttrName::Size => "size",
            AttrName::Cols => "cols",
            AttrName::Rows => "rows",
            AttrName::Wrap => "wrap",
            AttrName::List => "list",
            AttrName::FormAction => "formaction",
            AttrName::FormEncType => "formenctype",
            AttrName::FormMethod => "formmethod",
            AttrName::FormNoValidate => "formnovalidate",
            AttrName::FormTarget => "formtarget",
            AttrName::DirName => "dirname",
            AttrName::PopoverTarget => "popovertarget",
            AttrName::PopoverTargetAction => "popovertargetaction",
            AttrName::Indeterminate => "indeterminate",

            AttrName::Src => "src",
            AttrName::SrcSet => "srcset",
            AttrName::Sizes => "sizes",
            AttrName::Alt => "alt",
            AttrName::Width => "width",
            AttrName::Height => "height",
            AttrName::Loading => "loading",
            AttrName::Decoding => "decoding",
            AttrName::CrossOrigin => "crossorigin",
            AttrName::Integrity => "integrity",
            AttrName::FetchPriority => "fetchpriority",
            AttrName::Poster => "poster",
            AttrName::Controls => "controls",
            AttrName::ControlsList => "controlslist",
            AttrName::AutoPlay => "autoplay",
            AttrName::Loop => "loop",
            AttrName::Muted => "muted",
            AttrName::Preload => "preload",
            AttrName::PlaysInline => "playsinline",
            AttrName::DisablePictureInPicture => "disablepictureinpicture",
            AttrName::DisableRemotePlayback => "disableremoteplayback",
            AttrName::Kind => "kind",
            AttrName::SrcLang => "srclang",
            AttrName::Label => "label",
            AttrName::Default => "default",
            AttrName::Coords => "coords",
            AttrName::Shape => "shape",
            AttrName::UseMap => "usemap",
            AttrName::IsMap => "ismap",

            AttrName::Sandbox => "sandbox",
            AttrName::Allow => "allow",
            AttrName::AllowFullscreen => "allowfullscreen",
            AttrName::SrcDoc => "srcdoc",

            AttrName::ColSpan => "colspan",
            AttrName::RowSpan => "rowspan",
            AttrName::Headers => "headers",
            AttrName::Scope => "scope",
            AttrName::Span => "span",
            AttrName::AbbrAttr => "abbr",

            AttrName::Async => "async",
            AttrName::Defer => "defer",
            AttrName::NoModule => "nomodule",
            AttrName::Blocking => "blocking",

            AttrName::HttpEquiv => "http-equiv",
            AttrName::Charset => "charset",
            AttrName::Media => "media",
            AttrName::As => "as",
            AttrName::ImageSrcSet => "imagesrcset",
            AttrName::ImageSizes => "imagesizes",

            AttrName::Open => "open",

            AttrName::Reversed => "reversed",
            AttrName::Start => "start",
            AttrName::DateTime => "datetime",
            AttrName::Cite => "cite",

            AttrName::AriaLabel => "aria-label",
            AttrName::AriaLabelledBy => "aria-labelledby",
            AttrName::AriaDescribedBy => "aria-describedby",
            AttrName::AriaHidden => "aria-hidden",
            AttrName::AriaExpanded => "aria-expanded",
            AttrName::AriaPressed => "aria-pressed",
            AttrName::AriaChecked => "aria-checked",
            AttrName::AriaSelected => "aria-selected",
            AttrName::AriaCurrent => "aria-current",
            AttrName::AriaLive => "aria-live",
            AttrName::AriaAtomic => "aria-atomic",
            AttrName::AriaBusy => "aria-busy",
            AttrName::AriaDisabled => "aria-disabled",
            AttrName::AriaInvalid => "aria-invalid",
            AttrName::AriaRequired => "aria-required",
            AttrName::AriaReadOnly => "aria-readonly",
            AttrName::AriaModal => "aria-modal",
            AttrName::AriaHasPopup => "aria-haspopup",
            AttrName::AriaControls => "aria-controls",
            AttrName::AriaOwns => "aria-owns",
            AttrName::AriaActiveDescendant => "aria-activedescendant",
            AttrName::AriaRoleDescription => "aria-roledescription",
            AttrName::AriaValueMin => "aria-valuemin",
            AttrName::AriaValueMax => "aria-valuemax",
            AttrName::AriaValueNow => "aria-valuenow",
            AttrName::AriaValueText => "aria-valuetext",
            AttrName::AriaOrientation => "aria-orientation",
            AttrName::AriaSort => "aria-sort",
            AttrName::AriaMultiline => "aria-multiline",
            AttrName::AriaMultiSelectable => "aria-multiselectable",
            AttrName::AriaPlaceholder => "aria-placeholder",
            AttrName::AriaLevel => "aria-level",
            AttrName::AriaSetSize => "aria-setsize",
            AttrName::AriaPosInSet => "aria-posinset",
            AttrName::AriaColCount => "aria-colcount",
            AttrName::AriaColIndex => "aria-colindex",
            AttrName::AriaColSpan => "aria-colspan",
            AttrName::AriaRowCount => "aria-rowcount",
            AttrName::AriaRowIndex => "aria-rowindex",
            AttrName::AriaRowSpan => "aria-rowspan",
            AttrName::AriaAutoComplete => "aria-autocomplete",
            AttrName::AriaKeyShortcuts => "aria-keyshortcuts",
            AttrName::AriaErrorMessage => "aria-errormessage",
            AttrName::AriaDetails => "aria-details",
            AttrName::AriaFlowTo => "aria-flowto",
            AttrName::AriaRelevant => "aria-relevant",
            AttrName::AriaDescription => "aria-description",

            // Dynamic variants — callers should use `name()` which returns
            // the glued-together form. Returning the empty string here lets
            // `static_name` stay `const fn`.
            AttrName::Data(_) | AttrName::Aria(_) | AttrName::Custom(_) => "",
        }
    }

    /// Whether the attribute behaves as a *boolean* attribute per WHATWG:
    /// `true` means present, `false` means absent — never serialised as
    /// `="false"`. The list matches the 26 documented in the HTML standard.
    pub const fn is_boolean(self) -> bool {
        matches!(
            self,
            AttrName::Disabled
                | AttrName::Checked
                | AttrName::DefaultChecked
                | AttrName::Selected
                | AttrName::DefaultSelected
                | AttrName::Hidden
                | AttrName::ReadOnly
                | AttrName::Required
                | AttrName::Multiple
                | AttrName::AutoFocus
                | AttrName::AutoPlay
                | AttrName::Loop
                | AttrName::Muted
                | AttrName::Controls
                | AttrName::Inert
                | AttrName::NoValidate
                | AttrName::NoModule
                | AttrName::Async
                | AttrName::Defer
                | AttrName::Open
                | AttrName::Reversed
                | AttrName::Default
                | AttrName::PlaysInline
                | AttrName::DisablePictureInPicture
                | AttrName::DisableRemotePlayback
                | AttrName::FormNoValidate
                | AttrName::AllowFullscreen
                | AttrName::IsMap
        )
    }

    /// Renderer-level strategy for writing the attribute. See [`PropMode`].
    pub const fn prop_mode(self) -> PropMode {
        match self {
            AttrName::Value | AttrName::Checked | AttrName::Selected => PropMode::PropertyVolatile,
            AttrName::Indeterminate => PropMode::Property,
            AttrName::DefaultValue | AttrName::DefaultChecked | AttrName::DefaultSelected => {
                PropMode::Attribute
            }
            _ => PropMode::Auto,
        }
    }

    /// Volatile attributes must be re-applied every render even when the
    /// framework can't see a value change — the user (or the browser) may
    /// have overwritten the live property since the last commit.
    pub const fn is_volatile(self) -> bool {
        matches!(
            self,
            AttrName::Value | AttrName::Checked | AttrName::Selected | AttrName::Indeterminate
        )
    }
}
