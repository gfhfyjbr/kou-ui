# kou-code — план разработки v2.0: полное покрытие DOM-стека

> **Этот документ — расширение `PLAN.md`, а не замена.** Архитектура (Fiber/Reconciler/Renderer/Hooks), workspace-разделение и фазы 0–7 остаются в силе. Здесь добавляется **детальное покрытие DOM-базы**: типизация тегов, атрибутов, стилей, событий, property-vs-attribute, namespace, controlled inputs, ARIA и т.д. — всё, что нужно, чтобы фреймворк реально покрывал HTML5/CSS3/UI Events, а не оставался MVP на 7 тегах и 8 атрибутах.
>
> Источники синтеза: исходники `kou-*`, WHATWG HTML Living Standard, MDN, W3C UI Events / Pointer Events / Input Events L2 / CSS L4, ARIA 1.3 WD, исходники `dioxus-html`, `leptos`/`tachys`, `sycamore`, `yew`, `xilem_web`, `floem`.

## 0. Зачем нужен v2.0 (gap-анализ)

Текущее состояние (`PLAN.md` + код в `crates/`):

| Слой | Что есть | Что отсутствует |
|---|---|---|
| `ElementTag` | `Div, Span, Button, Input, Text, Fragment, Other(&'static str)` — 7 вариантов | Все `h1-h6`, `p`, `a`, `img`, `ul/ol/li`, `form`/`label`/`select`/`option`/`textarea`, `table/tr/td/th`, `nav/header/footer/main`, `pre/code`, `svg`, `canvas`, `video/audio`, `iframe`, `details/summary`, `dialog`, ~80+ тегов |
| `AttrName` | `Id, Class, Title, Value, Placeholder, Disabled, Checked, Other(&'static str)` — 8 вариантов | `href, src, alt, name, type, for, role`, `aria-*`, `data-*`, `tabindex`, `hidden`, `required`, `readonly`, `autofocus`, `multiple`, `selected`, `min/max/step`, `pattern`, `accept`, `target`, `rel`, `lang`, `dir`, `contenteditable`, `draggable` — десятки |
| `AttrValue` | `Str, Bool, Int, Float` | `None` (для удаления атрибута), `Any(Rc<dyn AnyValue>)` (для refs / FileList / web-components), `From<i64>`, `From<f64>` |
| `Mutation` | 12 вариантов, **без `#[non_exhaustive]`**, `HostId` хардкод | `MoveChild` (без Remove+Insert), `SetProperty` (для property vs attribute), `CreateElementNS` (SVG/MathML), `SetInnerHtml`, `BatchSetAttributes`, `Hydrate`/`Claim` (SSR) |
| Property vs Attribute | **Отсутствует как концепция.** Всё через `setAttribute` | `value`/`checked`/`selected`/`indeterminate` сейчас сломаны для controlled inputs на web |
| `DomEvent` | `Pointer, Click, Keyboard, Input, Focus, Scroll` — 6 вариантов | `Wheel` (отдельно от Scroll), `DblClick`, `ContextMenu`, `Submit`, `Reset`, `Change`, `Invalid`, `Composition*` (IME), `Drag*` + DataTransfer, `Copy/Cut/Paste`, `Animation*`, `Transition*`, `Toggle`, медиа-события (21 шт.), `Touch*` (для мобилок), `Resize`, `BeforeUnload`, custom events |
| Event payload | Минимальный (target, pos, key, modifiers) | `pointer_id, pointer_type, pressure, tilt_x/y, is_primary, buttons`, `code, repeat, is_composing`, `client_x/y` vs `page_x/y` vs `screen_x/y` vs `offset_x/y`, `related_target`, `delta_mode`, `current_target`, **`prevent_default()` и `stop_propagation()`** |
| `EventKind::*` | 12 вариантов | DblClick, ContextMenu, Wheel, Submit, Reset, Change, Invalid, Composition*, Drag*, Drop, Cut, Copy, Paste, Toggle, Play, Pause, Ended, TimeUpdate, LoadedMetadata, Touch*, PointerCancel, GotPointerCapture, LostPointerCapture, KeyUp |
| `Style` (CSS) | Box-model, flex (но не grid), `Display/Position/Overflow/FontWeight`, color/background/border_color/border_radius, font_size, font_weight, overflow, scroll | **Нет:** ни одного grid-поля, `text_align`, `line_height`, `letter_spacing`, `word_spacing`, `font_family`, `font_style`, `text_decoration`, `text_transform`, `white_space`, `direction`, `text_shadow`, `box_shadow`, `opacity`, `visibility`, `z_index`, `cursor`, `pointer_events`, `user_select`, `outline*`, `filter`, `backdrop_filter`, `transform*`, `transition*`, `animation*`, `gradient`, `background_image`, `aspect_ratio`, `align_self`, `align_content`, `justify_self`, псевдо-классы (`:hover/:focus/:active/:disabled`) |
| `Dimension` | `Length(f32), Percent(f32), Auto` | `Em, Rem, Vw, Vh, Vmin, Vmax, Ch, Ex, Fr, MinContent, MaxContent, FitContent`, `calc()`, `min()/max()/clamp()`, `var(--name)` |
| `Color` | sRGB 8-bit + `TRANSPARENT/BLACK/WHITE/RED/GREEN/BLUE` (6 констант) | Hex parser, ~147 named CSS colors, HSL, OKLCH, `currentColor`, gradients |
| Builder API | `div(), span(), button(), input(), text()` + `.style/.key/.attr/.child/.children/.on/.on_click/.on_key_down/.on_scroll/.build` | Хелперы для всех остальных тегов, сокращения `.id()/.class()/.disabled()/.role()/.aria_*()`, ВСЕ `.on_*` сокращения для событий, `fragment()` хелпер, controlled-input хелперы, `data-*`/`aria-*` сокращения |
| Element ref (DOM ref) | **Отсутствует.** `Ref<T>` из `kou-hooks` — это `Rc<RefCell<T>>` для пользовательского state, не для DOM | Полноценный `NodeRef` с доступом к `HostId` после mount |
| Namespace | **Отсутствует.** | SVG, MathML, XLink — без них `createElementNS` на web невозможен |
| Controlled inputs | **Отсутствуют как паттерн.** `Value`/`Checked` — атрибуты, что на web ставит только `defaultValue` | `prop:value`/`bind:value`-семантика, `volatile`-флаг для force-override на каждый render, `default_value` отдельно |
| A11y | `Class/Id/Title` через `AttrName`, **роль (`role`) и `aria-*` атрибуты — через `Other("...")` без типизации** | Типизированный `Role` enum (~70 ARIA roles), все ARIA states/properties как методы, focus management API |
| Form validation | **Нет** | `ValidityState`, `setCustomValidity`, `Invalid` event |
| Event delegation | Каждый listener — `AttachListener`/`DetachListener` отдельно | Single root-handler как у Dioxus/Leptos, walk_event по `data-kou-id` |
| `kou-tui` | **Работает** (1300 строк): layout, paint, scroll, events | `attrs` хранятся но **не применяются**; `tag` помечен `dead_code`; нет фокус-менеджмента, нет text wrapping, нет Tab-navigation, нет border/shadow/opacity |
| `kou-web` | **Полностью пуст** (1 строка doc-комментария). Зависимостей `web-sys`/`wasm-bindgen` нет даже в Cargo.toml | Всё |
| `kou-native` | **Полностью пуст**. Зависимостей `winit`/`vello` нет | Всё |
| `kou-signals` | **Заглушка** (4 строки) | Всё |
| `kou-macro` | **Заглушка** (1 строка) | Всё |

**Вывод:** между текущим состоянием и production-ready DOM-фреймворком — пропасть. v2.0 закрывает её спецификацией.

---

## 1. Принципы проектирования v2.0

Эти 12 инвариантов применяются ко всем дальнейшим разделам. Они выведены из gap-анализа и исследования Dioxus/Leptos/Sycamore/Yew/xilem/Floem.

1. **Каждый HTML-элемент — отдельный ZST-тип** (как в Dioxus: `struct div;`). Builder методы и атрибуты живут на самом типе, а не в общем enum. `ElementTag` остаётся как runtime-маркер, но **превращается в полный реестр** (~110 вариантов, не 7).
2. **Глобальные атрибуты — отдельный extension-trait** с blanket-impl на всех элементах. Специфичные — методы на конкретном типе.
3. **Boolean-атрибуты ≠ `="false"`.** В Rust API — `bool`, при сериализации `false ⇒ removeAttribute`. 27 boolean-атрибутов по WHATWG задокументированы явно.
4. **Property ≠ Attribute.** Введена runtime-метка `PropMode` (whitelist + explicit `prop:` / `attr:`) и `Mutation::SetProperty`. Volatile-флаг для force-override каждый render (controlled inputs).
5. **AttributeValue получает `None` и `Any`.** `None` → `RemoveAttribute`. `Any(Rc<dyn ErasedValue>)` — escape hatch для FileList, JsValue, NodeRef.
6. **Namespace-aware DOM-creation.** Каждый тег знает `Namespace: Option<&'static str>`. Рендерер switch'ит между `createElement` и `createElementNS`.
7. **Events — типизированные дескрипторы с метаданными.** `Event<T>` несёт `data: Rc<T>` + `EventMetadata { propagates, prevent_default }`. Делегирование — один root-handler по схеме Dioxus.
8. **Controlled inputs — first-class паттерн.** `value=...` на `<input>/<textarea>/<select>` идёт через property + volatile. `default_value=...` идёт через attribute.
9. **CSS — типизированный builder + escape hatch.** Любое свойство имеет либо типизированный метод (`.text_align(TextAlign::Center)`), либо raw fallback (`.style_raw("text-align", "center")`).
10. **Dimension расширен** до 12+ вариантов (`Px/Em/Rem/Vw/Vh/Vmin/Vmax/Ch/Fr/Percent/Auto/MinContent/MaxContent/FitContent`) + `Calc(Box<CalcExpr>)`.
11. **Color получает HSL, OKLCH, hex-parser, named-colors** через отдельный `Color::from_str` и константы.
12. **ARIA как first-class.** Trait `AriaAttributes` с методами для всех ~50 states/properties + enum `Role` с типизированными вариантами.

---

## 2. Расширение `kou-renderer`

### 2.1. Новый `ElementTag` — полный реестр HTML5

Сейчас 7 вариантов. Расширяется до полного покрытия (по категориям WHATWG):

```rust
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
#[non_exhaustive]
pub enum ElementTag {
    // Document root + metadata
    Html, Head, Title, Base, Link, Meta, Style, Script, NoScript, Template,

    // Sectioning
    Body, Header, Footer, Nav, Main, Section, Article, Aside, Address, Search, HGroup,

    // Headings
    H1, H2, H3, H4, H5, H6,

    // Group / Block text
    P, Div, Span, Blockquote, Pre, Hr, Ol, Ul, Li, Menu, Dl, Dt, Dd, Figure, FigCaption,

    // Inline phrasing
    A, Abbr, B, Bdi, Bdo, Br, Cite, Code, Data, Dfn, Em, I, Kbd, Mark, Q, Ruby, Rt, Rp,
    S, Samp, Small, Strong, Sub, Sup, Time, U, Var, Wbr,

    // Edit semantic
    Ins, Del,

    // Images / embedded / media
    Img, Picture, Source, Audio, Video, Track, Map, Area, Canvas, Iframe, Embed, Object,
    Svg, Math,

    // Tables
    Table, Caption, ColGroup, Col, THead, TBody, TFoot, Tr, Td, Th,

    // Forms
    Form, Label, Input, Button, Select, OptGroup, Option, TextArea, FieldSet, Legend,
    DataList, Output, Progress, Meter,

    // Interactive
    Details, Summary, Dialog,

    // Web components
    Slot,

    // Pseudo-нодные варианты (используются ядром, не сериализуются)
    Text,         // текстовая нода
    Fragment,     // невидимый контейнер
    Comment,      // HTML-комментарий (для SSR/hydration маркеров)
    Placeholder,  // для Suspense/условного рендеринга

    // SVG — отдельная область (см. §2.4)
    SvgG, SvgPath, SvgCircle, SvgRect, SvgLine, SvgPolyline, SvgPolygon, SvgEllipse,
    SvgText, SvgDefs, SvgClipPath, SvgMask, SvgFilter, SvgLinearGradient,
    SvgRadialGradient, SvgStop, SvgUse, SvgImage, SvgSymbol, SvgPattern, SvgMarker,
    SvgForeignObject,
    // Полный SVG-реестр — отдельным enum SvgTag (см. §2.4), здесь — главные.

    // Escape hatch (для custom-elements и web-components с дефисом)
    Custom(&'static str),
}

impl ElementTag {
    pub const fn tag_name(self) -> &'static str { /* match */ }
    pub const fn namespace(self) -> Option<&'static str> { /* HTML/SVG/MathML */ }
    pub const fn is_void(self) -> bool { /* 13 void элементов */ }
    pub const fn is_form_associated(self) -> bool { /* input, button, select... */ }
    pub const fn implicit_aria_role(self) -> Option<Role> { /* для a11y */ }
    pub const fn content_category(self) -> ContentCategory { /* flow/phrasing/etc */ }
}
```

**Дополнения к runtime-данным**:
- `is_void()` — критично для рендерера и сериализатора (не пишут `</br>`).
- `namespace()` — `Some("http://www.w3.org/2000/svg")` для SVG, `Some("http://www.w3.org/1998/Math/MathML")` для MathML, `None` для HTML.
- `implicit_aria_role()` — для accessibility (например, `nav → "navigation"`).

**Obsolete теги не включаются:** `acronym, applet, basefont, big, blink, center, font, frame, frameset, marquee, menuitem, nobr, noembed, noframes, plaintext, rb, rtc, shadow, spacer, strike, tt, xmp` — игнорируются.

### 2.2. Новый `AttrName` — категоризованный реестр

```rust
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
#[non_exhaustive]
pub enum AttrName {
    // === Global core ===
    Id, Class, Title, Lang, Dir, Style, TabIndex, AccessKey, ContentEditable,
    Draggable, Hidden, Inert, InputMode, Is, Nonce, Slot, SpellCheck, Translate,
    AutoCapitalize, AutoCorrect, AutoFocus, EnterKeyHint, Popover,
    VirtualKeyboardPolicy, WritingSuggestions,

    // === Microdata (опционально) ===
    ItemId, ItemProp, ItemRef, ItemScope, ItemType,

    // === ARIA — роль ===
    Role,

    // === Link / Anchor ===
    Href, Target, Rel, Download, HrefLang, Ping, ReferrerPolicy,

    // === Form ===
    Name, Value, DefaultValue, Type, For, Form, Action, Method, EncType, NoValidate,
    AcceptCharset, AutoComplete, Disabled, ReadOnly, Required, Multiple, MinLength,
    MaxLength, Min, Max, Step, Pattern, Placeholder, Accept, Capture, Checked,
    DefaultChecked, Selected, DefaultSelected, Size, Cols, Rows, Wrap, List,
    FormAction, FormEncType, FormMethod, FormNoValidate, FormTarget, DirName,
    PopoverTarget, PopoverTargetAction,

    // === Media / image ===
    Src, SrcSet, Sizes, Alt, Width, Height, Loading, Decoding, CrossOrigin, Integrity,
    FetchPriority, Poster, Controls, ControlsList, AutoPlay, Loop, Muted, Preload,
    PlaysInline, DisablePictureInPicture, DisableRemotePlayback, Kind, SrcLang,
    Label, Default, Coords, Shape, UseMap, IsMap,

    // === Iframe ===
    Sandbox, Allow, AllowFullscreen, SrcDoc,

    // === Table ===
    ColSpan, RowSpan, Headers, Scope, Span, Abbr,

    // === Script ===
    Async, Defer, NoModule, Blocking,

    // === Meta / Link ===
    HttpEquiv, Charset, Media, As, ImageSrcSet, ImageSizes, Disabled_Link, // (для <link>)

    // === Details / Dialog ===
    Open,

    // === Ordered list / list item ===
    Reversed, Start, ReversedType,

    // === Time ===
    DateTime, Cite,

    // === Шорткаты для частых ARIA ===
    AriaLabel, AriaLabelledBy, AriaDescribedBy, AriaHidden, AriaExpanded,
    AriaPressed, AriaChecked, AriaSelected, AriaCurrent, AriaLive, AriaAtomic,
    AriaBusy, AriaDisabled, AriaInvalid, AriaRequired, AriaReadOnly, AriaModal,
    AriaHasPopup, AriaControls, AriaOwns, AriaActiveDescendant,
    AriaRoleDescription, AriaValueMin, AriaValueMax, AriaValueNow, AriaValueText,
    AriaOrientation, AriaSort, AriaMultiline, AriaMultiSelectable, AriaPlaceholder,
    AriaLevel, AriaSetSize, AriaPosInSet, AriaColCount, AriaColIndex, AriaColSpan,
    AriaRowCount, AriaRowIndex, AriaRowSpan, AriaAutoComplete, AriaKeyShortcuts,
    AriaErrorMessage, AriaDetails, AriaFlowTo, AriaRelevant, AriaDescription,

    // === Data attribute с runtime-именем ===
    Data(&'static str),      // "data-foo" → AttrName::Data("foo")
    Aria(&'static str),      // редкие "aria-*" не вошедшие в шорткаты
    Custom(&'static str),    // полностью произвольное имя
}

impl AttrName {
    pub const fn name(self) -> &'static str { /* match */ }
    pub const fn is_boolean(self) -> bool { /* 27 boolean attrs */ }
    pub const fn prop_mode(self) -> PropMode { /* см. §2.6 */ }
    pub const fn is_volatile(self) -> bool { /* value, checked, selected, indeterminate */ }
}
```

### 2.3. Новый `AttrValue` — с `None` и `Any`

```rust
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum AttrValue {
    Str(Cow<'static, str>),    // &'static str + String через Cow
    Bool(bool),
    Int(i64),
    Float(f64),
    None,                       // ⇒ Mutation::RemoveAttribute
    Any(Rc<dyn ErasedValue>),  // FileList, JsValue, NodeRef, etc.
}

pub trait ErasedValue: Any + Debug { /* ... */ }

impl<T: Any + Debug + 'static> ErasedValue for T { /* ... */ }

// Конвертеры
impl From<&'static str> for AttrValue { ... }
impl From<String> for AttrValue { ... }
impl From<bool> for AttrValue { ... }
impl From<i32> for AttrValue { ... }       // ← было пропущено
impl From<i64> for AttrValue { ... }       // ← было пропущено
impl From<f32> for AttrValue { ... }       // ← было пропущено
impl From<f64> for AttrValue { ... }       // ← было пропущено
impl From<u32> for AttrValue { ... }       // ← было пропущено
impl From<usize> for AttrValue { ... }     // ← было пропущено
impl<T: Into<AttrValue>> From<Option<T>> for AttrValue { ... }  // None ⇒ AttrValue::None
impl From<Color> for AttrValue { ... }     // для всех CSS-цветов в style
```

### 2.4. SVG namespace — отдельный реестр

```rust
// crates/kou-renderer/src/svg.rs

pub const SVG_NS:   &str = "http://www.w3.org/2000/svg";
pub const MATHML_NS: &str = "http://www.w3.org/1998/Math/MathML";
pub const XLINK_NS:  &str = "http://www.w3.org/1999/xlink";

#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
#[non_exhaustive]
pub enum SvgTag {
    Svg, G, Path, Circle, Rect, Line, Polyline, Polygon, Ellipse, Text, TSpan,
    Defs, Symbol, Use, Image, ClipPath, Mask, Filter, Pattern, Marker,
    LinearGradient, RadialGradient, Stop, ForeignObject,
    // + filter primitives: FeBlend, FeColorMatrix, FeGaussianBlur, FeOffset, ...
}

// SVG атрибуты (camelCase-чувствительные!)
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
#[non_exhaustive]
pub enum SvgAttr {
    ViewBox, PreserveAspectRatio, Cx, Cy, R, Rx, Ry, X, Y, X1, Y1, X2, Y2,
    D, Points, Fill, FillOpacity, FillRule, Stroke, StrokeWidth, StrokeOpacity,
    StrokeLineCap, StrokeLineJoin, StrokeDashArray, StrokeDashOffset, StrokeMiterLimit,
    Transform, Opacity, Visibility, Display, FontSize, FontFamily, FontWeight,
    TextAnchor, AlignmentBaseline, DominantBaseline, // etc.
    Href, /* SVG 2 */
    XLinkHref, /* legacy с XLINK_NS */
}
```

**Принципиальное решение:** SVG в `ElementTag::Svg*` живут как маркеры для рендерера (чтобы понять «это SVG»), но детальная типизация — в отдельных модулях.

### 2.5. Расширенный `Mutation<Id>`

```rust
#[derive(Clone, Debug)]
#[non_exhaustive]   // ← добавляется
pub enum Mutation<Id: HostNodeId> {
    // === Создание узлов ===
    CreateElement   { id: Id, tag: ElementTag, namespace: Option<&'static str> },
    CreateText      { id: Id, text: String },
    CreateComment   { id: Id, text: String },      // для SSR/hydration маркеров
    CreatePlaceholder { id: Id },                  // для Suspense

    // === Удаление ===
    RemoveNode      { id: Id },

    // === Атрибуты ===
    SetAttribute    { id: Id, name: AttrName, value: AttrValue },
    RemoveAttribute { id: Id, name: AttrName },
    BatchSetAttributes { id: Id, pairs: Vec<(AttrName, AttrValue)> },

    // === Properties (для controlled inputs и web-components) ===
    SetProperty     { id: Id, name: AttrName, value: AttrValue },
    RemoveProperty  { id: Id, name: AttrName },

    // === Текст / контент ===
    SetText         { id: Id, text: String },
    SetInnerHtml    { id: Id, html: String },       // dangerously_set_inner_html

    // === Стиль ===
    SetStyle        { id: Id, style: kou_style::Style },
    SetStyleProperty { id: Id, name: &'static str, value: String },  // style:foo
    RemoveStyleProperty { id: Id, name: &'static str },

    // === Класс (быстрый путь без полного style) ===
    AddClass        { id: Id, name: Cow<'static, str> },
    RemoveClass     { id: Id, name: Cow<'static, str> },
    ToggleClass     { id: Id, name: Cow<'static, str> },
    SetClassList    { id: Id, classes: Vec<Cow<'static, str>> },

    // === Дети ===
    AppendChild     { parent: Id, child: Id },
    InsertBefore    { parent: Id, new_child: Id, anchor: Id },
    InsertAfter     { parent: Id, new_child: Id, anchor: Id },
    RemoveChild     { parent: Id, child: Id },
    MoveChild       { parent: Id, child: Id, to_index: u32 },   // ← без Remove+Insert
    ReplaceWith     { id: Id, replacement: Id },

    // === События ===
    AttachListener  { id: Id, kind: EventKind, options: ListenerOptions },
    DetachListener  { id: Id, kind: EventKind },

    // === Refs ===
    PublishRef      { id: Id, ref_id: RefId },

    // === SSR / hydration ===
    Hydrate         { id: Id, expected_tag: ElementTag },
    Claim           { id: Id },
}

#[derive(Copy, Clone, Debug, Default)]
pub struct ListenerOptions {
    pub passive: bool,
    pub once: bool,
    pub capture: bool,
}
```

**Ключевые добавления:**
- `MoveChild` — diff_keyed не должен генерировать Remove+Insert для переноса.
- `SetProperty` / `RemoveProperty` — для `input.value`, `input.checked` и web-components.
- `CreateElement` получает `namespace: Option<&'static str>`.
- `CreateComment` / `CreatePlaceholder` — для SSR-маркеров и Suspense.
- `SetInnerHtml` — `dangerously_set_inner_html`.
- `AddClass`/`RemoveClass`/`ToggleClass` — быстрый путь без полного style-update (Leptos-style).
- `SetStyleProperty` / `RemoveStyleProperty` — для `style:foo` синтаксиса.
- `ListenerOptions` — `passive`/`once`/`capture` для `addEventListener`.
- `BatchSetAttributes` — батч-операция (актуально, когда меняется много атрибутов сразу).
- `#[non_exhaustive]` — наконец-то.

### 2.6. Property vs Attribute — `PropMode`

```rust
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum PropMode {
    /// setAttribute("name", value)
    Attribute,
    /// element.name = value
    Property,
    /// Обычно атрибут, но volatile (force-override каждый render)
    AttributeVolatile,
    /// Обычно property, но volatile
    PropertyVolatile,
    /// Авто-выбор по whitelist (рендерер решает)
    Auto,
}
```

Whitelist волатильных property-атрибутов (по аналогии с Dioxus и React):

| Element | Attribute | PropMode |
|---|---|---|
| `<input>` | `value` | `PropertyVolatile` |
| `<input>` | `checked` | `PropertyVolatile` |
| `<input>` | `indeterminate` | `Property` (атрибута не существует) |
| `<input>` | `default_value` → `value` attr | `Attribute` (init only) |
| `<input>` | `default_checked` → `checked` attr | `Attribute` (init only) |
| `<textarea>` | `value` | `PropertyVolatile` |
| `<select>` | `value` | `PropertyVolatile` (с queueMicrotask, см. PR #4235 Leptos) |
| `<option>` | `selected` | `PropertyVolatile` |
| `<audio>/<video>` | `current_time`, `volume`, `muted`, `playback_rate` | `Property` |
| `<img>` | `src` (для idempotent reload контроля) | `Property` |
| Все элементы | `innerHTML` | `Property` |

Builder-API:
```rust
input().value(state)              // → PropertyVolatile (auto)
input().default_value("initial")  // → Attribute (init only)
input().attr_raw("value", "x")    // → Attribute (explicit override)
input().prop_raw("value", "y")    // → Property (explicit override)
```

### 2.7. Расширенный `EventKind`

```rust
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
#[non_exhaustive]
pub enum EventKind {
    // === Pointer ===
    PointerDown, PointerUp, PointerMove, PointerEnter, PointerLeave,
    PointerOver, PointerOut, PointerCancel,
    GotPointerCapture, LostPointerCapture, PointerRawUpdate,

    // === Mouse (легаси-совместимость + auxclick) ===
    Click, DblClick, AuxClick, ContextMenu,
    MouseDown, MouseUp, MouseMove, MouseEnter, MouseLeave, MouseOver, MouseOut,

    // === Wheel ===
    Wheel,

    // === Touch ===
    TouchStart, TouchMove, TouchEnd, TouchCancel,

    // === Keyboard ===
    KeyDown, KeyUp,
    // (keypress deprecated, не включаем)

    // === Input / Composition ===
    BeforeInput, Input, Change,
    CompositionStart, CompositionUpdate, CompositionEnd,

    // === Form ===
    Submit, Reset, Invalid, FormData,

    // === Focus ===
    Focus, Blur, FocusIn, FocusOut,

    // === Selection ===
    Select, SelectionChange,

    // === Clipboard ===
    Copy, Cut, Paste,

    // === Drag & Drop ===
    DragStart, Drag, DragEnd, DragEnter, DragOver, DragLeave, Drop,

    // === Scroll ===
    Scroll, ScrollEnd,

    // === Animation ===
    AnimationStart, AnimationIteration, AnimationEnd, AnimationCancel,

    // === Transition ===
    TransitionRun, TransitionStart, TransitionEnd, TransitionCancel,

    // === Toggle (details / dialog / popover) ===
    Toggle, BeforeToggle, Close, Cancel,

    // === Media (для <audio>/<video>) ===
    Play, Pause, Playing, Ended, TimeUpdate, VolumeChange, RateChange,
    LoadStart, LoadedData, LoadedMetadata, Progress, Suspend, Stalled, Waiting,
    CanPlay, CanPlayThrough, DurationChange, Emptied, Seeking, Seeked,

    // === Resource ===
    Load, LoadEnd, Error, Abort,

    // === Window-level (для root) ===
    Resize, BeforeUnload, PopState, HashChange, OnLine, OffLine, Message,
    StorageEvent, OrientationChange, LanguageChange,

    // === Slot / shadow ===
    SlotChange,

    // === Lifecycle (kou-специфичные) ===
    Mounted, Unmounted,

    // === Custom ===
    Custom(&'static str),
}
```

### 2.8. Расширенный `DomEvent<Id>`

```rust
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum DomEvent<Id: HostNodeId> {
    Pointer(PointerEvent<Id>),
    Mouse(MouseEvent<Id>),             // ← добавлено отдельно от Pointer
    Click(ClickEvent<Id>),
    Wheel(WheelEvent<Id>),             // ← новое
    Touch(TouchEvent<Id>),             // ← новое
    Keyboard(KeyboardEvent<Id>),
    Input(InputEvent<Id>),
    Change(ChangeEvent<Id>),           // ← новое (≠ Input)
    BeforeInput(BeforeInputEvent<Id>), // ← новое (для richtext)
    Composition(CompositionEvent<Id>), // ← новое (IME)
    Form(FormEvent<Id>),               // ← Submit, Reset, Invalid, FormData
    Focus(FocusEvent<Id>),
    Selection(SelectionEvent<Id>),     // ← новое
    Clipboard(ClipboardEvent<Id>),     // ← новое
    Drag(DragEvent<Id>),               // ← новое
    Scroll(ScrollEvent<Id>),
    Animation(AnimationEvent<Id>),     // ← новое
    Transition(TransitionEvent<Id>),   // ← новое
    Toggle(ToggleEvent<Id>),           // ← новое
    Media(MediaEvent<Id>),             // ← новое
    Resource(ResourceEvent<Id>),       // ← новое (load/error/abort)
    Window(WindowEvent),               // ← новое (resize/beforeunload/popstate)
    Mounted(MountedEvent<Id>),         // ← новое (kou-специфичное)
    Custom(CustomEvent<Id>),           // ← новое
}

/// Метаданные общие для всех событий
#[derive(Clone, Debug, Default)]
pub struct EventMeta {
    pub bubbles: bool,
    pub cancelable: bool,
    pub propagation_stopped: Cell<bool>,
    pub default_prevented: Cell<bool>,
    pub timestamp: f64,    // performance.now() / Instant
}

impl<Id> DomEvent<Id> {
    pub fn target(&self) -> Id;
    pub fn current_target(&self) -> Id;   // ← новое
    pub fn meta(&self) -> &EventMeta;
    pub fn prevent_default(&self);
    pub fn stop_propagation(&self);
    pub fn stop_immediate_propagation(&self);
}
```

### 2.9. Детализация event-структур (примеры расширенных payload-ов)

```rust
#[derive(Clone, Debug)]
pub struct PointerEvent<Id> {
    pub kind: PointerKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,

    // Координаты — все четыре системы
    pub client_x: f32, pub client_y: f32,
    pub page_x:   f32, pub page_y:   f32,
    pub screen_x: f32, pub screen_y: f32,
    pub offset_x: f32, pub offset_y: f32,
    pub movement_x: f32, pub movement_y: f32,

    // Pointer-специфика
    pub pointer_id: i32,
    pub pointer_type: PointerType,    // Mouse / Pen / Touch
    pub is_primary: bool,
    pub width: f32, pub height: f32,
    pub pressure: f32,
    pub tangential_pressure: f32,
    pub tilt_x: f32, pub tilt_y: f32,
    pub twist: f32,
    pub altitude_angle: f32, pub azimuth_angle: f32,

    pub button: MouseButton,
    pub buttons: ButtonsBitmap,        // битовая маска текущих нажатых
    pub modifiers: Modifiers,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum PointerKind {
    Down, Up, Move, Enter, Leave, Over, Out, Cancel,
    GotCapture, LostCapture, RawUpdate,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum PointerType { Mouse, Pen, Touch }

#[derive(Clone, Debug)]
pub struct KeyboardEvent<Id> {
    pub kind: KeyKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub key: Key,
    pub code: KeyCode,         // ← новое (физическая клавиша)
    pub location: KeyLocation, // ← новое (0=standard, 1=left, 2=right, 3=numpad)
    pub repeat: bool,          // ← новое
    pub is_composing: bool,    // ← новое
    pub modifiers: Modifiers,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum KeyLocation { Standard, Left, Right, Numpad }

#[derive(Clone, Debug)]
pub struct InputEvent<Id> {
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub value: String,
    pub data: Option<String>,
    pub input_type: InputType,     // ← новое (insertText, deleteContentBackward...)
    pub is_composing: bool,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum InputType {
    InsertText, InsertReplacementText, InsertLineBreak, InsertParagraph,
    InsertFromPaste, InsertFromDrop, InsertCompositionText,
    DeleteContentBackward, DeleteContentForward,
    DeleteByCut, DeleteByDrag,
    DeleteWordBackward, DeleteWordForward,
    DeleteSoftLineBackward, DeleteHardLineBackward,
    DeleteEntireSoftLine,
    FormatBold, FormatItalic, FormatUnderline, FormatStrikeThrough,
    FormatSuperscript, FormatSubscript,
    FormatJustifyFull, FormatJustifyCenter, FormatJustifyRight, FormatJustifyLeft,
    FormatIndent, FormatOutdent, FormatRemove,
    HistoryUndo, HistoryRedo,
    Unknown(&'static str),
}

#[derive(Clone, Debug)]
pub struct WheelEvent<Id> {
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub delta_x: f64,
    pub delta_y: f64,
    pub delta_z: f64,
    pub delta_mode: DeltaMode,    // Pixel/Line/Page
    pub client_x: f32, pub client_y: f32,
    pub modifiers: Modifiers,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum DeltaMode { Pixel, Line, Page }

#[derive(Clone, Debug)]
pub struct DragEvent<Id> {
    pub kind: DragKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub client_x: f32, pub client_y: f32,
    pub data_transfer: DataTransfer,    // см. ниже
    pub button: MouseButton,
    pub modifiers: Modifiers,
}

#[derive(Clone, Debug)]
pub struct DataTransfer {
    pub drop_effect: DropEffect,        // None/Copy/Link/Move
    pub effect_allowed: EffectAllowed,
    pub types: Vec<String>,
    pub files: Vec<FileHandle>,         // абстракция над File API
    // get_data/set_data — методы (требуют &mut self или RefCell)
}

#[derive(Clone, Debug)]
pub struct TouchEvent<Id> {
    pub kind: TouchKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub touches: Vec<Touch>,
    pub target_touches: Vec<Touch>,
    pub changed_touches: Vec<Touch>,
    pub modifiers: Modifiers,
}

#[derive(Clone, Debug)]
pub struct Touch {
    pub identifier: i64,
    pub client_x: f32, pub client_y: f32,
    pub page_x: f32,   pub page_y: f32,
    pub screen_x: f32, pub screen_y: f32,
    pub radius_x: f32, pub radius_y: f32,
    pub rotation_angle: f32,
    pub force: f32,
}

#[derive(Clone, Debug)]
pub struct ClipboardEvent<Id> {
    pub kind: ClipboardKind,    // Copy/Cut/Paste
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub data_transfer: Option<DataTransfer>,
}

#[derive(Clone, Debug)]
pub struct CompositionEvent<Id> {
    pub kind: CompositionKind,  // Start/Update/End
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub data: String,
}

#[derive(Clone, Debug)]
pub struct FormEvent<Id> {
    pub kind: FormKind,         // Submit/Reset/Invalid/FormData
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub form_data: Option<FormDataMap>,   // для FormData события
    pub submitter: Option<Id>,            // для SubmitEvent
}

#[derive(Clone, Debug)]
pub struct AnimationEvent<Id> {
    pub kind: AnimationKind,    // Start/Iteration/End/Cancel
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub animation_name: String,
    pub elapsed_time: f64,
    pub pseudo_element: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TransitionEvent<Id> { /* property_name, elapsed_time, pseudo_element */ }

#[derive(Clone, Debug)]
pub struct ToggleEvent<Id> {
    pub kind: ToggleKind,      // Toggle/BeforeToggle/Close/Cancel
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub old_state: Option<String>,    // "open"/"closed" для popover
    pub new_state: Option<String>,
}

#[derive(Clone, Debug)]
pub struct MediaEvent<Id> {
    pub kind: MediaKind,       // Play/Pause/TimeUpdate/Ended/...
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub current_time: f64,     // только для timeupdate/seeked/seeking
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub paused: bool,
    pub playback_rate: f64,
}

#[derive(Clone, Debug)]
pub struct FocusEvent<Id> {
    pub kind: FocusKind,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub related_target: Option<Id>,    // ← новое
}

#[derive(Clone, Debug)]
pub struct CustomEvent<Id> {
    pub name: String,
    pub target: Id,
    pub current_target: Id,
    pub meta: EventMeta,
    pub detail: Rc<dyn ErasedValue>,
}
```

### 2.10. Расширенный `Key` и новый `KeyCode`

```rust
#[derive(Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum Key {
    // Whitespace
    Enter, Tab, Space, Backspace, Delete,

    // Modifier (как самостоятельные клавиши)
    Shift, Control, Alt, Meta, AltGraph, Super, Hyper, CapsLock, NumLock, ScrollLock,
    Fn, FnLock,

    // Navigation
    ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
    Home, End, PageUp, PageDown, Insert,

    // Editing
    Escape, ContextMenu, Pause, PrintScreen, Clear, Cancel, Copy, Cut, Paste, Undo, Redo,

    // Function
    Function(u8),    // F1..F35

    // Numpad
    Numpad(u8),                 // Numpad0..Numpad9
    NumpadAdd, NumpadSubtract, NumpadMultiply, NumpadDivide, NumpadDecimal,
    NumpadEnter, NumpadEqual, NumpadComma,

    // Media
    MediaPlayPause, MediaStop, MediaTrackNext, MediaTrackPrevious,
    AudioVolumeUp, AudioVolumeDown, AudioVolumeMute,

    // Browser
    BrowserBack, BrowserForward, BrowserRefresh, BrowserHome, BrowserSearch, BrowserFavorites,

    // IME (для completeness)
    DeadKey(char),

    // Печатные
    Char(char),

    // Fallback
    Unidentified,
    Unknown(String),
}

/// Физическая клавиша (W3C UI Events `KeyboardEvent.code`)
#[derive(Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum KeyCode {
    KeyA, KeyB, /* ... */ KeyZ,
    Digit0, /* ... */ Digit9,
    F1, /* ... */ F24,
    Numpad0, /* ... */ Numpad9,
    ShiftLeft, ShiftRight, ControlLeft, ControlRight, AltLeft, AltRight, MetaLeft, MetaRight,
    ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
    Backquote, Backslash, BracketLeft, BracketRight, Comma, Equal, Minus, Period, Quote,
    Semicolon, Slash,
    Space, Tab, Enter, Escape, Backspace, Delete, Insert, Home, End, PageUp, PageDown,
    CapsLock, NumLock, ScrollLock,
    AudioVolumeUp, AudioVolumeDown, AudioVolumeMute, MediaPlayPause, /* ... */
    Unidentified(String),
}
```

### 2.11. Модификаторы — расширение

```rust
bitflags! {
    pub struct Modifiers: u16 {
        const SHIFT      = 1 << 0;
        const CTRL       = 1 << 1;
        const ALT        = 1 << 2;
        const META       = 1 << 3;
        const ALT_GRAPH  = 1 << 4;
        const CAPS_LOCK  = 1 << 5;
        const NUM_LOCK   = 1 << 6;
        const SCROLL_LOCK = 1 << 7;
        const FN         = 1 << 8;
        const SYMBOL     = 1 << 9;
        const HYPER      = 1 << 10;
        const SUPER      = 1 << 11;
    }
}

bitflags! {
    pub struct ButtonsBitmap: u8 {
        const LEFT    = 1 << 0;
        const RIGHT   = 1 << 1;
        const MIDDLE  = 1 << 2;
        const BACK    = 1 << 3;
        const FORWARD = 1 << 4;
        const ERASER  = 1 << 5;
    }
}
```

### 2.12. `MouseButton` — расширение

```rust
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum MouseButton {
    Left, Right, Middle, Back, Forward, Eraser, Other(u8),
}
```

---

## 3. Расширение `kou-style`

### 3.1. `Dimension` — до 12+ вариантов

```rust
#[derive(Copy, Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Dimension {
    // Absolute
    Px(f32),
    Pt(f32),
    Cm(f32),
    Mm(f32),
    In(f32),

    // Font-relative
    Em(f32),
    Rem(f32),
    Ex(f32),
    Ch(f32),
    Lh(f32),
    Rlh(f32),

    // Viewport-relative (4 вариации на ось по spec L4 — но для MVP — только дефолт)
    Vw(f32), Vh(f32), Vmin(f32), Vmax(f32),
    // Опционально: Svw, Lvw, Dvw — добавить в Фазе 3+

    // Container query
    Cqw(f32), Cqh(f32), Cqi(f32), Cqb(f32), Cqmin(f32), Cqmax(f32),

    // Grid
    Fr(f32),

    // Logical
    Percent(f32),
    Auto,

    // Special CSS keywords
    MinContent,
    MaxContent,
    FitContent,
    FitContentLimit(Box<Dimension>),    // fit-content(20em)
    Stretch,

    // Computed
    Calc(Box<CalcExpr>),
    Var(&'static str, Option<Box<Dimension>>),  // var(--name, fallback)
}

#[derive(Clone, Debug, PartialEq)]
pub enum CalcExpr {
    Value(Dimension),
    Add(Box<CalcExpr>, Box<CalcExpr>),
    Sub(Box<CalcExpr>, Box<CalcExpr>),
    Mul(Box<CalcExpr>, f32),
    Div(Box<CalcExpr>, f32),
    Min(Vec<CalcExpr>),
    Max(Vec<CalcExpr>),
    Clamp(Box<CalcExpr>, Box<CalcExpr>, Box<CalcExpr>),
}

impl Dimension {
    pub fn calc(expr: CalcExpr) -> Self { Self::Calc(Box::new(expr)) }
    pub fn min(a: Dimension, b: Dimension) -> Self { /* ... */ }
    pub fn max(a: Dimension, b: Dimension) -> Self { /* ... */ }
    pub fn clamp(min: Dimension, val: Dimension, max: Dimension) -> Self { /* ... */ }
}
```

### 3.2. `Color` — расширение

```rust
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Color {
    Srgb { r: u8, g: u8, b: u8, a: u8 },
    Hsl { h: f32, s: f32, l: f32, a: f32 },
    Hwb { h: f32, w: f32, b: f32, a: f32 },
    Oklch { l: f32, c: f32, h: f32, a: f32 },
    Oklab { l: f32, a_axis: f32, b_axis: f32, alpha: f32 },
    CurrentColor,
    Transparent,
    // System
    Canvas, CanvasText, LinkText, VisitedText, ActiveText,
    ButtonFace, ButtonText, Field, FieldText, Highlight, HighlightText,
}

impl Color {
    pub const TRANSPARENT: Self = Self::Transparent;
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    // ...147 named CSS colors как const

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self { Self::Srgb { r, g, b, a: 255 } }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self { Self::Srgb { r, g, b, a } }
    pub fn hsl(h: f32, s: f32, l: f32) -> Self { Self::Hsl { h, s, l, a: 1.0 } }
    pub fn oklch(l: f32, c: f32, h: f32) -> Self { Self::Oklch { l, c, h, a: 1.0 } }

    /// Парсер: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`, `hsl(...)`,
    /// `oklch(...)`, named (`red`, `tomato`, `rebeccapurple`).
    pub fn from_str(s: &str) -> Result<Self, ParseColorError>;

    pub fn with_alpha(self, a: f32) -> Self;
    pub fn lighten(self, amount: f32) -> Self;
    pub fn darken(self, amount: f32) -> Self;
    pub fn to_srgb_u8(self) -> [u8; 4];     // для TUI/native конвертация
    pub fn to_oklch(self) -> Self;
}

/// Background — может быть цвет, градиент или изображение
#[derive(Clone, Debug, PartialEq)]
pub enum Background {
    Color(Color),
    LinearGradient(LinearGradient),
    RadialGradient(RadialGradient),
    ConicGradient(ConicGradient),
    Image { url: String, repeat: BackgroundRepeat,
            size: BackgroundSize, position: BackgroundPosition },
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    pub angle: f32,
    pub stops: Vec<ColorStop>,
    pub repeating: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorStop {
    pub color: Color,
    pub position: Option<Dimension>,
}
```

### 3.3. `Style` — полная типизированная структура

Текущие 14 полей расширяются до ~80+. Группирую по разделам.

```rust
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Style {
    // === Box model ===
    pub width: Option<Dimension>,
    pub height: Option<Dimension>,
    pub min_width: Option<Dimension>,
    pub min_height: Option<Dimension>,
    pub max_width: Option<Dimension>,
    pub max_height: Option<Dimension>,
    pub aspect_ratio: Option<AspectRatio>,
    pub box_sizing: BoxSizing,    // ContentBox / BorderBox
    pub padding: Edges,
    pub margin: EdgesAuto,         // ← каждое поле может быть Auto
    pub border: BorderEdges,       // ← с цветом и стилем линии
    pub border_radius: BorderRadius,  // ← с раздельными углами

    // === Position ===
    pub position: Position,        // Static/Relative/Absolute/Fixed/Sticky
    pub inset: EdgesAuto,
    pub z_index: Option<i32>,      // ← было пропущено
    pub float: Float,
    pub clear: Clear,

    // === Display / Visibility ===
    pub display: Display,
    pub visibility: Visibility,    // ← новое
    pub opacity: Option<f32>,      // ← новое
    pub overflow_x: OverflowAxis,  // ← разделено по осям
    pub overflow_y: OverflowAxis,
    pub overflow_clip_margin: Option<Dimension>,
    pub overflow_anchor: OverflowAnchor,

    // === Flexbox ===
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub align_content: AlignContent,    // ← новое
    pub align_self: Option<AlignSelf>,  // ← новое
    pub justify_self: Option<JustifySelf>, // ← новое
    pub gap: GapSize,
    pub flex_grow: Option<f32>,
    pub flex_shrink: Option<f32>,
    pub flex_basis: Option<Dimension>,
    pub order: i32,

    // === Grid ===                  ← всё новое
    pub grid_template_rows: TrackList,
    pub grid_template_columns: TrackList,
    pub grid_template_areas: Option<Vec<Vec<String>>>,
    pub grid_auto_rows: TrackList,
    pub grid_auto_columns: TrackList,
    pub grid_auto_flow: GridAutoFlow,
    pub grid_row: GridLine,
    pub grid_column: GridLine,
    pub grid_area: Option<String>,
    pub row_gap: Option<Dimension>,
    pub column_gap: Option<Dimension>,
    pub justify_items: JustifyItems,
    pub align_items_grid: AlignItems,

    // === Typography / Text ===
    pub color: Option<Color>,
    pub font_family: Option<FontFamilyList>,   // ← новое
    pub font_size: Option<Dimension>,
    pub font_weight: FontWeight,                // расширено до полного 100..900
    pub font_style: FontStyle,                  // ← новое (Normal/Italic/Oblique)
    pub font_stretch: FontStretch,              // ← новое
    pub font_variant: FontVariant,              // ← новое
    pub font_feature_settings: Vec<FontFeature>,
    pub font_variation_settings: Vec<FontVariation>,
    pub line_height: LineHeight,                // ← новое
    pub letter_spacing: Option<Dimension>,      // ← новое
    pub word_spacing: Option<Dimension>,        // ← новое
    pub tab_size: Option<Dimension>,            // ← новое
    pub text_align: TextAlign,                  // ← новое (КРИТИЧНО)
    pub text_align_last: TextAlign,
    pub text_decoration: TextDecoration,        // ← новое
    pub text_transform: TextTransform,          // ← новое
    pub text_indent: Option<Dimension>,
    pub text_shadow: Vec<TextShadow>,           // ← новое
    pub text_overflow: TextOverflow,            // Clip/Ellipsis/String
    pub text_wrap: TextWrap,                    // Wrap/NoWrap/Balance/Pretty
    pub white_space: WhiteSpace,                // ← новое
    pub word_break: WordBreak,                  // ← новое
    pub overflow_wrap: OverflowWrap,            // ← новое (alias word-wrap)
    pub hyphens: Hyphens,
    pub direction: Direction,                   // Ltr / Rtl
    pub writing_mode: WritingMode,
    pub unicode_bidi: UnicodeBidi,

    // === Background ===
    pub background: Background,                 // ← было Option<Color>, теперь enum
    pub background_color: Option<Color>,
    pub background_image: Vec<BackgroundLayer>,
    pub background_repeat: BackgroundRepeat,
    pub background_position: BackgroundPosition,
    pub background_size: BackgroundSize,
    pub background_attachment: BackgroundAttachment,
    pub background_origin: BackgroundClip,
    pub background_clip: BackgroundClip,
    pub background_blend_mode: BlendMode,

    // === Border ===
    pub border_color: Option<Color>,             // shorthand: устаревшее
    pub outline: Option<Outline>,                // ← новое
    pub outline_offset: Option<Dimension>,

    // === Effects ===
    pub box_shadow: Vec<BoxShadow>,             // ← новое
    pub filter: Vec<FilterFunction>,             // ← новое
    pub backdrop_filter: Vec<FilterFunction>,    // ← новое
    pub mix_blend_mode: BlendMode,               // ← новое
    pub isolation: Isolation,
    pub mask: Option<Mask>,
    pub clip_path: Option<ClipPath>,

    // === Transforms ===
    pub transform: Vec<TransformFunction>,       // ← новое
    pub transform_origin: TransformOrigin,
    pub transform_style: TransformStyle,
    pub perspective: Option<Dimension>,
    pub perspective_origin: PerspectiveOrigin,
    pub backface_visibility: BackfaceVisibility,
    pub translate: Option<Translate>,            // отдельно от transform
    pub rotate: Option<Rotate>,
    pub scale: Option<Scale>,

    // === Transitions / Animations ===
    pub transition: Vec<Transition>,             // ← новое
    pub animation: Vec<Animation>,               // ← новое
    pub will_change: WillChange,

    // === Scrolling ===
    pub scroll_x: f32,        // kou-runtime offset (kou-specific)
    pub scroll_y: f32,
    pub scroll_behavior: ScrollBehavior,         // Auto / Smooth
    pub scroll_snap_type: ScrollSnapType,
    pub scroll_snap_align: ScrollSnapAlign,
    pub scroll_snap_stop: ScrollSnapStop,
    pub scroll_padding: Edges,
    pub scroll_margin: Edges,
    pub scrollbar_color: ScrollbarColor,
    pub scrollbar_width: ScrollbarWidth,         // Auto / Thin / None
    pub scrollbar_gutter: ScrollbarGutter,
    pub overscroll_behavior_x: OverscrollBehavior,
    pub overscroll_behavior_y: OverscrollBehavior,

    // === Interaction ===
    pub cursor: Option<Cursor>,                  // ← новое (с полным enum)
    pub pointer_events: PointerEventsMode,       // ← новое (Auto/None/...)
    pub user_select: UserSelect,                 // ← новое
    pub touch_action: TouchAction,               // ← новое
    pub caret_color: Option<Color>,
    pub accent_color: Option<Color>,
    pub appearance: Appearance,
    pub field_sizing: FieldSizing,               // Fixed / Content (новое в 2024)

    // === Lists ===
    pub list_style_type: ListStyleType,
    pub list_style_position: ListStylePosition,
    pub list_style_image: Option<String>,

    // === Tables ===
    pub border_collapse: BorderCollapse,
    pub border_spacing: (Dimension, Dimension),
    pub caption_side: CaptionSide,
    pub empty_cells: EmptyCells,
    pub table_layout: TableLayout,

    // === Multi-column ===
    pub column_count: Option<u32>,
    pub column_width: Option<Dimension>,
    pub column_gap: Option<Dimension>,
    pub column_rule: Option<Outline>,
    pub column_span: ColumnSpan,
    pub column_fill: ColumnFill,
    pub break_before: BreakBetween,
    pub break_after: BreakBetween,
    pub break_inside: BreakInside,

    // === Custom properties (CSS variables) ===
    pub custom_properties: FxHashMap<&'static str, String>,  // --name: value

    // === Object (для img/video) ===
    pub object_fit: ObjectFit,
    pub object_position: ObjectPosition,

    // === Container queries ===
    pub container_name: Option<String>,
    pub container_type: ContainerType,           // Normal / Size / InlineSize

    // === Misc ===
    pub content: Option<String>,                  // для ::before/::after
    pub resize: Resize,
    pub image_rendering: ImageRendering,
    pub forced_color_adjust: ForcedColorAdjust,
    pub print_color_adjust: PrintColorAdjust,
    pub content_visibility: ContentVisibility,
    pub contain: Contain,
    pub view_transition_name: Option<String>,
}
```

### 3.4. Список новых enum-ов в `kou-style`

Все они с `#[non_exhaustive]`:

```rust
// Display — расширение
pub enum Display {
    Block, Inline, InlineBlock,
    Flex, InlineFlex,
    Grid, InlineGrid,
    FlowRoot,
    Contents,
    None,
    Table, TableRow, TableCell, TableRowGroup, TableHeaderGroup, TableFooterGroup,
    TableColumn, TableColumnGroup, TableCaption,
    ListItem,
    // Two-value: Outside + Inside
    TwoValue(DisplayOutside, DisplayInside),
}

pub enum Position { Static, Relative, Absolute, Fixed, Sticky }
pub enum Float { None, Left, Right, InlineStart, InlineEnd }
pub enum Clear { None, Left, Right, Both, InlineStart, InlineEnd }
pub enum Visibility { Visible, Hidden, Collapse }

pub enum BoxSizing { ContentBox, BorderBox }

pub enum FlexDirection { Row, RowReverse, Column, ColumnReverse }
pub enum FlexWrap { NoWrap, Wrap, WrapReverse }
pub enum JustifyContent {
    Start, End, FlexStart, FlexEnd, Center, Left, Right,
    SpaceBetween, SpaceAround, SpaceEvenly, Stretch,
}
pub enum AlignItems { Start, End, FlexStart, FlexEnd, Center, Stretch, Baseline, FirstBaseline, LastBaseline }
pub enum AlignContent { Start, End, FlexStart, FlexEnd, Center, Stretch, Baseline,
                       SpaceBetween, SpaceAround, SpaceEvenly, Normal }
pub enum AlignSelf { Auto, Start, End, FlexStart, FlexEnd, Center, Stretch, Baseline }
pub enum JustifySelf { Auto, Start, End, Center, Stretch, FlexStart, FlexEnd, Left, Right }

pub enum FontWeight {
    Thin,        // 100
    ExtraLight,  // 200
    Light,       // 300
    Normal,      // 400
    Medium,      // 500
    SemiBold,    // 600
    Bold,        // 700
    ExtraBold,   // 800
    Black,       // 900
    ExtraBlack,  // 950
    Weight(u16), // 1..1000
    Bolder, Lighter,
}

pub enum FontStyle {
    Normal,
    Italic,
    Oblique,
    ObliqueAngle(f32),   // -90..90 deg
}

pub enum FontStretch {
    UltraCondensed, ExtraCondensed, Condensed, SemiCondensed,
    Normal,
    SemiExpanded, Expanded, ExtraExpanded, UltraExpanded,
    Percent(f32),
}

pub enum TextAlign { Left, Right, Center, Justify, Start, End, MatchParent, JustifyAll }
pub enum TextTransform { None, Capitalize, Uppercase, Lowercase, FullWidth, FullSizeKana }
pub enum TextWrap { Wrap, NoWrap, Balance, Pretty, Stable }
pub enum WhiteSpace { Normal, NoWrap, Pre, PreWrap, PreLine, BreakSpaces }
pub enum WordBreak { Normal, KeepAll, BreakAll, BreakWord }
pub enum OverflowWrap { Normal, Anywhere, BreakWord }
pub enum Hyphens { None, Manual, Auto }
pub enum Direction { Ltr, Rtl }
pub enum WritingMode { HorizontalTb, VerticalRl, VerticalLr, SidewaysRl, SidewaysLr }

pub struct TextDecoration {
    pub line: TextDecorationLine,    // bitflags: Underline/Overline/LineThrough
    pub style: TextDecorationStyle,
    pub color: Option<Color>,
    pub thickness: Option<Dimension>,
}

pub struct LineHeight(pub LineHeightValue);
pub enum LineHeightValue { Normal, Number(f32), Length(Dimension) }

pub struct TextShadow {
    pub x: Dimension, pub y: Dimension,
    pub blur: Dimension, pub color: Color,
}

pub struct BoxShadow {
    pub x: Dimension, pub y: Dimension,
    pub blur: Dimension, pub spread: Dimension,
    pub color: Color, pub inset: bool,
}

pub struct Outline {
    pub width: Dimension,
    pub style: BorderStyle,
    pub color: Color,
}

pub enum BorderStyle {
    None, Hidden, Dotted, Dashed, Solid, Double, Groove, Ridge, Inset, Outset,
}

pub struct BorderEdges {
    pub top: BorderSide, pub right: BorderSide,
    pub bottom: BorderSide, pub left: BorderSide,
}

pub struct BorderSide {
    pub width: Dimension,
    pub style: BorderStyle,
    pub color: Color,
}

pub struct BorderRadius {
    pub top_left: BorderRadiusValue,
    pub top_right: BorderRadiusValue,
    pub bottom_right: BorderRadiusValue,
    pub bottom_left: BorderRadiusValue,
}

pub enum BorderRadiusValue {
    Single(Dimension),
    Elliptical(Dimension, Dimension),   // (horizontal, vertical)
}

pub enum OverflowAxis { Visible, Hidden, Scroll, Auto, Clip }

pub enum Cursor {
    Auto, Default, None, ContextMenu, Help, Pointer, Progress, Wait,
    Cell, Crosshair, Text, VerticalText, Alias, Copy, Move, NoDrop, NotAllowed,
    Grab, Grabbing, AllScroll, ColResize, RowResize,
    NResize, EResize, SResize, WResize, NEResize, NWResize, SEResize, SWResize,
    EWResize, NSResize, NESWResize, NWSEResize,
    ZoomIn, ZoomOut,
    Url { url: String, x: i32, y: i32, fallback: Box<Cursor> },
}

pub enum PointerEventsMode {
    Auto, None, VisiblePainted, VisibleFill, VisibleStroke, Visible,
    Painted, Fill, Stroke, All,
}

pub enum UserSelect { Auto, Text, None, All, Contain, Element }

pub struct TouchAction {
    pub flags: TouchActionFlags,    // bitflags: PanX/PanLeft/PanRight/PanY/PanUp/PanDown/PinchZoom/Manipulation
}

// Transform
pub enum TransformFunction {
    Translate(Dimension, Dimension),
    Translate3d(Dimension, Dimension, Dimension),
    TranslateX(Dimension), TranslateY(Dimension), TranslateZ(Dimension),
    Scale(f32, f32), Scale3d(f32, f32, f32),
    ScaleX(f32), ScaleY(f32), ScaleZ(f32),
    Rotate(Angle),
    Rotate3d(f32, f32, f32, Angle),
    RotateX(Angle), RotateY(Angle), RotateZ(Angle),
    Skew(Angle, Angle), SkewX(Angle), SkewY(Angle),
    Matrix([f32; 6]),
    Matrix3d([f32; 16]),
    Perspective(Dimension),
}

pub struct Angle(pub AngleValue);
pub enum AngleValue { Deg(f32), Rad(f32), Grad(f32), Turn(f32) }

// Filter
pub enum FilterFunction {
    Blur(Dimension),
    Brightness(f32),     // 0..  (1.0 = no change)
    Contrast(f32),
    DropShadow { x: Dimension, y: Dimension, blur: Dimension, color: Color },
    Grayscale(f32),
    HueRotate(Angle),
    Invert(f32),
    Opacity(f32),
    Saturate(f32),
    Sepia(f32),
    Url(String),
}

// Transition / Animation
pub struct Transition {
    pub property: TransitionProperty,
    pub duration: Time,
    pub timing_function: TimingFunction,
    pub delay: Time,
}

pub enum TransitionProperty { All, None, Property(&'static str) }

pub struct Animation {
    pub name: String,                   // @keyframes имя
    pub duration: Time,
    pub timing_function: TimingFunction,
    pub delay: Time,
    pub iteration_count: IterationCount,
    pub direction: AnimationDirection,
    pub fill_mode: AnimationFillMode,
    pub play_state: AnimationPlayState,
}

pub enum TimingFunction {
    Linear, Ease, EaseIn, EaseOut, EaseInOut,
    StepStart, StepEnd, Steps(u32, StepPosition),
    CubicBezier(f32, f32, f32, f32),
    LinearStops(Vec<(f32, f32)>),    // CSS Easing L2
}

pub enum IterationCount { Number(f32), Infinite }
pub enum AnimationDirection { Normal, Reverse, Alternate, AlternateReverse }
pub enum AnimationFillMode { None, Forwards, Backwards, Both }
pub enum AnimationPlayState { Running, Paused }

pub struct Time(pub TimeValue);
pub enum TimeValue { Ms(f32), S(f32) }
```

### 3.5. Стили для псевдо-классов и состояний

Это **отдельная композиция**, не часть `Style` напрямую (один Style = один state). Идея:

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleSet {
    pub base: Style,
    pub hover: Option<Style>,
    pub focus: Option<Style>,
    pub focus_visible: Option<Style>,
    pub focus_within: Option<Style>,
    pub active: Option<Style>,
    pub disabled: Option<Style>,
    pub checked: Option<Style>,
    pub placeholder: Option<Style>,
    pub first_child: Option<Style>,
    pub last_child: Option<Style>,
    pub nth_child: Vec<(NthSelector, Style)>,
    pub media: Vec<(MediaQuery, Style)>,
    pub container: Vec<(ContainerQuery, Style)>,
}
```

**Решение для MVP:** `Style` остаётся скалярным, а `StyleSet` — отдельная композиция, которая на этапе commit (или внутри рендерера) разворачивается в:
- Несколько `Style` хранятся в host-node.
- Рендерер сам тоггает их по state-флагам узла (для web — через `class:`-вставки, для TUI — через runtime-выбор).

Альтернатива (более React-like): использовать стейт компонента (`use_state(hovered)`) и менять `Style` напрямую. Это проще архитектурно, но менее эффективно.

### 3.6. Builder API для Style

Текущий builder покрывает ~20 свойств. Расширяется до ~120+:

```rust
impl Style {
    // Box
    pub fn width(self, d: impl Into<Dimension>) -> Self;
    pub fn height(self, d: impl Into<Dimension>) -> Self;
    pub fn size(self, d: impl Into<Dimension>) -> Self;  // width + height
    pub fn min_width(self, d: impl Into<Dimension>) -> Self;
    pub fn min_height(self, d: impl Into<Dimension>) -> Self;
    pub fn max_width(self, d: impl Into<Dimension>) -> Self;
    pub fn max_height(self, d: impl Into<Dimension>) -> Self;
    pub fn aspect_ratio(self, ratio: f32) -> Self;
    pub fn box_sizing(self, bs: BoxSizing) -> Self;
    pub fn padding(self, d: impl Into<Dimension>) -> Self;
    pub fn padding_top(self, d: impl Into<Dimension>) -> Self;
    pub fn padding_x(self, d: impl Into<Dimension>) -> Self;
    pub fn padding_y(self, d: impl Into<Dimension>) -> Self;
    pub fn padding_edges(self, e: Edges) -> Self;
    pub fn margin(self, d: impl Into<DimensionAuto>) -> Self;
    pub fn margin_auto(self) -> Self;
    /* ... margin_top, margin_x, margin_y ... */

    // Position
    pub fn relative(self) -> Self;
    pub fn absolute(self) -> Self;
    pub fn fixed(self) -> Self;
    pub fn sticky(self) -> Self;
    pub fn top(self, d: impl Into<Dimension>) -> Self;
    pub fn right(self, d: impl Into<Dimension>) -> Self;
    pub fn bottom(self, d: impl Into<Dimension>) -> Self;
    pub fn left(self, d: impl Into<Dimension>) -> Self;
    pub fn inset(self, d: impl Into<Dimension>) -> Self;
    pub fn z_index(self, z: i32) -> Self;

    // Display
    pub fn block(self) -> Self;
    pub fn inline(self) -> Self;
    pub fn inline_block(self) -> Self;
    pub fn flex(self) -> Self;
    pub fn flex_row(self) -> Self;
    pub fn flex_col(self) -> Self;
    pub fn grid(self) -> Self;
    pub fn none(self) -> Self;
    pub fn opacity(self, o: f32) -> Self;
    pub fn visibility(self, v: Visibility) -> Self;

    // Flexbox
    pub fn flex_direction(self, fd: FlexDirection) -> Self;
    pub fn flex_wrap(self, fw: FlexWrap) -> Self;
    pub fn justify(self, jc: JustifyContent) -> Self;
    pub fn items(self, ai: AlignItems) -> Self;
    pub fn content(self, ac: AlignContent) -> Self;
    pub fn self_align(self, asf: AlignSelf) -> Self;
    pub fn gap(self, g: impl Into<GapSize>) -> Self;
    pub fn row_gap(self, d: impl Into<Dimension>) -> Self;
    pub fn column_gap(self, d: impl Into<Dimension>) -> Self;
    pub fn grow(self, g: f32) -> Self;
    pub fn shrink(self, s: f32) -> Self;
    pub fn basis(self, d: impl Into<Dimension>) -> Self;
    pub fn order(self, o: i32) -> Self;

    // Grid (новое)
    pub fn grid_rows(self, tracks: impl Into<TrackList>) -> Self;
    pub fn grid_cols(self, tracks: impl Into<TrackList>) -> Self;
    pub fn grid_row(self, line: impl Into<GridLine>) -> Self;
    pub fn grid_col(self, line: impl Into<GridLine>) -> Self;
    pub fn grid_area(self, name: impl Into<String>) -> Self;

    // Typography
    pub fn color(self, c: Color) -> Self;
    pub fn font_family(self, f: impl Into<FontFamilyList>) -> Self;
    pub fn font_size(self, d: impl Into<Dimension>) -> Self;
    pub fn font_weight(self, w: FontWeight) -> Self;
    pub fn font_style(self, s: FontStyle) -> Self;
    pub fn italic(self) -> Self;
    pub fn bold(self) -> Self;
    pub fn line_height(self, lh: impl Into<LineHeight>) -> Self;
    pub fn letter_spacing(self, d: impl Into<Dimension>) -> Self;
    pub fn text_align(self, ta: TextAlign) -> Self;
    pub fn center(self) -> Self;  // shortcut: text_align(Center)
    pub fn text_decoration(self, td: TextDecoration) -> Self;
    pub fn underline(self) -> Self;
    pub fn strikethrough(self) -> Self;
    pub fn text_transform(self, tt: TextTransform) -> Self;
    pub fn uppercase(self) -> Self;
    pub fn lowercase(self) -> Self;
    pub fn capitalize(self) -> Self;
    pub fn white_space(self, ws: WhiteSpace) -> Self;
    pub fn nowrap(self) -> Self;
    pub fn pre(self) -> Self;
    pub fn truncate(self) -> Self;  // overflow:hidden + text-overflow:ellipsis + nowrap

    // Background
    pub fn background(self, bg: impl Into<Background>) -> Self;
    pub fn bg_color(self, c: Color) -> Self;
    pub fn bg_image(self, url: impl Into<String>) -> Self;
    pub fn bg_gradient(self, g: LinearGradient) -> Self;
    pub fn bg_size(self, sz: BackgroundSize) -> Self;
    pub fn bg_position(self, p: BackgroundPosition) -> Self;
    pub fn bg_repeat(self, r: BackgroundRepeat) -> Self;

    // Border
    pub fn border(self, w: impl Into<Dimension>) -> Self;
    pub fn border_color(self, c: Color) -> Self;
    pub fn border_style(self, s: BorderStyle) -> Self;
    pub fn border_radius(self, d: impl Into<Dimension>) -> Self;
    pub fn rounded(self, d: impl Into<Dimension>) -> Self;  // alias
    pub fn outline(self, w: impl Into<Dimension>, c: Color) -> Self;

    // Effects
    pub fn shadow(self, s: BoxShadow) -> Self;
    pub fn text_shadow(self, s: TextShadow) -> Self;
    pub fn blur(self, d: impl Into<Dimension>) -> Self;
    pub fn brightness(self, n: f32) -> Self;
    pub fn filter(self, f: FilterFunction) -> Self;

    // Transform
    pub fn translate(self, x: impl Into<Dimension>, y: impl Into<Dimension>) -> Self;
    pub fn rotate(self, a: impl Into<Angle>) -> Self;
    pub fn scale(self, s: f32) -> Self;
    pub fn transform(self, t: TransformFunction) -> Self;
    pub fn transform_origin(self, o: TransformOrigin) -> Self;

    // Transition
    pub fn transition(self, t: Transition) -> Self;
    pub fn transition_all(self, dur: Time) -> Self;

    // Cursor / interaction
    pub fn cursor(self, c: Cursor) -> Self;
    pub fn pointer(self) -> Self;       // cursor(Pointer)
    pub fn pointer_events(self, p: PointerEventsMode) -> Self;
    pub fn user_select(self, u: UserSelect) -> Self;
    pub fn no_select(self) -> Self;     // user_select(None)

    // Overflow
    pub fn overflow(self, o: OverflowAxis) -> Self;
    pub fn overflow_x(self, o: OverflowAxis) -> Self;
    pub fn overflow_y(self, o: OverflowAxis) -> Self;
    pub fn overflow_hidden(self) -> Self;
    pub fn overflow_scroll(self) -> Self;
    pub fn overflow_auto(self) -> Self;
    pub fn scroll_smooth(self) -> Self;

    // Custom properties / variables
    pub fn var(self, name: &'static str, value: impl Into<String>) -> Self;

    // Raw escape hatch
    pub fn raw(self, prop: &'static str, value: impl Into<String>) -> Self;
}
```

---

## 4. Расширение `kou-core::element` и Builder API

### 4.1. Расширенный `HostElement`

```rust
pub struct HostElement {
    pub tag: ElementTag,
    pub namespace: Option<&'static str>,    // ← новое (HTML/SVG/MathML)
    pub style: Style,
    pub style_set: Option<StyleSet>,        // ← новое (для :hover/:focus и пр.)
    pub attrs: Vec<(AttrName, AttrValue, PropMode)>,   // ← добавляется PropMode
    pub listeners: Vec<EventHandler>,
    pub children: Vec<Element>,
    pub key: Option<String>,
    pub node_ref: Option<NodeRef>,           // ← новое
    pub inner_html: Option<String>,          // ← новое (dangerously_set_inner_html)
}

#[derive(Clone)]
pub struct NodeRef {
    pub(crate) state: Rc<RefCell<NodeRefState>>,
}

pub(crate) struct NodeRefState {
    pub host_id: Option<HostId>,
    pub on_mount: Vec<Box<dyn FnOnce(HostId)>>,
    pub on_unmount: Vec<Box<dyn FnOnce()>>,
}

impl NodeRef {
    pub fn new() -> Self;
    pub fn current(&self) -> Option<HostId>;
    pub fn on_mount(&self, cb: impl FnOnce(HostId) + 'static);
    pub fn on_unmount(&self, cb: impl FnOnce() + 'static);
}

// Hook:
pub fn use_node_ref() -> NodeRef;
```

### 4.2. Расширение `Element`

```rust
pub enum Element {
    Host(Box<HostElement>),
    Component(Box<ComponentElement>),
    Text(String),
    Fragment(Vec<Element>),
    Context(Box<ContextElement>),

    // Новое:
    Comment(String),
    Conditional { condition: Rc<dyn Fn() -> bool>, on_true: Box<Element>, on_false: Box<Element> },
    Suspense { fallback: Box<Element>, children: Vec<Element> },
    ErrorBoundary { fallback: Box<dyn Fn(&ErrorInfo) -> Element>, children: Vec<Element> },
    Portal { target: PortalTarget, children: Vec<Element> },
}
```

### 4.3. Полный набор тегов в builder

Создаются хелперы для всех тегов из §2.1 (ниже — выборка наиболее ходовых):

```rust
// Document sections
pub fn html() -> ElementBuilder<HtmlElementType> { ... }
pub fn head() -> ElementBuilder<HeadElementType> { ... }
pub fn body() -> ElementBuilder<BodyElementType> { ... }
pub fn header() -> ElementBuilder<HeaderElementType> { ... }
pub fn footer() -> ElementBuilder<FooterElementType> { ... }
pub fn nav() -> ElementBuilder<NavElementType> { ... }
pub fn main_() -> ElementBuilder<MainElementType> { ... }  // main — keyword
pub fn section() -> ElementBuilder<SectionElementType> { ... }
pub fn article() -> ElementBuilder<ArticleElementType> { ... }
pub fn aside() -> ElementBuilder<AsideElementType> { ... }
pub fn address() -> ElementBuilder<AddressElementType> { ... }

// Headings
pub fn h1() -> ElementBuilder<HeadingElementType<1>> { ... }
pub fn h2() -> ElementBuilder<HeadingElementType<2>> { ... }
pub fn h3() -> ElementBuilder<HeadingElementType<3>> { ... }
pub fn h4() -> ElementBuilder<HeadingElementType<4>> { ... }
pub fn h5() -> ElementBuilder<HeadingElementType<5>> { ... }
pub fn h6() -> ElementBuilder<HeadingElementType<6>> { ... }

// Text
pub fn p() -> ElementBuilder<PElementType> { ... }
pub fn pre() -> ElementBuilder<PreElementType> { ... }
pub fn blockquote() -> ElementBuilder<BlockquoteElementType> { ... }
pub fn hr() -> ElementBuilder<HrElementType> { ... }       // void
pub fn ol() -> ElementBuilder<OlElementType> { ... }
pub fn ul() -> ElementBuilder<UlElementType> { ... }
pub fn li() -> ElementBuilder<LiElementType> { ... }
pub fn dl() -> ElementBuilder<DlElementType> { ... }
pub fn dt() -> ElementBuilder<DtElementType> { ... }
pub fn dd() -> ElementBuilder<DdElementType> { ... }
pub fn figure() -> ElementBuilder<FigureElementType> { ... }
pub fn figcaption() -> ElementBuilder<FigcaptionElementType> { ... }
pub fn div() -> ElementBuilder<DivElementType> { ... }      // уже есть

// Inline phrasing
pub fn a() -> ElementBuilder<AElementType> { ... }
pub fn span() -> ElementBuilder<SpanElementType> { ... }   // уже есть
pub fn abbr() -> ElementBuilder<AbbrElementType> { ... }
pub fn b() -> ElementBuilder<BElementType> { ... }
pub fn br() -> ElementBuilder<BrElementType> { ... }       // void
pub fn cite() -> ElementBuilder<CiteElementType> { ... }
pub fn code() -> ElementBuilder<CodeElementType> { ... }
pub fn em() -> ElementBuilder<EmElementType> { ... }
pub fn i() -> ElementBuilder<IElementType> { ... }
pub fn kbd() -> ElementBuilder<KbdElementType> { ... }
pub fn mark() -> ElementBuilder<MarkElementType> { ... }
pub fn q() -> ElementBuilder<QElementType> { ... }
pub fn s() -> ElementBuilder<SElementType> { ... }
pub fn samp() -> ElementBuilder<SampElementType> { ... }
pub fn small() -> ElementBuilder<SmallElementType> { ... }
pub fn strong() -> ElementBuilder<StrongElementType> { ... }
pub fn sub() -> ElementBuilder<SubElementType> { ... }
pub fn sup() -> ElementBuilder<SupElementType> { ... }
pub fn time() -> ElementBuilder<TimeElementType> { ... }
pub fn u() -> ElementBuilder<UElementType> { ... }
pub fn var_() -> ElementBuilder<VarElementType> { ... }   // var — keyword
pub fn wbr() -> ElementBuilder<WbrElementType> { ... }     // void

// Edit
pub fn ins() -> ElementBuilder<InsElementType> { ... }
pub fn del() -> ElementBuilder<DelElementType> { ... }

// Media / embedded
pub fn img() -> ElementBuilder<ImgElementType> { ... }     // void
pub fn picture() -> ElementBuilder<PictureElementType> { ... }
pub fn source() -> ElementBuilder<SourceElementType> { ... } // void
pub fn audio() -> ElementBuilder<AudioElementType> { ... }
pub fn video() -> ElementBuilder<VideoElementType> { ... }
pub fn track() -> ElementBuilder<TrackElementType> { ... }   // void
pub fn map_() -> ElementBuilder<MapElementType> { ... }
pub fn area() -> ElementBuilder<AreaElementType> { ... }     // void
pub fn canvas() -> ElementBuilder<CanvasElementType> { ... }
pub fn iframe() -> ElementBuilder<IframeElementType> { ... }
pub fn embed() -> ElementBuilder<EmbedElementType> { ... }   // void
pub fn object() -> ElementBuilder<ObjectElementType> { ... }
pub fn svg() -> ElementBuilder<SvgElementType> { ... }       // SVG namespace

// Tables
pub fn table() -> ElementBuilder<TableElementType> { ... }
pub fn caption() -> ElementBuilder<CaptionElementType> { ... }
pub fn colgroup() -> ElementBuilder<ColgroupElementType> { ... }
pub fn col() -> ElementBuilder<ColElementType> { ... }       // void
pub fn thead() -> ElementBuilder<TheadElementType> { ... }
pub fn tbody() -> ElementBuilder<TbodyElementType> { ... }
pub fn tfoot() -> ElementBuilder<TfootElementType> { ... }
pub fn tr() -> ElementBuilder<TrElementType> { ... }
pub fn td() -> ElementBuilder<TdElementType> { ... }
pub fn th() -> ElementBuilder<ThElementType> { ... }

// Forms
pub fn form() -> ElementBuilder<FormElementType> { ... }
pub fn label() -> ElementBuilder<LabelElementType> { ... }
pub fn input() -> ElementBuilder<InputElementType> { ... }   // уже есть
pub fn button() -> ElementBuilder<ButtonElementType> { ... } // уже есть
pub fn select() -> ElementBuilder<SelectElementType> { ... }
pub fn optgroup() -> ElementBuilder<OptgroupElementType> { ... }
pub fn option() -> ElementBuilder<OptionElementType> { ... }
pub fn textarea() -> ElementBuilder<TextareaElementType> { ... }
pub fn fieldset() -> ElementBuilder<FieldsetElementType> { ... }
pub fn legend() -> ElementBuilder<LegendElementType> { ... }
pub fn datalist() -> ElementBuilder<DatalistElementType> { ... }
pub fn output() -> ElementBuilder<OutputElementType> { ... }
pub fn progress() -> ElementBuilder<ProgressElementType> { ... }
pub fn meter() -> ElementBuilder<MeterElementType> { ... }

// Interactive
pub fn details() -> ElementBuilder<DetailsElementType> { ... }
pub fn summary() -> ElementBuilder<SummaryElementType> { ... }
pub fn dialog() -> ElementBuilder<DialogElementType> { ... }

// Pseudo / utility
pub fn text(s: impl Into<String>) -> Element { ... }         // уже есть
pub fn fragment(children: impl IntoIterator<Item = Element>) -> Element { ... } // новое
pub fn comment(s: impl Into<String>) -> Element { ... }      // новое
pub fn portal(target: PortalTarget, children: impl IntoIterator<Item = Element>) -> Element { ... }

// Custom element (web components)
pub fn custom(tag: &'static str) -> ElementBuilder<CustomElementType> { ... }
```

**ZST-типы элементов** — это паттерн a-la Dioxus: `struct DivElementType;`, `struct InputElementType;`. Они дают **compile-time проверку допустимых атрибутов** через `impl InputElementType { pub fn value(...) ... }` без типизированной матрицы input-types.

`ElementBuilder<T>` — generic-параметр определяет, какие методы доступны через дополнительные `impl`-блоки.

### 4.4. Универсальный `ElementBuilder` API — сокращения

Сейчас 8 публичных методов. Расширение до полного набора:

```rust
impl<T: ElementType> ElementBuilder<T> {
    // === Уже есть ===
    pub fn style(self, s: Style) -> Self;
    pub fn key(self, k: impl Into<String>) -> Self;
    pub fn attr(self, name: AttrName, value: impl Into<AttrValue>) -> Self;
    pub fn child(self, c: impl IntoElement) -> Self;
    pub fn children<I, E>(self, iter: I) -> Self where I: IntoIterator<Item = E>, E: IntoElement;
    pub fn on(self, kind: EventKind, handler: EventHandler) -> Self;
    pub fn on_click<F>(self, cb: F) -> Self;
    pub fn on_key_down<F>(self, cb: F) -> Self;
    pub fn on_scroll<F>(self, cb: F) -> Self;
    pub fn build(self) -> Element;

    // === Новое: глобальные attribute-shortcuts ===
    pub fn id(self, v: impl Into<String>) -> Self;
    pub fn class(self, v: impl Into<String>) -> Self;
    pub fn class_if(self, name: &'static str, condition: bool) -> Self;
    pub fn classes<I: IntoIterator<Item = impl Into<String>>>(self, iter: I) -> Self;
    pub fn title(self, v: impl Into<String>) -> Self;
    pub fn lang(self, v: impl Into<String>) -> Self;
    pub fn dir(self, v: Direction) -> Self;
    pub fn tab_index(self, v: i32) -> Self;
    pub fn hidden(self) -> Self;
    pub fn hidden_if(self, v: bool) -> Self;
    pub fn inert(self) -> Self;
    pub fn draggable(self, v: bool) -> Self;
    pub fn spellcheck(self, v: bool) -> Self;
    pub fn translate(self, v: bool) -> Self;
    pub fn contenteditable(self, v: ContentEditable) -> Self;
    pub fn enter_key_hint(self, v: EnterKeyHint) -> Self;
    pub fn input_mode(self, v: InputMode) -> Self;
    pub fn popover(self, mode: PopoverMode) -> Self;

    // === data-* / aria-* / custom ===
    pub fn data(self, name: &'static str, value: impl Into<AttrValue>) -> Self;
    pub fn aria(self, name: &'static str, value: impl Into<AttrValue>) -> Self;
    pub fn attr_raw(self, name: &'static str, value: impl Into<AttrValue>) -> Self;
    pub fn prop(self, name: AttrName, value: impl Into<AttrValue>) -> Self;
    pub fn prop_raw(self, name: &'static str, value: impl Into<AttrValue>) -> Self;

    // === Inline style (через namespace-метку, не Style) ===
    pub fn style_prop(self, name: &'static str, value: impl Into<String>) -> Self;
    pub fn style_var(self, name: &'static str, value: impl Into<String>) -> Self;  // --foo
    pub fn class_toggle(self, name: &'static str, signal: impl Into<bool>) -> Self;

    // === Inner HTML (опасное) ===
    pub fn dangerously_set_inner_html(self, html: impl Into<String>) -> Self;

    // === Ref ===
    pub fn node_ref(self, r: NodeRef) -> Self;

    // === Все события как сокращения ===
    pub fn on_dbl_click<F: Fn(&ClickEvent<HostId>) + 'static>(self, cb: F) -> Self;
    pub fn on_aux_click<F>(self, cb: F) -> Self;
    pub fn on_context_menu<F>(self, cb: F) -> Self;
    pub fn on_mouse_down<F>(self, cb: F) -> Self;
    pub fn on_mouse_up<F>(self, cb: F) -> Self;
    pub fn on_mouse_move<F>(self, cb: F) -> Self;
    pub fn on_mouse_enter<F>(self, cb: F) -> Self;
    pub fn on_mouse_leave<F>(self, cb: F) -> Self;
    pub fn on_pointer_down<F>(self, cb: F) -> Self;
    pub fn on_pointer_up<F>(self, cb: F) -> Self;
    pub fn on_pointer_move<F>(self, cb: F) -> Self;
    pub fn on_pointer_cancel<F>(self, cb: F) -> Self;
    pub fn on_pointer_enter<F>(self, cb: F) -> Self;
    pub fn on_pointer_leave<F>(self, cb: F) -> Self;
    pub fn on_wheel<F>(self, cb: F) -> Self;
    pub fn on_touch_start<F>(self, cb: F) -> Self;
    pub fn on_touch_move<F>(self, cb: F) -> Self;
    pub fn on_touch_end<F>(self, cb: F) -> Self;
    pub fn on_touch_cancel<F>(self, cb: F) -> Self;
    pub fn on_key_up<F>(self, cb: F) -> Self;
    pub fn on_input<F>(self, cb: F) -> Self;
    pub fn on_before_input<F>(self, cb: F) -> Self;
    pub fn on_change<F>(self, cb: F) -> Self;
    pub fn on_submit<F>(self, cb: F) -> Self;
    pub fn on_reset<F>(self, cb: F) -> Self;
    pub fn on_invalid<F>(self, cb: F) -> Self;
    pub fn on_focus<F>(self, cb: F) -> Self;
    pub fn on_blur<F>(self, cb: F) -> Self;
    pub fn on_focus_in<F>(self, cb: F) -> Self;
    pub fn on_focus_out<F>(self, cb: F) -> Self;
    pub fn on_composition_start<F>(self, cb: F) -> Self;
    pub fn on_composition_update<F>(self, cb: F) -> Self;
    pub fn on_composition_end<F>(self, cb: F) -> Self;
    pub fn on_copy<F>(self, cb: F) -> Self;
    pub fn on_cut<F>(self, cb: F) -> Self;
    pub fn on_paste<F>(self, cb: F) -> Self;
    pub fn on_drag_start<F>(self, cb: F) -> Self;
    pub fn on_drag<F>(self, cb: F) -> Self;
    pub fn on_drag_end<F>(self, cb: F) -> Self;
    pub fn on_drag_enter<F>(self, cb: F) -> Self;
    pub fn on_drag_over<F>(self, cb: F) -> Self;
    pub fn on_drag_leave<F>(self, cb: F) -> Self;
    pub fn on_drop<F>(self, cb: F) -> Self;
    pub fn on_animation_start<F>(self, cb: F) -> Self;
    pub fn on_animation_end<F>(self, cb: F) -> Self;
    pub fn on_animation_iteration<F>(self, cb: F) -> Self;
    pub fn on_transition_start<F>(self, cb: F) -> Self;
    pub fn on_transition_end<F>(self, cb: F) -> Self;
    pub fn on_toggle<F>(self, cb: F) -> Self;
    pub fn on_before_toggle<F>(self, cb: F) -> Self;
    pub fn on_load<F>(self, cb: F) -> Self;
    pub fn on_error<F>(self, cb: F) -> Self;
    pub fn on_select<F>(self, cb: F) -> Self;
    pub fn on_mounted<F>(self, cb: F) -> Self;       // kou-специфичное
    pub fn on_unmounted<F>(self, cb: F) -> Self;     // kou-специфичное

    // Event-options:
    pub fn on_with<F>(self, kind: EventKind, opts: ListenerOptions, cb: F) -> Self;
    pub fn on_passive<F>(self, kind: EventKind, cb: F) -> Self;
    pub fn on_capture<F>(self, kind: EventKind, cb: F) -> Self;
    pub fn on_once<F>(self, kind: EventKind, cb: F) -> Self;
}
```

### 4.5. Специфичные методы на типах элементов

Через `impl SpecificElementType`:

```rust
impl InputElementType {
    pub fn input_type(self, t: InputType) -> Self;
    pub fn text(self) -> Self;        // shortcut input_type(Text)
    pub fn password(self) -> Self;
    pub fn email(self) -> Self;
    pub fn number(self) -> Self;
    pub fn tel(self) -> Self;
    pub fn url(self) -> Self;
    pub fn search(self) -> Self;
    pub fn date(self) -> Self;
    pub fn time(self) -> Self;
    pub fn datetime_local(self) -> Self;
    pub fn month(self) -> Self;
    pub fn week(self) -> Self;
    pub fn color(self) -> Self;
    pub fn file(self) -> Self;
    pub fn range(self) -> Self;
    pub fn checkbox(self) -> Self;
    pub fn radio(self) -> Self;
    pub fn hidden_input(self) -> Self;
    pub fn submit_input(self) -> Self;
    pub fn reset_input(self) -> Self;
    pub fn button_input(self) -> Self;
    pub fn image_input(self) -> Self;

    // Controlled (volatile property)
    pub fn value(self, v: impl Into<AttrValue>) -> Self;       // PropMode::PropertyVolatile
    pub fn checked(self, v: bool) -> Self;                      // PropMode::PropertyVolatile
    pub fn indeterminate(self, v: bool) -> Self;                // PropMode::Property
    pub fn bind_value(self, signal: impl IntoSignal<String>) -> Self;  // controlled
    pub fn bind_checked(self, signal: impl IntoSignal<bool>) -> Self;

    // Uncontrolled (initial)
    pub fn default_value(self, v: impl Into<String>) -> Self;
    pub fn default_checked(self, v: bool) -> Self;

    // Common input attrs
    pub fn placeholder(self, p: impl Into<String>) -> Self;
    pub fn disabled(self, v: bool) -> Self;
    pub fn required(self, v: bool) -> Self;
    pub fn readonly(self, v: bool) -> Self;
    pub fn name(self, n: impl Into<String>) -> Self;
    pub fn min(self, v: impl Into<AttrValue>) -> Self;
    pub fn max(self, v: impl Into<AttrValue>) -> Self;
    pub fn step(self, v: impl Into<AttrValue>) -> Self;
    pub fn pattern(self, p: impl Into<String>) -> Self;
    pub fn min_length(self, n: u32) -> Self;
    pub fn max_length(self, n: u32) -> Self;
    pub fn size(self, n: u32) -> Self;
    pub fn autocomplete(self, v: AutocompleteToken) -> Self;
    pub fn autofocus(self, v: bool) -> Self;
    pub fn multiple(self, v: bool) -> Self;
    pub fn accept(self, v: impl Into<String>) -> Self;
    pub fn list(self, datalist_id: impl Into<String>) -> Self;
}

impl AElementType {
    pub fn href(self, url: impl Into<String>) -> Self;
    pub fn target(self, t: LinkTarget) -> Self;
    pub fn rel(self, r: impl Into<String>) -> Self;
    pub fn download(self, name: Option<&str>) -> Self;
    pub fn hreflang(self, lang: impl Into<String>) -> Self;
    pub fn referrer_policy(self, p: ReferrerPolicy) -> Self;
}

impl ImgElementType {
    pub fn src(self, url: impl Into<String>) -> Self;
    pub fn alt(self, text: impl Into<String>) -> Self;
    pub fn srcset(self, s: impl Into<String>) -> Self;
    pub fn sizes(self, s: impl Into<String>) -> Self;
    pub fn width(self, w: u32) -> Self;
    pub fn height(self, h: u32) -> Self;
    pub fn loading(self, l: LoadingMode) -> Self;     // Eager / Lazy
    pub fn decoding(self, d: DecodingMode) -> Self;    // Sync / Async / Auto
    pub fn cross_origin(self, c: CrossOrigin) -> Self;
}

impl FormElementType {
    pub fn action(self, url: impl Into<String>) -> Self;
    pub fn method(self, m: FormMethod) -> Self;
    pub fn enctype(self, e: FormEncType) -> Self;
    pub fn target(self, t: LinkTarget) -> Self;
    pub fn novalidate(self, v: bool) -> Self;
    pub fn autocomplete(self, on: bool) -> Self;
    pub fn accept_charset(self, cs: impl Into<String>) -> Self;
}

impl ButtonElementType {
    pub fn button_type(self, t: ButtonType) -> Self;    // Submit / Reset / Button
    pub fn submit(self) -> Self;
    pub fn reset(self) -> Self;
    pub fn disabled(self, v: bool) -> Self;
    pub fn name(self, n: impl Into<String>) -> Self;
    pub fn value(self, v: impl Into<String>) -> Self;
    pub fn form(self, id: impl Into<String>) -> Self;
    pub fn form_action(self, url: impl Into<String>) -> Self;
    /* и т.д. */
    pub fn popover_target(self, id: impl Into<String>) -> Self;
    pub fn popover_target_action(self, a: PopoverAction) -> Self;
}

impl SelectElementType {
    pub fn value(self, v: impl Into<String>) -> Self;       // PropertyVolatile с queueMicrotask
    pub fn bind_value(self, signal: impl IntoSignal<String>) -> Self;
    pub fn multiple(self, v: bool) -> Self;
    pub fn size(self, n: u32) -> Self;
    pub fn disabled(self, v: bool) -> Self;
    pub fn required(self, v: bool) -> Self;
    pub fn autofocus(self, v: bool) -> Self;
    pub fn name(self, n: impl Into<String>) -> Self;
}

impl OptionElementType {
    pub fn value(self, v: impl Into<String>) -> Self;
    pub fn selected(self, v: bool) -> Self;
    pub fn disabled(self, v: bool) -> Self;
    pub fn label(self, l: impl Into<String>) -> Self;
}

impl TextareaElementType {
    pub fn value(self, v: impl Into<String>) -> Self;          // PropertyVolatile
    pub fn bind_value(self, signal: impl IntoSignal<String>) -> Self;
    pub fn rows(self, n: u32) -> Self;
    pub fn cols(self, n: u32) -> Self;
    pub fn placeholder(self, p: impl Into<String>) -> Self;
    pub fn wrap(self, w: WrapMode) -> Self;
    pub fn max_length(self, n: u32) -> Self;
    pub fn min_length(self, n: u32) -> Self;
    pub fn disabled(self, v: bool) -> Self;
    pub fn readonly(self, v: bool) -> Self;
    pub fn required(self, v: bool) -> Self;
}

impl LabelElementType {
    pub fn for_(self, id: impl Into<String>) -> Self;
}

impl DialogElementType {
    pub fn open(self, v: bool) -> Self;
    // Методы-команды (через NodeRef):
    // dialog_ref.show(), .show_modal(), .close()
}

impl DetailsElementType {
    pub fn open(self, v: bool) -> Self;
}

impl AudioElementType {
    pub fn src(self, url: impl Into<String>) -> Self;
    pub fn controls(self, v: bool) -> Self;
    pub fn autoplay(self, v: bool) -> Self;
    pub fn loop_(self, v: bool) -> Self;
    pub fn muted(self, v: bool) -> Self;
    pub fn preload(self, p: PreloadMode) -> Self;
    pub fn cross_origin(self, c: CrossOrigin) -> Self;
}

impl VideoElementType {
    /* всё из Audio + */
    pub fn poster(self, url: impl Into<String>) -> Self;
    pub fn width(self, w: u32) -> Self;
    pub fn height(self, h: u32) -> Self;
    pub fn plays_inline(self, v: bool) -> Self;
    pub fn disable_picture_in_picture(self, v: bool) -> Self;
}

impl IframeElementType {
    pub fn src(self, url: impl Into<String>) -> Self;
    pub fn srcdoc(self, html: impl Into<String>) -> Self;
    pub fn sandbox(self, flags: SandboxFlags) -> Self;
    pub fn allow(self, policy: impl Into<String>) -> Self;
    pub fn allow_fullscreen(self, v: bool) -> Self;
    pub fn loading(self, l: LoadingMode) -> Self;
    pub fn referrer_policy(self, p: ReferrerPolicy) -> Self;
    pub fn width(self, w: u32) -> Self;
    pub fn height(self, h: u32) -> Self;
}

impl TdElementType {
    pub fn colspan(self, n: u32) -> Self;
    pub fn rowspan(self, n: u32) -> Self;
    pub fn headers(self, ids: impl Into<String>) -> Self;
}

impl ThElementType {
    /* td + */
    pub fn scope(self, s: ScopeValue) -> Self;
    pub fn abbr(self, text: impl Into<String>) -> Self;
}

impl OlElementType {
    pub fn reversed(self, v: bool) -> Self;
    pub fn start(self, n: i32) -> Self;
    pub fn ol_type(self, t: OlType) -> Self;
}

impl ProgressElementType {
    pub fn value(self, v: f64) -> Self;
    pub fn max(self, m: f64) -> Self;
}

impl MeterElementType {
    pub fn value(self, v: f64) -> Self;
    pub fn min(self, v: f64) -> Self;
    pub fn max(self, v: f64) -> Self;
    pub fn low(self, v: f64) -> Self;
    pub fn high(self, v: f64) -> Self;
    pub fn optimum(self, v: f64) -> Self;
}

/* ... аналогично для всех остальных тегов ... */
```

### 4.6. ARIA как first-class

Через extension-trait:

```rust
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum Role {
    // Landmark
    Banner, Complementary, ContentInfo, Form, Main, Navigation, Region, Search,

    // Widget
    Button, Checkbox, GridCell, Link, MenuItem, MenuItemCheckbox, MenuItemRadio,
    Option, ProgressBar, Radio, ScrollBar, SearchBox, Separator, Slider, SpinButton,
    Switch, Tab, TabPanel, TextBox, TreeItem,
    ComboBox, Grid, ListBox, Menu, MenuBar, RadioGroup, TabList, Tree, TreeGrid,

    // Document structure
    Application, Article, Blockquote, Caption, Cell, Code, ColumnHeader, Definition,
    Deletion, Directory, Document, Emphasis, Feed, Figure, Generic, Group, Heading,
    Img, Insertion, List, ListItem, Mark, Math, Meter, None_, Note, Paragraph,
    Presentation, Row, RowGroup, RowHeader, Strong, Subscript, Superscript,
    Suggestion, Table, Term, Time, Toolbar, Tooltip,

    // Live region
    Alert, Log, Marquee, Status, Timer,

    // Window
    AlertDialog, Dialog,

    // Custom
    Custom(&'static str),
}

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

impl<T: ElementType> AriaAttributes for ElementBuilder<T> { /* blanket impl */ }
```

### 4.7. Controlled inputs — паттерн

Базовый паттерн (без signals):

```rust
fn name_input() -> Element {
    let (name, set_name) = use_state(|| String::new());

    input()
        .text()
        .value(name.clone())                // PropertyVolatile — переписывает каждый render
        .on_input(move |e: &DomEvent<HostId>| {
            if let DomEvent::Input(ev) = e {
                set_name.set(ev.value.clone());
            }
        })
        .build()
}
```

С signals (Фаза 3):

```rust
fn name_input() -> Element {
    let name = use_signal(|| String::new());

    input()
        .text()
        .bind_value(name)                   // двусторонняя привязка
        .build()
}
```

`bind_value` разворачивается в `.value(signal.read()) + .on_input(move |e| signal.set(e.value))`. Это синтаксический сахар.

### 4.8. Form validation hooks

```rust
pub struct ValidityState {
    pub value_missing: bool,
    pub type_mismatch: bool,
    pub pattern_mismatch: bool,
    pub too_long: bool,
    pub too_short: bool,
    pub range_underflow: bool,
    pub range_overflow: bool,
    pub step_mismatch: bool,
    pub bad_input: bool,
    pub custom_error: bool,
    pub valid: bool,
}

pub fn use_validity(node_ref: &NodeRef) -> ReadOnly<ValidityState>;

// Builder:
input().email().required(true).set_custom_validity(|v| {
    if v.contains("@") && v.ends_with(".com") { Ok(()) } else { Err("Must be .com email") }
})
```

---

## 5. Расширение `kou-events` — модель делегирования

### 5.1. Event delegation: один root-handler

По схеме Dioxus (см. отчёт о Dioxus): `Renderer` для web регистрирует ровно один глобальный `addEventListener` на root для каждого type-а. При срабатывании:

1. `walk_event(target) → найти узел с `data-kou-id` атрибутом (или внутренним lookup'ом)`.
2. Превратить web-sys event в `DomEvent<HostId>` через `EventConverter`.
3. Bubble через VDOM-иерархию (по `parent` в Fiber), а не реальный DOM.
4. Каждый листенер может вызвать `event.stop_propagation()` или `event.prevent_default()`.
5. После всех обработчиков — если `prevent_default` установлен, вызвать `web_sys_event.prevent_default()`.

`Renderer` API расширяется:

```rust
pub trait Renderer: 'static {
    type NodeId: HostNodeId;

    fn create_root(&mut self) -> Self::NodeId;
    fn apply_mutations(&mut self, muts: &[Mutation<Self::NodeId>]);
    fn event_receiver(&mut self) -> EventReceiver<Self::NodeId>;
    fn run(self, root: Element, scheduler: Scheduler);

    // === Новое: ===
    /// Поддерживает ли рендерер event delegation (один root-handler).
    fn supports_delegation(&self) -> bool { false }

    /// Установить focus на узел.
    fn focus(&mut self, id: Self::NodeId);

    /// Прочитать текущую validity (для controlled forms).
    fn validity_state(&self, id: Self::NodeId) -> Option<ValidityState>;
    fn set_custom_validity(&mut self, id: Self::NodeId, message: &str);

    /// Получить layout-rect узла (для tooltip positioning и т.д.).
    fn bounding_rect(&self, id: Self::NodeId) -> Option<Rect>;

    /// Scroll API.
    fn scroll_to(&mut self, id: Self::NodeId, x: f64, y: f64, behavior: ScrollBehavior);
    fn scroll_into_view(&mut self, id: Self::NodeId, options: ScrollIntoViewOptions);

    /// Pointer capture.
    fn set_pointer_capture(&mut self, id: Self::NodeId, pointer_id: i32);
    fn release_pointer_capture(&mut self, id: Self::NodeId, pointer_id: i32);

    /// Selection (для input/textarea).
    fn set_selection_range(&mut self, id: Self::NodeId, start: u32, end: u32);

    /// Hint для повторного покраски (TUI-специфичный, но можно сделать universal).
    fn request_redraw(&mut self);

    /// Render-platform info.
    fn platform(&self) -> Platform;  // Web / Tui / Native
}
```

### 5.2. `EventConverter` trait (renderer-agnostic)

```rust
pub trait EventConverter<Id: HostNodeId> {
    fn convert_pointer(&self, raw: &dyn Any, target: Id) -> Option<PointerEvent<Id>>;
    fn convert_click(&self, raw: &dyn Any, target: Id) -> Option<ClickEvent<Id>>;
    fn convert_wheel(&self, raw: &dyn Any, target: Id) -> Option<WheelEvent<Id>>;
    fn convert_keyboard(&self, raw: &dyn Any, target: Id) -> Option<KeyboardEvent<Id>>;
    fn convert_input(&self, raw: &dyn Any, target: Id) -> Option<InputEvent<Id>>;
    fn convert_focus(&self, raw: &dyn Any, target: Id) -> Option<FocusEvent<Id>>;
    fn convert_drag(&self, raw: &dyn Any, target: Id) -> Option<DragEvent<Id>>;
    fn convert_touch(&self, raw: &dyn Any, target: Id) -> Option<TouchEvent<Id>>;
    fn convert_clipboard(&self, raw: &dyn Any, target: Id) -> Option<ClipboardEvent<Id>>;
    fn convert_composition(&self, raw: &dyn Any, target: Id) -> Option<CompositionEvent<Id>>;
    fn convert_form(&self, raw: &dyn Any, target: Id) -> Option<FormEvent<Id>>;
    fn convert_animation(&self, raw: &dyn Any, target: Id) -> Option<AnimationEvent<Id>>;
    fn convert_transition(&self, raw: &dyn Any, target: Id) -> Option<TransitionEvent<Id>>;
    fn convert_toggle(&self, raw: &dyn Any, target: Id) -> Option<ToggleEvent<Id>>;
    fn convert_media(&self, raw: &dyn Any, target: Id) -> Option<MediaEvent<Id>>;
    fn convert_window(&self, raw: &dyn Any) -> Option<WindowEvent>;
}
```

Каждый рендерер (`kou-tui`, `kou-web`, `kou-native`) предоставляет свою реализацию. Это и есть **главная точка унификации событий** — выбранная архитектура Dioxus (а не «каждое событие конвертирует ядро»).

### 5.3. Observer-хуки

```rust
pub fn use_intersection_observer(
    node_ref: &NodeRef,
    options: IntersectionObserverOptions,
    on_change: impl Fn(IntersectionEntry) + 'static,
);

pub fn use_resize_observer(
    node_ref: &NodeRef,
    options: ResizeObserverOptions,
    on_resize: impl Fn(ResizeEntry) + 'static,
);

pub fn use_mutation_observer(
    node_ref: &NodeRef,
    options: MutationObserverOptions,
    on_mutation: impl Fn(&[MutationRecord]) + 'static,
);

// Cleanup автоматический на unmount.
```

В TUI ResizeObserver реализуется через хук в `kou-tui` ресайз-логику. На web — через нативный API.

---

## 6. Что меняется в `kou-tui` (Phase 1.5)

Сейчас в TUI **`attrs` хранятся, но никогда не читаются**, **`tag` помечен `dead_code`**, **`listeners` хранится но не проверяется при диспатче**, **focus-management отсутствует**. v2.0 закрывает это:

### 6.1. Использование атрибутов в TUI

| Атрибут | Поведение в TUI |
|---|---|
| `Disabled` | блокировать `Click`/`Input` события + автоматически менять цвет (через состояние) |
| `Hidden` | пропускать в paint и hit-test |
| `Title` | показывать как tooltip на hover (новая фича) |
| `Value` / `Placeholder` (для `<input>`) | рисовать в виде text-input с курсором; placeholder тусклым |
| `Checked` | отрисовка `[x]` / `[ ]` для checkbox |
| `TabIndex` | использовать для focus order (см. §6.3) |
| `Role` (`button`/`link`/...) | визуальный hint через цвет/border |
| `AriaLabel` | подсказка для screen-reader (на TUI — может быть в status bar) |

### 6.2. Использование тега в TUI

| Tag | Поведение по умолчанию |
|---|---|
| `Button` | бордер + центрированный текст, hover/pressed состояния |
| `Input` | бордер + курсор + поддержка ввода с клавиатуры |
| `Hr` | горизонтальная линия (`─` или `═`) |
| `A` | подчёркнутый цветом link (Ctrl+Click открывает в браузере) |
| `H1..H6` | разные шрифты-веса (bold + крупный для h1) |
| `Img` | placeholder с alt-текстом (TUI не может рисовать pixel-art из URL) |
| `Pre/Code` | моноширинный текст, сохранение whitespace |
| `Ul/Ol/Li` | автоматические буллеты/нумерация |
| `Table/Tr/Td/Th` | сетка с автоматическими бордерами |
| `Details/Summary` | сворачивающийся блок |
| `Dialog` | модальный поверх остального |
| `Hidden` (по любому пути) | скип |

### 6.3. Focus management в TUI

```rust
struct TuiRenderer {
    // ... существующие поля
    focusable: Vec<HostId>,        // ← порядок по DOM + tab_index
    focused: Option<HostId>,        // ← теперь реально присваивается
    last_focused: Option<HostId>,   // для FocusOut → relatedTarget
}

impl TuiRenderer {
    fn rebuild_focus_chain(&mut self) {
        // DFS по дереву, собрать всё с tab_index >= 0 или интерактивное (button/input/a)
        // отсортировать: сначала positive tab_index (по возрастанию), потом по DOM order
    }

    fn focus_next(&mut self) { /* Tab */ }
    fn focus_prev(&mut self) { /* Shift+Tab */ }

    fn translate_key(&mut self, ke: KeyEvent) {
        match (ke.code, ke.modifiers) {
            (Tab, mods) if mods.is_empty() => self.focus_next(),
            (Tab, mods) if mods.contains(SHIFT) => self.focus_prev(),
            _ => /* dispatch */,
        }
    }
}
```

### 6.4. Дополнительные фичи TUI

- **Text wrapping**: реализовать в paint phase. `WhiteSpace::Normal` → перенос по словам, `Pre` → сохранение whitespace.
- **Border rendering**: рисовать `─│┌┐└┘` для `border: Solid`. Поддержка `BorderRadius` через `╭╮╰╯` для скруглённых углов.
- **Box-shadow**: эмулируется тёмным фоном со сдвигом.
- **Opacity** в TUI: смешивание с фоном (alpha-blending в `to_xcolor`).
- **Cursor**: реально перемещать curse в `<input>` через `crossterm::cursor::MoveTo` + Show.
- **Z-index**: при пересечении layout-rects уважать z-index в paint и hit-test.
- **Tooltip**: показывать `title=` через 500ms hover (overlay).
- **Selection**: реализовать выделение текста мышью в `<input>` и `<textarea>`.
- **Hit-test с учётом clip-стека**: текущий баг (потенциально кликабельные обрезанные дети).
- **256/16-color fallback** для терминалов без truecolor.
- **`KeyKind::Up` события**: включать `KeyboardEnhancementFlags` в crossterm.

---

## 7. Что нужно в `kou-web` (Phase 4 — детальный план)

`kou-web` сейчас полностью пуст. Полная реализация:

### 7.1. Cargo.toml зависимости

```toml
[dependencies]
kou-core     = { workspace = true }
kou-renderer = { workspace = true }
kou-events   = { workspace = true }
kou-style    = { workspace = true }
kou-layout   = { workspace = true }    # для shared layout (опционально на web)
wasm-bindgen = "0.2"
wasm-bindgen-futures = "0.4"
js-sys       = "0.3"
web-sys      = { version = "0.3", features = [
    "Document", "Element", "HtmlElement", "Window", "Event", "EventTarget",
    "MouseEvent", "PointerEvent", "TouchEvent", "KeyboardEvent", "InputEvent",
    "FocusEvent", "WheelEvent", "DragEvent", "ClipboardEvent", "CompositionEvent",
    "AnimationEvent", "TransitionEvent", "ToggleEvent", "SubmitEvent", "FormDataEvent",
    "DataTransfer", "FileList", "File", "Blob",
    "Node", "Text", "Comment", "DocumentFragment", "ShadowRoot",
    "HtmlInputElement", "HtmlSelectElement", "HtmlTextAreaElement",
    "HtmlButtonElement", "HtmlFormElement", "HtmlImageElement", "HtmlVideoElement",
    "HtmlAudioElement", "HtmlMediaElement", "HtmlDialogElement", "HtmlDetailsElement",
    "HtmlAnchorElement", "HtmlScriptElement", "HtmlLinkElement", "HtmlMetaElement",
    "HtmlCanvasElement", "CanvasRenderingContext2d",
    "CssStyleDeclaration", "DomTokenList",
    "ValidityState",
    "IntersectionObserver", "IntersectionObserverEntry", "IntersectionObserverInit",
    "ResizeObserver", "ResizeObserverEntry", "ResizeObserverOptions",
    "MutationObserver", "MutationRecord", "MutationObserverInit",
    "AddEventListenerOptions", "AbortController", "AbortSignal",
    "Performance", "Console",
    "Location", "History",
    "Storage", "Window",
] }
gloo-events = "0.2"          # удобные обёртки для addEventListener+abort
gloo-timers = "0.3"          # для time-slicing
rustc-hash   = { workspace = true }
```

### 7.2. Архитектура `WebRenderer`

```rust
pub struct WebRenderer {
    document: web_sys::Document,
    root: web_sys::Element,
    nodes: FxHashMap<HostId, NodeRecord>,
    next_host_id: u64,

    // Event delegation
    delegated_handlers: FxHashMap<EventKind, Closure<dyn Fn(web_sys::Event)>>,
    event_sender: mpsc::UnboundedSender<DomEvent<HostId>>,
    event_receiver: mpsc::UnboundedReceiver<DomEvent<HostId>>,
    listener_map: FxHashMap<(HostId, EventKind), bool>,   // для bubble check

    abort_controller: web_sys::AbortController,
    converter: WebEventConverter,
}

struct NodeRecord {
    element: web_sys::Node,
    tag: ElementTag,
    namespace: Option<&'static str>,
    parent: Option<HostId>,
    children: Vec<HostId>,
    style_attrs: FxHashMap<&'static str, String>,
    class_list: FxHashSet<String>,
}

impl Renderer for WebRenderer {
    type NodeId = HostId;

    fn apply_mutations(&mut self, muts: &[Mutation<HostId>]) {
        for m in muts {
            match m {
                Mutation::CreateElement { id, tag, namespace } => {
                    let element = match namespace {
                        Some(ns) => self.document.create_element_ns(Some(ns), tag.tag_name())?,
                        None     => self.document.create_element(tag.tag_name())?,
                    };
                    element.set_attribute("data-kou-id", &id.to_string())?;
                    self.nodes.insert(*id, NodeRecord { element: element.into(), ... });
                }
                Mutation::SetAttribute { id, name, value } => {
                    let mode = name.prop_mode();   // см. §2.6
                    let el: &web_sys::Element = ...;
                    match mode {
                        PropMode::Property | PropMode::PropertyVolatile => {
                            self.set_property(el, name, value)?;
                        }
                        _ => {
                            self.set_attribute(el, name, value)?;
                        }
                    }
                }
                Mutation::SetProperty { id, name, value } => { /* всегда property */ }
                Mutation::AddClass { id, name } => { record.element.class_list().add_1(name)?; }
                Mutation::SetStyleProperty { id, name, value } => {
                    let el: &web_sys::HtmlElement = ...;
                    el.style().set_property(name, value)?;
                }
                Mutation::SetInnerHtml { id, html } => {
                    record.element.set_inner_html(html);
                }
                Mutation::AttachListener { id, kind, options } => {
                    self.register_listener(*id, *kind, options);
                }
                /* ... */
            }
        }
    }

    fn focus(&mut self, id: HostId) {
        let el: &web_sys::HtmlElement = ...;
        el.focus()?;
    }

    fn supports_delegation(&self) -> bool { true }
}

impl WebRenderer {
    fn register_listener(&mut self, id: HostId, kind: EventKind, opts: ListenerOptions) {
        if !self.delegated_handlers.contains_key(&kind) {
            // Регистрируем глобальный handler на root
            let closure = Closure::wrap(Box::new(move |e: web_sys::Event| {
                let target = self.walk_event_for_kou_id(&e);
                let kou_event = self.converter.convert(&e, target, kind);
                // Bubble through VDOM via event_sender
                self.event_sender.send(kou_event).ok();
            }) as Box<dyn Fn(_)>);

            let opts = web_sys::AddEventListenerOptions::new();
            opts.set_passive(opts.passive);
            opts.set_capture(opts.capture);
            opts.set_signal(&self.abort_controller.signal());

            self.root.add_event_listener_with_callback_and_add_event_listener_options(
                kind.web_name(), closure.as_ref().unchecked_ref(), &opts,
            )?;

            self.delegated_handlers.insert(kind, closure);
        }
        self.listener_map.insert((id, kind), true);
    }

    fn walk_event_for_kou_id(&self, event: &web_sys::Event) -> Option<HostId> {
        let mut target = event.target()?.dyn_into::<web_sys::Element>().ok()?;
        loop {
            if let Some(id_str) = target.get_attribute("data-kou-id") {
                return id_str.parse().ok();
            }
            target = target.parent_element()?;
        }
    }
}
```

### 7.3. Particular cases на web

- **`<select>` value**: применить через `queueMicrotask` после mount children (см. Leptos PR #4235).
- **`<input type="file">`**: `value` это readonly из JS, нельзя задавать. На read — `FileList` через `Any(Rc<FileList>)`.
- **SVG elements**: `createElementNS(SVG_NS, tag.tag_name())`.
- **Custom elements**: tag с дефисом → `createElement(tag)` без namespace.
- **`dangerously_set_inner_html`**: после `set_inner_html` все children "поглощаются" — это значит, что дальнейшие `AppendChild` для этой ноды должны быть запрещены или повторно сделать `set_inner_html`.
- **Hydration (SSR)**: Phase 7 — не сейчас. Но `Mutation::Hydrate` и `Mutation::Claim` уже определены.

---

## 8. Что нужно в `kou-native` (Phase 6 — обзор)

Без полного развёртывания, ключевые тезисы:

- `winit` для окна + event loop.
- `vello` или `tiny-skia` для GPU/CPU painting.
- `cosmic-text` для text shaping (полноценная типографика — то, чего нет в TUI).
- `accesskit` для accessibility (преобразует ARIA-атрибуты в native screen-reader API).
- `arboard` для clipboard.
- Реализовать `Renderer` trait + `EventConverter` для `winit::WindowEvent`.

---

## 9. Дополнительные крейты

### 9.1. `kou-validation` (новый крейт, опционально)

`ValidityState` + `setCustomValidity` + интеграция с form events. Это позволяет писать typed-валидацию форм:

```rust
let form_state = use_form(|builder| {
    builder
        .field::<String>("email")
            .required()
            .email()
            .max_length(120)
        .field::<i32>("age")
            .required()
            .min(18).max(120)
        .field::<String>("password")
            .required()
            .min_length(8)
            .pattern(r"^(?=.*[A-Z])(?=.*\d).+$")
            .custom(|v| if /* check */ Ok(()) else Err(...))
        .build()
});

form()
    .on_submit(move |e| {
        e.prevent_default();
        if form_state.validate() {
            // отправляем
        }
    })
    .child(form_state.field("email").input().email().build())
    /* ... */
```

### 9.2. `kou-a11y` (новый крейт, опционально)

Утилиты для accessibility:
- `use_focus_trap(scope)` — focus trap для модалок.
- `use_announce(message)` — aria-live announce.
- `use_skip_link(target)` — "skip to content".
- Лучше всего интегрируется с `accesskit` для native.

### 9.3. `kou-router` (запланировано в PLAN.md Фаза 7)

Не меняется, но теперь имеет полный `<a>` тег с `href`/`target`/`download`/`rel` для корректной работы.

---

## 10. Hooks: расширение

Новые DOM-специфичные хуки:

```rust
// === Refs ===
pub fn use_node_ref() -> NodeRef;

// === Observers ===
pub fn use_intersection_observer(node_ref: &NodeRef, opts: IntersectionObserverOptions,
                                  cb: impl Fn(IntersectionEntry) + 'static);
pub fn use_resize_observer(node_ref: &NodeRef, cb: impl Fn(ResizeEntry) + 'static);
pub fn use_mutation_observer(node_ref: &NodeRef, opts: MutationObserverOptions,
                              cb: impl Fn(&[MutationRecord]) + 'static);

// === Bounding rect ===
pub fn use_bounding_rect(node_ref: &NodeRef) -> ReadOnly<Option<Rect>>;

// === Focus ===
pub fn use_focus(node_ref: &NodeRef) -> ReadOnly<bool>;
pub fn use_focus_trap(active: bool);
pub fn use_focus_within(node_ref: &NodeRef) -> ReadOnly<bool>;

// === Media queries (web + native) ===
pub fn use_media_query(query: &str) -> ReadOnly<bool>;

// === Window ===
pub fn use_window_size() -> ReadOnly<(u32, u32)>;
pub fn use_event_listener_on_window(kind: EventKind, cb: impl Fn(&DomEvent<HostId>) + 'static);

// === Clipboard ===
pub fn use_clipboard() -> Clipboard;

// === Form ===
pub fn use_form() -> FormStateBuilder;
pub fn use_validity(node_ref: &NodeRef) -> ReadOnly<ValidityState>;

// === Form-specific ===
pub fn use_controlled_input(initial: impl Into<String>) -> (State<String>, EventHandler);

// === Async (Phase 3+) ===
pub fn use_future<T, F>(future_fn: impl Fn() -> F) -> SuspenseHandle<T> where F: Future<Output = T>;
pub fn use_resource<T, F>(deps: impl Deps, fetcher: impl Fn() -> F) -> Resource<T> where ...;
pub fn use_transition() -> (bool, impl Fn(impl FnOnce()));
pub fn use_deferred_value<T: Clone>(value: T) -> T;

// === Lifecycle ===
pub fn use_on_unmount(cb: impl FnOnce() + 'static);
pub fn use_mounted(cb: impl FnOnce() + 'static);

// === Animation ===
pub fn use_animation_frame(cb: impl Fn(f64) + 'static);    // requestAnimationFrame
pub fn use_interval(ms: u32, cb: impl Fn() + 'static);
pub fn use_timeout(ms: u32, cb: impl FnOnce() + 'static);
```

---

## 11. Маппинг на текущий `PLAN.md` (фазы)

v2.0 **не заменяет** фазы из `PLAN.md`, а **встраивается в них**.

### Фаза 0.5 — Расширение базовых типов (между нынешней 0 и 1)

**Цель:** расширить `ElementTag` / `AttrName` / `AttrValue` / `EventKind` / `Mutation` / `Color` / `Dimension` / `Style` до полного покрытия из §2-3 без реализации в рендерерах. Это пассивные расширения типов, рендерер пока эти варианты может игнорировать.

- [ ] `kou-renderer`: расширить `ElementTag` до ~110 вариантов из §2.1
- [ ] `kou-renderer`: расширить `AttrName` до полного реестра из §2.2 (~150 вариантов + Data/Aria/Custom)
- [ ] `kou-renderer`: добавить `AttrValue::None` и `AttrValue::Any`
- [ ] `kou-renderer`: добавить недостающие `From<i64>/<f64>/<i32>/<u32>/<usize>/<Option<T>>`
- [ ] `kou-renderer`: расширить `Mutation` (Move, SetProperty, CreateElementNS, InnerHtml, classes, batched) + `#[non_exhaustive]`
- [ ] `kou-renderer`: добавить `PropMode` enum
- [ ] `kou-renderer`: добавить `ListenerOptions`
- [ ] `kou-renderer`: добавить SVG namespace константы
- [ ] `kou-events`: расширить `EventKind` до полного набора из §2.7
- [ ] `kou-events`: расширить `DomEvent` enum до полного из §2.8
- [ ] `kou-events`: добавить `EventMeta` с propagation_stopped + default_prevented
- [ ] `kou-events`: расширить `PointerEvent` / `KeyboardEvent` / `FocusEvent` полями
- [ ] `kou-events`: добавить `WheelEvent`, `TouchEvent`, `DragEvent`, `ClipboardEvent`, `CompositionEvent`, `FormEvent`, `AnimationEvent`, `TransitionEvent`, `ToggleEvent`, `MediaEvent`, `CustomEvent`
- [ ] `kou-events`: расширить `Key`/`KeyCode`/`Modifiers`/`MouseButton`
- [ ] `kou-style`: расширить `Dimension` до полного из §3.1
- [ ] `kou-style`: расширить `Color` до полного из §3.2 (HSL/OKLCH/named/from_str)
- [ ] `kou-style`: добавить `Background` enum, `BoxShadow`, `TextShadow`, `BorderEdges`, `BorderRadius`, `Outline`, `Cursor` enum, `Transform*`, `Filter*`, `Transition`, `Animation`, всю typography
- [ ] `kou-style`: расширить `Style` struct до полного из §3.3
- [ ] `kou-style`: добавить builder методы из §3.6
- [ ] `kou-layout`: добавить grid маппинги (`grid_template_*`, `grid_row`, `grid_column`)
- [ ] `kou-layout`: исправить баг `inset == 0.0 → auto`
- [ ] `kou-layout`: добавить раздельные `overflow_x` / `overflow_y`
- [ ] `kou-layout`: добавить `aspect_ratio` маппинг
- [ ] `kou-layout`: добавить `align_self` / `align_content` / `justify_self`
- [ ] **DoD:** `cargo build --workspace` зелёный, `kou-tui` продолжает работать без изменений (он игнорирует новые типы).

### Фаза 1.5 — DOM Core в `kou-core` (между нынешней 1 и 2)

**Цель:** расширить builder API до полного покрытия из §4, добавить ZST-типы элементов, ARIA, controlled inputs, NodeRef.

- [ ] `kou-core::element`: расширить `HostElement` (namespace, style_set, node_ref, inner_html, PropMode в attrs)
- [ ] `kou-core::element`: расширить `Element` enum (Comment, Conditional, Suspense, ErrorBoundary, Portal)
- [ ] `kou-core::builder`: добавить ZST-типы для всех тегов (`DivElementType`, `InputElementType`, ...)
- [ ] `kou-core::builder`: добавить хелперы для всех ~110 тегов из §4.3
- [ ] `kou-core::builder`: добавить глобальные attribute-shortcuts (`.id()`, `.class()`, ...)
- [ ] `kou-core::builder`: добавить ВСЕ `on_*` сокращения для событий
- [ ] `kou-core::builder`: добавить специфичные методы на каждом `InputElementType`, `AElementType`, и т.д.
- [ ] `kou-core::builder`: добавить `AriaAttributes` trait + blanket impl
- [ ] `kou-core::builder`: добавить `Role` enum
- [ ] `kou-core::builder`: добавить `NodeRef`, `use_node_ref` хук
- [ ] `kou-core::builder`: добавить `fragment()`, `comment()`, `portal()` helpers
- [ ] `kou-core::builder`: добавить `value()`/`checked()` с `PropMode::PropertyVolatile`
- [ ] `kou-core::builder`: добавить `default_value()`/`default_checked()` с `PropMode::Attribute`
- [ ] `kou-core::builder`: добавить `bind_value()`/`bind_checked()` для удобной двусторонней связи
- [ ] `kou-core::builder`: добавить `dangerously_set_inner_html()`
- [ ] `kou-hooks`: добавить `use_node_ref`, `use_bounding_rect`, `use_focus`, `use_window_size`, `use_media_query`, `use_event_listener_on_window`, `use_controlled_input`
- [ ] `kou::prelude`: расширить экспортами всех новых тегов и хелперов
- [ ] **DoD:** запускается `examples/form` — полный todo с `<input>` controlled, ARIA-меткой, на submit form prevent_default; на TUI кнопка с aria-pressed; пример с `<table>` многоколоночный.

### Фаза 2.5 — TUI DOM-coverage (расширение нынешней Фазы 2)

**Цель:** заставить `kou-tui` реально использовать tag/attrs/style, добавить focus management, text wrapping, border rendering.

- [ ] `kou-tui`: использовать `tag` в `draw_node` (специальная отрисовка для Button/Input/A/Hr/H1-H6/Pre/Img/Table)
- [ ] `kou-tui`: использовать `attrs` (Disabled блокирует события, Hidden пропускается, Title — tooltip)
- [ ] `kou-tui`: реализовать focus management (focusable chain, Tab/Shift+Tab navigation)
- [ ] `kou-tui`: реализовать рисование border (Solid/Dotted/Dashed/Double) + BorderRadius
- [ ] `kou-tui`: реализовать opacity (alpha blending)
- [ ] `kou-tui`: реализовать z-index в paint и hit-test
- [ ] `kou-tui`: реализовать text wrapping (WhiteSpace::Normal)
- [ ] `kou-tui`: реализовать text-align (Left/Right/Center/Justify)
- [ ] `kou-tui`: реализовать input cursor + selection
- [ ] `kou-tui`: реализовать synthesis событий — DblClick, ContextMenu, Wheel (отдельно от Scroll), KeyUp (с KeyboardEnhancementFlags)
- [ ] `kou-tui`: добавить 256/16-color fallback для terminal-detection
- [ ] `kou-tui`: убрать `#[allow(dead_code)]` с `tag`
- [ ] `kou-tui`: исправить hit-test с учётом clip-стека
- [ ] `kou-tui`: добавить tooltip (через title hover 500ms)
- [ ] `kou-tui`: реализовать TUI EventConverter
- [ ] `kou-tui`: реализовать `Renderer::focus()`, `bounding_rect()`, `scroll_to()`, `set_selection_range()`
- [ ] **DoD:** todo с keyboard navigation работает (Tab между inputs, Enter submits, Esc cancels). Чекбокс через `<input type="checkbox">` с галочкой. Button с border, Hover-effect через `:hover`.

### Фаза 4.5 — Web renderer полная реализация (расширение нынешней Фазы 4)

**Цель:** заставить `kou-web` реально работать, не пустая заглушка.

- [ ] `kou-web`: добавить все зависимости из §7.1
- [ ] `kou-web`: реализовать `WebRenderer` struct
- [ ] `kou-web`: реализовать `apply_mutations` для всех вариантов `Mutation`
- [ ] `kou-web`: реализовать event delegation (один root-handler)
- [ ] `kou-web`: реализовать `walk_event_for_kou_id`
- [ ] `kou-web`: реализовать `WebEventConverter`
- [ ] `kou-web`: реализовать всё property vs attribute через `PropMode`
- [ ] `kou-web`: реализовать SVG namespace через `createElementNS`
- [ ] `kou-web`: реализовать `set_property` (через `Reflect::set` или typed cast)
- [ ] `kou-web`: реализовать `dangerously_set_inner_html`
- [ ] `kou-web`: специальный case для `<select>` value через queueMicrotask
- [ ] `kou-web`: реализовать ListenerOptions (passive/once/capture) через `AddEventListenerOptions`
- [ ] `kou-web`: AbortController + signal для cleanup на unmount
- [ ] `kou-web`: реализовать `focus`, `bounding_rect`, `scroll_to`, `set_selection_range`, pointer capture
- [ ] `kou-web`: реализовать `validity_state` + `set_custom_validity`
- [ ] `kou-web`: реализовать ObserverHooks (IntersectionObserver / ResizeObserver / MutationObserver)
- [ ] `kou-web`: реализовать `use_media_query` через `window.matchMedia`
- [ ] **DoD:** `counter` и `todo` собираются в wasm, работают в браузере с такой же логикой. Form-пример показывает корректную работу controlled input (нельзя печатать поверх state).

### Фаза 5.5 — RSX macro (расширение нынешней Фазы 5)

**Цель:** макрос `rsx!` должен покрывать всё расширенное API (volatile, prop:, attr:, class:, style:, bind:, ARIA, события, fragments).

- [ ] `kou-macro`: парсер RSX с поддержкой:
  - стандартного синтаксиса элементов `div { ... }`
  - атрибутов `class: "foo"`, `value: state`, `disabled: true`
  - explicit prop/attr: `prop:value: x`, `attr:foo: "y"`
  - class toggles: `class:active: signal`, `class:("custom-{i}", true)`
  - style props: `style:left: format!("{}px", x)`
  - events: `onclick: |e| ...`
  - bind: `bind:value: signal`, `bind:checked: signal`
  - ARIA: `aria_label: "..."`, `role: Role::Button`
  - children: text literal, `{expr}`, `for x in iter { ... }`, `if cond { ... } else { ... }`
  - Component invocations: `MyComponent { prop: x }`
  - Fragments: `Fragment { ... }`
  - Custom elements: `"my-element" { ... }` или через `custom()`
- [ ] `#[component]` атрибутный макрос для функций
- [ ] Templates (статика + dynamic_nodes по аналогии с Dioxus subtree memoization)

---

## 12. Чек-лист "что точно нельзя упустить"

Финальный sanity check для plan-2.0:

1. **Void elements** — никаких `.children()` на них в типизированном API.
2. **Boolean attribute serialization** — `false ⇒ skip`, не `="false"`.
3. **Property vs attribute** — runtime `PropMode` + explicit `prop:`/`attr:`.
4. **Controlled inputs** — `value`/`checked`/`selected` через property + volatile.
5. **SVG namespace** — `createElementNS` обязательно.
6. **MathML namespace** — опционально, можно отложить.
7. **Custom attrs (data-*, aria-*)** — escape hatch с типизированным сокращением.
8. **Event delegation** — один global handler через `data-kou-id`.
9. **Passive listeners** — для `wheel`/`touchmove`/`scroll`.
10. **AbortSignal** в `addEventListener` для cleanup.
11. **Pointer capture** — отдельные методы на `Renderer`.
12. **CSS custom properties (`--*`)** — поддержка через `style_var`.
13. **Все 22 типа `<input>`** — через единый `InputElementType` с runtime `type` атрибутом + хелперы (`text()`, `email()`, ...).
14. **Все 27 boolean attrs** — в `AttrName::is_boolean()`.
15. **InputEvent.inputType** — для richtext / contenteditable.
16. **Composition events** — для IME (китайский/японский/корейский).
17. **Touch events** — для мобилок.
18. **`prevent_default`/`stop_propagation`** — на каждом event-payload.
19. **`current_target` ≠ `target`** — оба должны быть доступны.
20. **Cursor enum** — без него UX страдает.
21. **NodeRef** — без него нет интеграции с императивным API (focus, scroll, dialog.showModal).
22. **`text_align`, `line_height`, `font_family`** — критичный typography minimum.
23. **`opacity` / `visibility` / `z_index`** — минимальный visual stack.
24. **Form events (Submit/Reset/Invalid)** — для форм.
25. **Constraint validation API** — `setCustomValidity`, `ValidityState`.
26. **MoveChild mutation** — без него keyed diff неэффективен.
27. **`#[non_exhaustive]` на `Mutation`** — для будущей расширяемости.
28. **ARIA `Role` enum + states** — для a11y.

---

## 13. Что МОЖНО отложить (не Фаза 1.5)

- MathML namespace (редкое использование).
- Microdata (`itemprop`/`itemscope`/`itemtype`).
- Pointer Lock / Fullscreen / Screen Capture (отдельные browser API).
- WebRTC / WebSocket / Worker events — это runtime API, не "UI".
- Часть deprecated событий: `keypress`, `DOMNodeInserted`, etc.
- View Transitions API.
- Anchor positioning CSS (Baseline 2024, новое).
- Scroll-driven animations.
- Relative color syntax (CSS L4 новое).
- Container queries (можно после grid).
- Web Animations API через JS (только декларативные через CSS).
- Shadow DOM на уровне фреймворка (slot есть, но slot-based composition — позже).
- HMR (hot module reload).

---

## 14. Архитектурное правило (дополнение к разделу 9 PLAN.md)

К имеющимся 7 правилам добавляются:

8. **Property vs Attribute — никогда не "автоматически".** Любая ситуация, где значение пользователя может разойтись с VDOM (controlled input), требует **явно** volatile-property.
9. **Caller никогда не должен помнить namespace.** `svg()` сам ставит namespace, `div()` — нет. Фреймворк решает.
10. **Boolean attrs сериализуются однозначно.** Сериализатор знает `AttrName::is_boolean()` и при `false` всегда делает `removeAttribute`. Никогда не пишет `="false"`.
11. **Volatile = override каждый render.** Это компромисс между корректностью controlled inputs и стоимостью diff. Документированно как inevitable cost.
12. **Один path для каждой операции.** Не должно быть двух способов поставить `value` (через `attr:value` и через `value=...`), которые ведут к разному результату. По умолчанию — property; explicit `attr:value` — attribute.
13. **Event delegation — opt-out, не opt-in.** Все bubble-события идут через root по умолчанию. Non-bubble (`focus`, `blur`, `mouseenter`/`mouseleave`, медиа) — на элементе.
14. **Прямого `web_sys`/`crossterm`/`winit` в публичном API нет.** Pользователь видит только типы из `kou-events` / `kou-renderer`.

---

## 15. Глоссарий — новые термины v2.0

| Термин | Значение |
|---|---|
| **PropMode** | Маркер: атрибут vs property, опционально volatile |
| **Volatile** | Атрибут, переписываемый при каждом render (для controlled inputs) |
| **NodeRef** | Хук-handle, дающий доступ к host_id после mount (для focus, scroll, ...) |
| **EventConverter** | Renderer-agnostic trait, превращающий нативное событие платформы в `DomEvent` |
| **Event delegation** | Один глобальный handler на root, диспетчирующий по `data-kou-id` |
| **AttributeValue::None** | Спец-значение, означающее `RemoveAttribute` |
| **AttributeValue::Any** | Escape-hatch для произвольных типов (FileList, JsValue) |
| **Namespace** | URI (`http://www.w3.org/2000/svg`), отличающий HTML/SVG/MathML |
| **ZST-element type** | `struct DivElementType;` — даёт scope для методов-атрибутов |
| **bind:value** | Сахар для controlled input: `value` + `on_input` за один вызов |
| **dangerously_set_inner_html** | Прямая установка `innerHTML` (XSS-risk без санитизации) |
| **`MoveChild`** | Атомарный перенос child без Remove+Insert (для keyed diff) |
| **`StyleSet`** | Группировка нескольких Style по state (`:hover`/`:focus`/...) |
| **Boolean attribute** | HTML attr, где значение = присутствие/отсутствие (27 шт. по WHATWG) |

---

## 16. Финальное резюме v2.0

Цифры до/после:

| Метрика | Сейчас | После Фазы 0.5 | После Фазы 1.5 | После Фазы 4.5 |
|---|---|---|---|---|
| ElementTag вариантов | 7 | ~110 | ~110 | ~110 |
| AttrName вариантов | 8 | ~150 | ~150 | ~150 |
| AttrValue variants | 4 | 6 (+None, +Any) | 6 | 6 |
| Mutation variants | 12 | ~22 | ~22 | ~22 |
| EventKind вариантов | 12 | ~70 | ~70 | ~70 |
| DomEvent variants | 6 | ~22 | ~22 | ~22 |
| Style полей | ~14 | ~80+ | ~80+ | ~80+ |
| Dimension variants | 3 | 14+ | 14+ | 14+ |
| Builder тег-хелперов | 5 | 5 (без изменений в Ф.0.5) | ~110 | ~110 |
| `on_*` методов | 3 | 3 | ~50 | ~50 |
| ARIA support | Через Other | Через Other | Полный Role+states | Полный |
| Controlled inputs | ❌ | ❌ (типы готовы) | ✅ (TUI) | ✅ (TUI+Web) |
| Web renderer | 1 строка | 1 строка | 1 строка | Полный |
| Native renderer | 1 строка | 1 строка | 1 строка | (Phase 6) |

**Бottom line:** план v2.0 закрывает все основные пропуски в покрытии DOM, делая kou-code не "MVP с 7 тегами", а полноценным React-аналогом по объёму API. Реализация бьётся на фазы, каждая фаза имеет чёткое DoD. Архитектурно ничего из PLAN.md не ломается, всё — аддитивные расширения.
