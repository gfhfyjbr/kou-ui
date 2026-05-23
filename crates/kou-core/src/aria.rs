//! ARIA roles, states and properties.
//!
//! Encodes the ARIA 1.2 role taxonomy and the typed enums for the ARIA
//! attributes that take a constrained vocabulary (`aria-current`,
//! `aria-live`, `aria-haspopup`, …). [`AriaAttributes`] is implemented on
//! every [`ElementBuilder`](crate::ElementBuilder) so chained `.role(…)`
//! and `.aria_*(…)` calls Just Work on any tag.

use kou_renderer::{AttrName, AttrValue};

use crate::builder::{ElementBuilder, ElementType};

/// ARIA role taxonomy (1.2).
///
/// Includes the landmark, widget, document-structure, live-region and
/// window role groups. `Custom("foo")` is the escape hatch for the rare
/// non-standard roles.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum Role {
    // Landmark
    Banner,
    Complementary,
    ContentInfo,
    Form,
    Main,
    Navigation,
    Region,
    Search,

    // Widget
    Button,
    Checkbox,
    GridCell,
    Link,
    MenuItem,
    MenuItemCheckbox,
    MenuItemRadio,
    Option,
    ProgressBar,
    Radio,
    ScrollBar,
    SearchBox,
    Separator,
    Slider,
    SpinButton,
    Switch,
    Tab,
    TabPanel,
    TextBox,
    TreeItem,
    ComboBox,
    Grid,
    ListBox,
    Menu,
    MenuBar,
    RadioGroup,
    TabList,
    Tree,
    TreeGrid,

    // Document structure
    Application,
    Article,
    Blockquote,
    Caption,
    Cell,
    Code,
    ColumnHeader,
    Definition,
    Deletion,
    Directory,
    Document,
    Emphasis,
    Feed,
    Figure,
    Generic,
    Group,
    Heading,
    Img,
    Insertion,
    List,
    ListItem,
    Mark,
    Math,
    Meter,
    None_,
    Note,
    Paragraph,
    Presentation,
    Row,
    RowGroup,
    RowHeader,
    Strong,
    Subscript,
    Superscript,
    Suggestion,
    Table,
    Term,
    Time,
    Toolbar,
    Tooltip,

    // Live region
    Alert,
    Log,
    Marquee,
    Status,
    Timer,

    // Window
    AlertDialog,
    Dialog,

    // Custom
    Custom(&'static str),
}

impl Role {
    /// Canonical lower-case role name as written in the `role="…"` attribute.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Banner => "banner",
            Self::Complementary => "complementary",
            Self::ContentInfo => "contentinfo",
            Self::Form => "form",
            Self::Main => "main",
            Self::Navigation => "navigation",
            Self::Region => "region",
            Self::Search => "search",

            Self::Button => "button",
            Self::Checkbox => "checkbox",
            Self::GridCell => "gridcell",
            Self::Link => "link",
            Self::MenuItem => "menuitem",
            Self::MenuItemCheckbox => "menuitemcheckbox",
            Self::MenuItemRadio => "menuitemradio",
            Self::Option => "option",
            Self::ProgressBar => "progressbar",
            Self::Radio => "radio",
            Self::ScrollBar => "scrollbar",
            Self::SearchBox => "searchbox",
            Self::Separator => "separator",
            Self::Slider => "slider",
            Self::SpinButton => "spinbutton",
            Self::Switch => "switch",
            Self::Tab => "tab",
            Self::TabPanel => "tabpanel",
            Self::TextBox => "textbox",
            Self::TreeItem => "treeitem",
            Self::ComboBox => "combobox",
            Self::Grid => "grid",
            Self::ListBox => "listbox",
            Self::Menu => "menu",
            Self::MenuBar => "menubar",
            Self::RadioGroup => "radiogroup",
            Self::TabList => "tablist",
            Self::Tree => "tree",
            Self::TreeGrid => "treegrid",

            Self::Application => "application",
            Self::Article => "article",
            Self::Blockquote => "blockquote",
            Self::Caption => "caption",
            Self::Cell => "cell",
            Self::Code => "code",
            Self::ColumnHeader => "columnheader",
            Self::Definition => "definition",
            Self::Deletion => "deletion",
            Self::Directory => "directory",
            Self::Document => "document",
            Self::Emphasis => "emphasis",
            Self::Feed => "feed",
            Self::Figure => "figure",
            Self::Generic => "generic",
            Self::Group => "group",
            Self::Heading => "heading",
            Self::Img => "img",
            Self::Insertion => "insertion",
            Self::List => "list",
            Self::ListItem => "listitem",
            Self::Mark => "mark",
            Self::Math => "math",
            Self::Meter => "meter",
            Self::None_ => "none",
            Self::Note => "note",
            Self::Paragraph => "paragraph",
            Self::Presentation => "presentation",
            Self::Row => "row",
            Self::RowGroup => "rowgroup",
            Self::RowHeader => "rowheader",
            Self::Strong => "strong",
            Self::Subscript => "subscript",
            Self::Superscript => "superscript",
            Self::Suggestion => "suggestion",
            Self::Table => "table",
            Self::Term => "term",
            Self::Time => "time",
            Self::Toolbar => "toolbar",
            Self::Tooltip => "tooltip",

            Self::Alert => "alert",
            Self::Log => "log",
            Self::Marquee => "marquee",
            Self::Status => "status",
            Self::Timer => "timer",

            Self::AlertDialog => "alertdialog",
            Self::Dialog => "dialog",

            Self::Custom(s) => s,
        }
    }
}

// ── Constrained-vocabulary ARIA value enums ───────────────────────────────

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AriaTristate {
    True,
    False,
    Mixed,
}
impl AriaTristate {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::True => "true",
            Self::False => "false",
            Self::Mixed => "mixed",
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AriaCurrent {
    True,
    False,
    Page,
    Step,
    Location,
    Date,
    Time,
}
impl AriaCurrent {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::True => "true",
            Self::False => "false",
            Self::Page => "page",
            Self::Step => "step",
            Self::Location => "location",
            Self::Date => "date",
            Self::Time => "time",
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AriaLive {
    Off,
    Polite,
    Assertive,
}
impl AriaLive {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Polite => "polite",
            Self::Assertive => "assertive",
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AriaInvalid {
    True,
    False,
    Grammar,
    Spelling,
}
impl AriaInvalid {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::True => "true",
            Self::False => "false",
            Self::Grammar => "grammar",
            Self::Spelling => "spelling",
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AriaHasPopup {
    True,
    False,
    Menu,
    Listbox,
    Tree,
    Grid,
    Dialog,
}
impl AriaHasPopup {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::True => "true",
            Self::False => "false",
            Self::Menu => "menu",
            Self::Listbox => "listbox",
            Self::Tree => "tree",
            Self::Grid => "grid",
            Self::Dialog => "dialog",
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AriaOrientation {
    Horizontal,
    Vertical,
    Undefined,
}
impl AriaOrientation {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
            Self::Undefined => "undefined",
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AriaSort {
    None_,
    Ascending,
    Descending,
    Other,
}
impl AriaSort {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None_ => "none",
            Self::Ascending => "ascending",
            Self::Descending => "descending",
            Self::Other => "other",
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AriaAutocomplete {
    None_,
    Inline,
    List,
    Both,
}
impl AriaAutocomplete {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None_ => "none",
            Self::Inline => "inline",
            Self::List => "list",
            Self::Both => "both",
        }
    }
}

// ── AriaAttributes trait ──────────────────────────────────────────────────

/// Chainable ARIA-state setters available on every host element builder.
///
/// Each method maps to a single `Mutation::SetAttribute` with the typed
/// value serialized by the renderer.
pub trait AriaAttributes: Sized {
    fn role(self, r: Role) -> Self;
    fn aria_label(self, v: impl Into<String>) -> Self;
    fn aria_labelled_by(self, v: impl Into<String>) -> Self;
    fn aria_described_by(self, v: impl Into<String>) -> Self;
    fn aria_hidden(self, v: bool) -> Self;
    fn aria_expanded(self, v: bool) -> Self;
    fn aria_pressed(self, v: AriaTristate) -> Self;
    fn aria_checked(self, v: AriaTristate) -> Self;
    fn aria_selected(self, v: bool) -> Self;
    fn aria_current(self, v: AriaCurrent) -> Self;
    fn aria_live(self, v: AriaLive) -> Self;
    fn aria_atomic(self, v: bool) -> Self;
    fn aria_busy(self, v: bool) -> Self;
    fn aria_disabled(self, v: bool) -> Self;
    fn aria_invalid(self, v: AriaInvalid) -> Self;
    fn aria_required(self, v: bool) -> Self;
    fn aria_readonly(self, v: bool) -> Self;
    fn aria_modal(self, v: bool) -> Self;
    fn aria_haspopup(self, v: AriaHasPopup) -> Self;
    fn aria_controls(self, v: impl Into<String>) -> Self;
    fn aria_owns(self, v: impl Into<String>) -> Self;
    fn aria_active_descendant(self, v: impl Into<String>) -> Self;
    fn aria_value_min(self, v: f64) -> Self;
    fn aria_value_max(self, v: f64) -> Self;
    fn aria_value_now(self, v: f64) -> Self;
    fn aria_value_text(self, v: impl Into<String>) -> Self;
    fn aria_orientation(self, v: AriaOrientation) -> Self;
    fn aria_sort(self, v: AriaSort) -> Self;
    fn aria_level(self, v: u8) -> Self;
    fn aria_set_size(self, v: i32) -> Self;
    fn aria_pos_in_set(self, v: i32) -> Self;
    fn aria_col_count(self, v: i32) -> Self;
    fn aria_col_index(self, v: i32) -> Self;
    fn aria_col_span(self, v: u32) -> Self;
    fn aria_row_count(self, v: i32) -> Self;
    fn aria_row_index(self, v: i32) -> Self;
    fn aria_row_span(self, v: u32) -> Self;
    fn aria_multiline(self, v: bool) -> Self;
    fn aria_multi_selectable(self, v: bool) -> Self;
    fn aria_placeholder(self, v: impl Into<String>) -> Self;
    fn aria_autocomplete(self, v: AriaAutocomplete) -> Self;
    fn aria_key_shortcuts(self, v: impl Into<String>) -> Self;
    fn aria_role_description(self, v: impl Into<String>) -> Self;
    fn aria_error_message(self, v: impl Into<String>) -> Self;
    fn aria_details(self, v: impl Into<String>) -> Self;
    fn aria_flow_to(self, v: impl Into<String>) -> Self;
    fn aria_relevant(self, v: impl Into<String>) -> Self;
    fn aria_description(self, v: impl Into<String>) -> Self;
}

impl<T: ElementType> AriaAttributes for ElementBuilder<T> {
    fn role(self, r: Role) -> Self {
        self.attr(
            AttrName::Role,
            AttrValue::Str(std::borrow::Cow::Borrowed(r.as_str())),
        )
    }
    fn aria_label(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaLabel, v.into())
    }
    fn aria_labelled_by(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaLabelledBy, v.into())
    }
    fn aria_described_by(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaDescribedBy, v.into())
    }
    fn aria_hidden(self, v: bool) -> Self {
        self.attr(AttrName::AriaHidden, v)
    }
    fn aria_expanded(self, v: bool) -> Self {
        self.attr(AttrName::AriaExpanded, v)
    }
    fn aria_pressed(self, v: AriaTristate) -> Self {
        self.attr(
            AttrName::AriaPressed,
            AttrValue::Str(std::borrow::Cow::Borrowed(v.as_str())),
        )
    }
    fn aria_checked(self, v: AriaTristate) -> Self {
        self.attr(
            AttrName::AriaChecked,
            AttrValue::Str(std::borrow::Cow::Borrowed(v.as_str())),
        )
    }
    fn aria_selected(self, v: bool) -> Self {
        self.attr(AttrName::AriaSelected, v)
    }
    fn aria_current(self, v: AriaCurrent) -> Self {
        self.attr(
            AttrName::AriaCurrent,
            AttrValue::Str(std::borrow::Cow::Borrowed(v.as_str())),
        )
    }
    fn aria_live(self, v: AriaLive) -> Self {
        self.attr(
            AttrName::AriaLive,
            AttrValue::Str(std::borrow::Cow::Borrowed(v.as_str())),
        )
    }
    fn aria_atomic(self, v: bool) -> Self {
        self.attr(AttrName::AriaAtomic, v)
    }
    fn aria_busy(self, v: bool) -> Self {
        self.attr(AttrName::AriaBusy, v)
    }
    fn aria_disabled(self, v: bool) -> Self {
        self.attr(AttrName::AriaDisabled, v)
    }
    fn aria_invalid(self, v: AriaInvalid) -> Self {
        self.attr(
            AttrName::AriaInvalid,
            AttrValue::Str(std::borrow::Cow::Borrowed(v.as_str())),
        )
    }
    fn aria_required(self, v: bool) -> Self {
        self.attr(AttrName::AriaRequired, v)
    }
    fn aria_readonly(self, v: bool) -> Self {
        self.attr(AttrName::AriaReadOnly, v)
    }
    fn aria_modal(self, v: bool) -> Self {
        self.attr(AttrName::AriaModal, v)
    }
    fn aria_haspopup(self, v: AriaHasPopup) -> Self {
        self.attr(
            AttrName::AriaHasPopup,
            AttrValue::Str(std::borrow::Cow::Borrowed(v.as_str())),
        )
    }
    fn aria_controls(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaControls, v.into())
    }
    fn aria_owns(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaOwns, v.into())
    }
    fn aria_active_descendant(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaActiveDescendant, v.into())
    }
    fn aria_value_min(self, v: f64) -> Self {
        self.attr(AttrName::AriaValueMin, v)
    }
    fn aria_value_max(self, v: f64) -> Self {
        self.attr(AttrName::AriaValueMax, v)
    }
    fn aria_value_now(self, v: f64) -> Self {
        self.attr(AttrName::AriaValueNow, v)
    }
    fn aria_value_text(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaValueText, v.into())
    }
    fn aria_orientation(self, v: AriaOrientation) -> Self {
        self.attr(
            AttrName::AriaOrientation,
            AttrValue::Str(std::borrow::Cow::Borrowed(v.as_str())),
        )
    }
    fn aria_sort(self, v: AriaSort) -> Self {
        self.attr(
            AttrName::AriaSort,
            AttrValue::Str(std::borrow::Cow::Borrowed(v.as_str())),
        )
    }
    fn aria_level(self, v: u8) -> Self {
        self.attr(AttrName::AriaLevel, v as i64)
    }
    fn aria_set_size(self, v: i32) -> Self {
        self.attr(AttrName::AriaSetSize, v)
    }
    fn aria_pos_in_set(self, v: i32) -> Self {
        self.attr(AttrName::AriaPosInSet, v)
    }
    fn aria_col_count(self, v: i32) -> Self {
        self.attr(AttrName::AriaColCount, v)
    }
    fn aria_col_index(self, v: i32) -> Self {
        self.attr(AttrName::AriaColIndex, v)
    }
    fn aria_col_span(self, v: u32) -> Self {
        self.attr(AttrName::AriaColSpan, v)
    }
    fn aria_row_count(self, v: i32) -> Self {
        self.attr(AttrName::AriaRowCount, v)
    }
    fn aria_row_index(self, v: i32) -> Self {
        self.attr(AttrName::AriaRowIndex, v)
    }
    fn aria_row_span(self, v: u32) -> Self {
        self.attr(AttrName::AriaRowSpan, v)
    }
    fn aria_multiline(self, v: bool) -> Self {
        self.attr(AttrName::AriaMultiline, v)
    }
    fn aria_multi_selectable(self, v: bool) -> Self {
        self.attr(AttrName::AriaMultiSelectable, v)
    }
    fn aria_placeholder(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaPlaceholder, v.into())
    }
    fn aria_autocomplete(self, v: AriaAutocomplete) -> Self {
        self.attr(
            AttrName::AriaAutoComplete,
            AttrValue::Str(std::borrow::Cow::Borrowed(v.as_str())),
        )
    }
    fn aria_key_shortcuts(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaKeyShortcuts, v.into())
    }
    fn aria_role_description(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaRoleDescription, v.into())
    }
    fn aria_error_message(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaErrorMessage, v.into())
    }
    fn aria_details(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaDetails, v.into())
    }
    fn aria_flow_to(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaFlowTo, v.into())
    }
    fn aria_relevant(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaRelevant, v.into())
    }
    fn aria_description(self, v: impl Into<String>) -> Self {
        self.attr(AttrName::AriaDescription, v.into())
    }
}
