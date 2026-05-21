# DOM / HTML5 / CSS — полная спецификация для типизированной модели kou-web

> Исследование выполнено через Exa MCP (web_search_exa + web_fetch_exa).
> Источники: MDN, WHATWG HTML Living Standard, W3C (UI Events, Pointer Events,
> CSS Color L4, CSS Transforms, Resize Observer, Intersection Observer, Input
> Events L2, Clipboard, Drag & Drop), HTML Spec dev edition, ARIA 1.3 WD,
> исходники Dioxus (`dioxus-html`), Leptos (`tachys`), Sycamore, Yew.
>
> Цель: дать полный набор данных (теги, атрибуты, CSS-свойства, единицы,
> события, подходы конкурирующих фреймворков) для проектирования типизированной
> модели элементов/атрибутов/стилей и подсистемы событий в kou-web.

---

## 0. Краткое резюме принципов проектирования

Из исследования выводятся следующие архитектурные принципы (применять как
инварианты в plan-2.0):

1. **Каждый элемент — отдельный тип (ZST-структура)**, как в Dioxus
   (`struct div;`) или Leptos (`HtmlElement<E, At, Ch>`).
2. **Атрибуты — методы / поля на типе элемента**, не строки. Это даёт IDE
   автокомплит и проверку типов на этапе компиляции.
3. **Глобальные атрибуты — отдельный trait** (`GlobalAttributesExtension` у
   Dioxus, `GlobalAttr` у Leptos), который через blanket-impl применяется ко
   всем элементам.
4. **Boolean-атрибуты ≠ "true"/"false" в HTML.** В HTML отсутствие = false,
   присутствие = true. В Rust API — `bool`, но при сериализации
   `false → удалить атрибут`. См. §2.2.
5. **Property ≠ Attribute.** `input.value` (property) и атрибут `value`
   ведут себя разно (см. §2.5). В типизированной модели нужно различать как
   минимум два namespace’а:
   - `attr:foo` — `setAttribute("foo", ...)`
   - `prop:foo` — `element.foo = ...`
6. **Controlled vs uncontrolled inputs.** Для соответствия React-семантике
   `value` на `<input>` должен синхронизироваться через property после
   гидратации (см. §6 — Dioxus и Leptos оба используют свойства, не атрибуты,
   для текущего значения).
7. **Events — типизированные дескрипторы** (Leptos: `EventDescriptor`,
   Dioxus: trait-based события через `EventData`). Каждое событие знает свой
   `EventType` (то, что приходит в обработчик).
8. **CSS — typed builder + escape hatch.** Любой framework должен
   поддерживать как типизированные свойства, так и raw string на случай
   неподдерживаемых пропсов.
9. **Namespace-aware DOM-creation.** SVG / MathML требуют
   `createElementNS` с разными URI (см. §7). Один namespace для всего —
   баг (как у Angular #55608).
10. **Расширяемость для custom-elements / web-components.** Yew, Dioxus,
    Sycamore все позволяют использовать `my-custom-element` / `@{name}`.

---

## 1. HTML5 теги — полный категоризированный реестр

Источники: WHATWG HTML Living Standard, MDN content categories,
`html.spec.whatwg.org/dev/`, ARIA implicit roles.

### 1.1. Категории по WHATWG content model

WHATWG определяет 7 основных категорий + дополнительные:

- **Metadata content** — `base`, `link`, `meta`, `noscript`, `script`, `style`,
  `template`, `title`.
- **Flow content** — практически всё, что валидно внутри `<body>` (см. ниже).
- **Sectioning content** — `article`, `aside`, `nav`, `section`.
- **Heading content** — `h1`-`h6`, `hgroup`.
- **Phrasing content** — текст и inline-разметка.
- **Embedded content** — `audio`, `canvas`, `embed`, `iframe`, `img`,
  `MathML math`, `object`, `picture`, `SVG svg`, `video`.
- **Interactive content** — `button`, `details`, `embed`, `iframe`, `label`,
  `select`, `textarea` (+ условно: `a[href]`, `audio[controls]`,
  `img[usemap]`, `input` if type≠hidden, `video[controls]`).
- **Palpable content** — содержит "видимое" наполнение.
- **Form-associated** / **Listed** / **Submittable** / **Resettable** /
  **Labelable** — отдельные оси формоориентированных элементов.
- **Script-supporting** — `script`, `template`.

В типизированной модели kou-web категории можно представить как
**marker-trait’ы** (`FlowContent`, `PhrasingContent`, `Interactive`,
`FormAssociated`, …). Это даёт compile-time валидацию children через
блок `where Child: PhrasingContent` (Dioxus сейчас этого не делает,
делая только attribute-валидацию).

### 1.2. Полный реестр элементов

#### 1.2.1. Document root + metadata (`<head>`)

- `html` — корень документа. Атрибуты: `lang`, `dir`, `xmlns`,
  `manifest` (deprecated).
- `head`
- `title`
- `base` — `href`, `target`. Void-элемент.
- `link` — `href`, `rel`, `hreflang`, `media`, `type`, `sizes`, `crossorigin`,
  `integrity`, `referrerpolicy`, `as`, `disabled`, `imagesrcset`,
  `imagesizes`, `fetchpriority`. Void.
- `meta` — `name`, `content`, `charset`, `http-equiv`, `media`. Void.
- `style` — `media`, `nonce`, `type`, `blocking`, `title`.
- `noscript`
- `script` — `src`, `type`, `async`, `defer`, `crossorigin`, `nonce`,
  `integrity`, `referrerpolicy`, `nomodule`, `blocking`, `fetchpriority`.
- `template` — `shadowrootmode`, `shadowrootdelegatesfocus`,
  `shadowrootclonable`, `shadowrootserializable`.

#### 1.2.2. Sectioning root + sections (`<body>` и др.)

- `body` — onload-style event handlers (`onload`, `onunload`, `onpopstate`,
  `onhashchange`, `onmessage`, `onerror`, …).
- `header`
- `footer`
- `nav`
- `main`
- `section`
- `article`
- `aside`
- `address`
- `search` — новый (Baseline 2024).
- `hgroup`

#### 1.2.3. Headings

- `h1`, `h2`, `h3`, `h4`, `h5`, `h6`.

#### 1.2.4. Group / Block text content

- `p`, `div`, `span` (inline), `blockquote` (`cite`), `pre`, `hr` (void),
  `ol` (`reversed`, `start`, `type`), `ul`, `li` (`value` — внутри `ol`),
  `menu`, `dl`, `dt`, `dd`, `figure`, `figcaption`.

#### 1.2.5. Inline phrasing content

- `a` — `href`, `target`, `rel`, `download`, `hreflang`, `type`,
  `referrerpolicy`, `ping`.
- `abbr`, `b`, `bdi`, `bdo` (`dir` — обязателен), `br` (void), `cite`, `code`,
  `data` (`value`), `dfn`, `em`, `i`, `kbd`, `mark`, `q` (`cite`), `ruby`,
  `rt`, `rp`, `s`, `samp`, `small`, `strong`, `sub`, `sup`,
  `time` (`datetime`), `u`, `var`, `wbr` (void).

#### 1.2.6. Edit semantic

- `ins`, `del` — оба с `cite`, `datetime`.

#### 1.2.7. Images, embedded & media

- `img` (void) — `src`, `alt`, `srcset`, `sizes`, `width`, `height`,
  `loading` (`lazy`/`eager`), `decoding` (`sync`/`async`/`auto`),
  `crossorigin`, `referrerpolicy`, `fetchpriority`, `ismap`, `usemap`.
- `picture`
- `source` (void внутри `picture`/`audio`/`video`) — `srcset`, `sizes`,
  `media`, `type`, `src`, `width`, `height`.
- `audio` — `src`, `controls`, `autoplay`, `loop`, `muted`, `preload`
  (`none`/`metadata`/`auto`), `crossorigin`, `controlslist`,
  `disableremoteplayback`.
- `video` — всё то же + `poster`, `width`, `height`, `playsinline`,
  `disablepictureinpicture`.
- `track` (void) — `src`, `kind` (`subtitles`/`captions`/`descriptions`/
  `chapters`/`metadata`), `srclang`, `label`, `default`.
- `map` (`name`)
- `area` (void) — `alt`, `coords`, `download`, `href`, `ping`,
  `referrerpolicy`, `rel`, `shape` (`rect`/`circle`/`poly`/`default`),
  `target`.
- `canvas` — `width`, `height`.
- `iframe` — `src`, `srcdoc`, `name`, `sandbox`, `allow`, `allowfullscreen`,
  `width`, `height`, `referrerpolicy`, `loading`.
- `embed` (void) — `src`, `type`, `width`, `height`.
- `object` — `data`, `type`, `name`, `usemap`, `form`, `width`, `height`.
- `svg` (SVG namespace).
- `math` (MathML namespace).

#### 1.2.8. Tables

- `table`
- `caption`
- `colgroup` — `span`.
- `col` (void) — `span`.
- `thead`, `tbody`, `tfoot`.
- `tr`
- `td` — `colspan`, `rowspan`, `headers`.
- `th` — `colspan`, `rowspan`, `headers`, `scope` (`row`/`col`/`rowgroup`/
  `colgroup`/`auto`), `abbr`.

#### 1.2.9. Forms (особый case — см. §2.4)

- `form` — `action`, `method` (`get`/`post`/`dialog`), `enctype`
  (`application/x-www-form-urlencoded`/`multipart/form-data`/`text/plain`),
  `name`, `target`, `accept-charset`, `autocomplete`, `novalidate`, `rel`.
- `label` — `for`.
- `input` — см. §2.3 (огромная таблица).
- `button` — `type` (`submit`/`reset`/`button`), `name`, `value`,
  `disabled`, `autofocus`, `form`, `formaction`, `formenctype`,
  `formmethod`, `formnovalidate`, `formtarget`, `popovertarget`,
  `popovertargetaction`.
- `select` — `name`, `disabled`, `multiple`, `required`, `size`,
  `autocomplete`, `autofocus`, `form`.
- `optgroup` — `label`, `disabled`.
- `option` — `value`, `label`, `selected`, `disabled`.
- `textarea` — `name`, `rows`, `cols`, `wrap` (`hard`/`soft`/`off`),
  `placeholder`, `maxlength`, `minlength`, `required`, `disabled`,
  `readonly`, `autofocus`, `autocomplete`, `dirname`, `form`,
  `inputmode`, `enterkeyhint`, `spellcheck`.
- `fieldset` — `disabled`, `form`, `name`.
- `legend`
- `datalist`
- `output` — `for`, `name`, `form`.
- `progress` — `value`, `max`.
- `meter` — `value`, `min`, `max`, `low`, `high`, `optimum`, `form`.

#### 1.2.10. Interactive elements

- `details` — `open`, `name` (для эксклюзивных групп).
- `summary`
- `dialog` — `open`, `tabindex` (по умолчанию -1).

#### 1.2.11. Web Components

- `slot` — `name`.
- `template` — `shadowrootmode`, … (см. §1.2.1).

#### 1.2.12. Obsolete / deprecated (НЕ включать в типизированный API)

`acronym`, `applet`, `basefont`, `bgsound`, `big`, `blink`, `center`,
`content` (старый), `dir`, `font`, `frame`, `frameset`, `image`,
`keygen`, `marquee`, `menuitem`, `nobr`, `noembed`, `noframes`,
`param`, `plaintext`, `rb`, `rtc`, `shadow`, `spacer`, `strike`,
`tt`, `xmp`. **Игнорировать.**

### 1.3. Void-элементы (не имеют детей и закрывающего тега)

Критично для генерации HTML и для проектирования API:
`area`, `base`, `br`, `col`, `embed`, `hr`, `img`, `input`, `link`,
`meta`, `source`, `track`, `wbr`.

В типизированной модели у этих элементов **не должно быть `.children()`**.

### 1.4. Особые элементы с уникальной content-model

- `option` внутри `select` — только текст или `<div>`.
- `optgroup` — только `option` (+ disabled).
- `colgroup` — только `col`, если нет `span`.
- `details` — первый ребёнок должен быть `summary`.
- `picture` — `<source>`+, затем `<img>`.
- `ruby` — текст, `rt`, `rp`.

---

## 2. Атрибуты

### 2.1. Глобальные атрибуты (применимы ко всем элементам)

Источник: MDN Global attributes + HTML Living Standard 3.2.6.

**Core (стандарт):**

- `accesskey` (space-separated chars)
- `autocapitalize` — `off|none|on|sentences|words|characters`
- `autocorrect` — `on|off` (новый, Baseline 2024)
- `autofocus` (boolean)
- `class` (space-separated tokens)
- `contenteditable` — enumerated: `true|false|plaintext-only|inherit` (по
  умолчанию `inherit`)
- `data-*` — кастомные (см. §2.6)
- `dir` — `ltr|rtl|auto`
- `draggable` — `true|false` (НЕ boolean attribute! значения обязательны)
- `enterkeyhint` — `enter|done|go|next|previous|search|send`
- `exportparts`, `part` (Shadow DOM)
- `hidden` — enumerated: `hidden|until-found|""` (в HTML — фактически boolean
  с одним enum-расширением)
- `id`
- `inert` (boolean)
- `inputmode` — `none|text|tel|url|email|numeric|decimal|search`
- `is` — для customised built-ins
- `itemid`, `itemprop`, `itemref`, `itemscope` (boolean), `itemtype` —
  Microdata
- `lang` (BCP47)
- `nonce` — CSP
- `popover` — `auto|manual|hint`
- `slot`
- `spellcheck` — `true|false|""`
- `style` — inline CSS
- `tabindex` — integer
- `title`
- `translate` — `yes|no|""`
- `virtualkeyboardpolicy` — `auto|manual`
- `writingsuggestions` — `true|false|""`

**Event-handler attributes (глобальные `on*`):**

`onabort`, `onauxclick`, `onbeforeinput`, `onbeforematch`,
`onbeforetoggle`, `onblur`, `oncancel`, `oncanplay`, `oncanplaythrough`,
`onchange`, `onclick`, `onclose`, `oncontentvisibilityautostatechange`,
`oncontextlost`, `oncontextmenu`, `oncontextrestored`, `oncopy`,
`oncuechange`, `oncut`, `ondblclick`, `ondrag`, `ondragend`,
`ondragenter`, `ondragleave`, `ondragover`, `ondragstart`, `ondrop`,
`ondurationchange`, `onemptied`, `onended`, `onerror`, `onfocus`,
`onformdata`, `oninput`, `oninvalid`, `onkeydown`, `onkeypress`,
`onkeyup`, `onload`, `onloadeddata`, `onloadedmetadata`, `onloadstart`,
`onmousedown`, `onmouseenter`, `onmouseleave`, `onmousemove`,
`onmouseout`, `onmouseover`, `onmouseup`, `onpaste`, `onpause`, `onplay`,
`onplaying`, `onprogress`, `onratechange`, `onreset`, `onresize`,
`onscroll`, `onscrollend`, `onsecuritypolicyviolation`, `onseeked`,
`onseeking`, `onselect`, `onslotchange`, `onstalled`, `onsubmit`,
`onsuspend`, `ontimeupdate`, `ontoggle`, `onvolumechange`, `onwaiting`,
`onwheel`, + `onanimation*`, `ontransition*`, `onpointer*`, `ontouch*`,
`ongotpointercapture`, `onlostpointercapture`.

### 2.2. Boolean-атрибуты (27 шт. по WHATWG)

В HTML присутствие = `true`, отсутствие = `false`. Значения `"true"`/
`"false"` **запрещены** (и `"false"` будет проинтерпретирован как `true`).

Полный список (источник: spec.whatwg.org#attributes-3, jens meiert):

`allowfullscreen`, `async`, `autofocus`, `autoplay`, `checked`,
`controls`, `default`, `defer`, `disabled`, `formnovalidate`, `inert`,
`ismap`, `itemscope`, `loop`, `multiple`, `muted`, `nomodule`,
`novalidate`, `open`, `playsinline`, `readonly`, `required`, `reversed`,
`selected`, `shadowrootclonable`, `shadowrootdelegatesfocus`,
`shadowrootserializable`.

**Важно:** `hidden`, `contenteditable`, `draggable`, `spellcheck`,
`translate` — **enumerated**, НЕ boolean. Например, `draggable="false"`
ставит реальный `false` (в отличие от `disabled="false"`, который
эквивалентен `disabled=true`).

В Rust API → принимать `bool`, на этапе сериализации: `false ⇒ не
выводить атрибут вообще`. Это критично — нельзя писать `disabled="false"`.

### 2.3. Атрибуты `<input>` по типам

Источник: MDN / WHATWG. Сначала — все значения `type`:

**Все 22 значения `type`:**

`button`, `checkbox`, `color`, `date`, `datetime-local`, `email`, `file`,
`hidden`, `image`, `month`, `number`, `password`, `radio`, `range`,
`reset`, `search`, `submit`, `tel`, `text` (default), `time`, `url`,
`week`.

**Матрица атрибутов (по MDN, упрощённая):**

| Атрибут | Применим к |
|---|---|
| `accept` | `file` |
| `alpha` | `color` (новый) |
| `alt` | `image` |
| `autocapitalize` | все кроме `url`, `email`, `password` |
| `autocomplete` | все кроме `checkbox`, `radio`, кнопочные |
| `capture` | `file` |
| `checked` | `checkbox`, `radio` |
| `colorspace` | `color` |
| `dirname` | `text`, `search`, `submit`, `reset`, кнопочные |
| `disabled` | все |
| `form` | все |
| `formaction`, `formenctype`, `formmethod`, `formnovalidate`, `formtarget` | `submit`, `image` |
| `height` / `width` | `image` |
| `list` | все кроме `hidden`, `password`, `checkbox`, `radio`, кнопочные |
| `max`, `min`, `step` | `date`, `month`, `week`, `time`, `datetime-local`, `number`, `range` |
| `maxlength`, `minlength`, `pattern` | `text`, `search`, `url`, `tel`, `email`, `password` |
| `multiple` | `email`, `file` |
| `name` | все |
| `placeholder` | `text`, `search`, `url`, `tel`, `email`, `password`, `number` |
| `popovertarget`, `popovertargetaction` | `button` (input button) |
| `readonly` | все кроме `hidden`, `range`, `color`, `checkbox`, `radio`, кнопочные |
| `required` | все кроме `hidden`, `range`, `color`, кнопочные |
| `size` | `text`, `search`, `tel`, `url`, `email`, `password` |
| `src` | `image` |
| `switch` (новый) | `checkbox` |
| `type` | все |
| `value` | все кроме `image` (но **`defaultValue` ≠ `value`**, см. §2.5) |

**Замечание:** в типизированной модели лучше представить `<input>` не
одним типом со всеми атрибутами, а семейством типов
`InputText`, `InputCheckbox`, `InputNumber`, … с правильным
подмножеством атрибутов (typestate pattern). Это даст compile-time
ошибку для `<input type="checkbox" maxlength="5">`.

Альтернатива: единый тип + runtime-валидация (так делают Dioxus, Leptos,
Yew — все они используют один `input`-тип со всеми атрибутами).

### 2.4. Атрибуты ключевых элементов

- **`<a>`**: `href`, `target` (`_self`/`_blank`/`_parent`/`_top`/named),
  `rel`, `download`, `hreflang`, `type`, `referrerpolicy`, `ping`.
- **`<img>`**: см. §1.2.7. `srcset` — список вариантов "url + 2x|wd". `sizes` —
  media-условия.
- **`<form>`**: `action`, `method`, `enctype`, `novalidate`, `target`,
  `name`, `autocomplete`, `accept-charset`, `rel`.
- **`<button>`**: `type` (`submit` default), `name`, `value`, `form`,
  `formaction`, `formmethod`, `formenctype`, `formtarget`,
  `formnovalidate`, `disabled`, `autofocus`, `popovertarget`,
  `popovertargetaction`.
- **`<video>` / `<audio>`**: см. §1.2.7. `preload` enumerated, остальные
  bool.
- **`<table>`/`<td>`/`<th>`**: `colspan` (int ≥1), `rowspan` (int ≥0),
  `headers` (ID-refs), `scope` enumerated (только на `<th>`).

### 2.5. Property vs Attribute (КРИТИЧЕСКИ ВАЖНО)

Источник: jakearchibald.com 2024, MDN reflected attributes,
javascript.info/dom-attributes-and-properties.

**Атрибут** — то, что в HTML и в `getAttribute()`/`setAttribute()`.
**Property** — поле в JS на DOM-узле (`element.foo`).

Большинство атрибутов **отражаются** (reflected): чтение/запись property
синхронизируется с атрибутом. Но есть исключения:

1. **`input.value` ≠ атрибут `value`.** Атрибут = **initial / default
   value**. Property = текущее. `input.defaultValue` отражает атрибут.
2. **`input.checked` ≠ атрибут `checked`.** Атрибут = default. Property =
   текущее состояние. React (issue #24439) специально обновляет только
   property — это правильно.
3. **`input.indeterminate`** существует только как property (нет атрибута).
4. **`a.href` (property)** — всегда абсолютный URL, **`getAttribute('href')`**
   — то, что в HTML.
5. **`textContent`, `innerHTML`, `innerText`** — property, не атрибуты.
6. **ARIA element refs** (`aria-labelledby`) — отражение через
   `ariaLabelledByElements` (массив элементов).
7. **`style`** — property это `CSSStyleDeclaration`, не строка.
8. **`type` для `<input>`** — limited reflection: невалидные значения
   property возвращает в canonical (`text`).

**Следствие для kou-web API:**

API должен явно различать минимум три способа установки:

- `attr:foo="bar"` → `setAttribute`.
- `prop:foo={x}` → `el.foo = x`.
- `key={value}` (default) — фреймворк должен сам решить: для большинства
  атрибутов = attribute, но для известного списка (`value`, `checked`,
  `selected`, `indeterminate`, `innerHTML`, `volume`, `muted`,
  `currentTime`, …) = property.

Как делают другие:
- **Lit**: `<input type=… .value=…>` — `.` prefix = property.
- **Leptos**: `value=…` → attribute, `prop:value=…` → property.
- **Dioxus**: похоже на Leptos.
- **Sycamore**: то же — `prop:indeterminate=true`.
- **React**: автомагически. `value`, `checked`, `selected`, `defaultValue`,
  `defaultChecked` обрабатываются специально.

### 2.6. `data-*` атрибуты

- Любые `data-*` валидны.
- В JS доступны через `element.dataset.fooBar` (kebab → camel).
- В типизированном API: либо `data:foo="bar"` через стрингифицированный
  префикс, либо raw attribute API.
- Dioxus: `"data-id": "123"` (raw string).
- Leptos / Yew: то же самое (raw string keys).

### 2.7. ARIA атрибуты

Источник: MDN ARIA reference, ARIA 1.3 WD.

**Глобальные ARIA states/properties (применимы всегда):**

`aria-atomic`, `aria-braillelabel`, `aria-brailleroledescription`,
`aria-busy`, `aria-controls`, `aria-current`, `aria-describedby`,
`aria-description`, `aria-details`, `aria-dropeffect`,
`aria-errormessage`, `aria-flowto`, `aria-grabbed`, `aria-haspopup`,
`aria-hidden`, `aria-invalid`, `aria-keyshortcuts`, `aria-label`,
`aria-labelledby`, `aria-live`, `aria-owns`, `aria-relevant`,
`aria-roledescription`.

**Widget attributes:**

`aria-autocomplete`, `aria-checked`, `aria-disabled`, `aria-expanded`,
`aria-haspopup`, `aria-hidden`, `aria-invalid`, `aria-label`,
`aria-level`, `aria-modal`, `aria-multiline`, `aria-multiselectable`,
`aria-orientation`, `aria-placeholder`, `aria-pressed`, `aria-readonly`,
`aria-required`, `aria-selected`, `aria-sort`, `aria-valuemax`,
`aria-valuemin`, `aria-valuenow`, `aria-valuetext`.

**Relationship attributes:**

`aria-activedescendant`, `aria-colcount`, `aria-colindex`,
`aria-colindextext`, `aria-colspan`, `aria-controls`, `aria-describedby`,
`aria-details`, `aria-errormessage`, `aria-flowto`, `aria-labelledby`,
`aria-owns`, `aria-posinset`, `aria-rowcount`, `aria-rowindex`,
`aria-rowindextext`, `aria-rowspan`, `aria-setsize`.

**Live region:** `aria-busy`, `aria-live`, `aria-relevant`, `aria-atomic`.

### 2.8. Полный список ARIA roles (по ARIA 1.3 WD)

**Landmark roles:** `banner`, `complementary`, `contentinfo`, `form`,
`main`, `navigation`, `region`, `search`.

**Widget roles (interactive):** `button`, `checkbox`, `gridcell`, `link`,
`menuitem`, `menuitemcheckbox`, `menuitemradio`, `option`, `progressbar`,
`radio`, `scrollbar`, `searchbox`, `separator` (focusable), `slider`,
`spinbutton`, `switch`, `tab`, `tabpanel`, `textbox`, `treeitem`,
`combobox`, `grid`, `listbox`, `menu`, `menubar`, `radiogroup`,
`tablist`, `tree`, `treegrid`.

**Document structural roles:** `application`, `article`, `blockquote`,
`caption`, `cell`, `code`, `columnheader`, `definition`, `deletion`,
`directory`, `document`, `emphasis`, `feed`, `figure`, `generic`,
`group`, `heading`, `img`, `insertion`, `list`, `listitem`, `mark`,
`math`, `meter`, `none`, `note`, `paragraph`, `presentation`, `row`,
`rowgroup`, `rowheader`, `separator` (non-focusable), `strong`,
`subscript`, `superscript`, `suggestion`, `table`, `term`, `time`,
`toolbar`, `tooltip`.

**Live region roles:** `alert`, `log`, `marquee`, `status`, `timer`.

**Window roles:** `alertdialog`, `dialog`.

**Abstract roles (НЕ для использования авторами):** `command`,
`composite`, `input`, `landmark`, `range`, `roletype`, `section`,
`sectionhead`, `select`, `structure`, `widget`, `window`.

В Rust типизированной модели `role` лучше делать **enum** для замкнутого
множества + escape hatch для расширений.

---

## 3. CSS свойства — полный реестр

CSS spec выделяет 518+ свойств (modern.css / W3C alphabetical index).
Группирую по группам, нужным для типизированного style-builder.

### 3.1. Box model

- **Размеры:** `width`, `height`, `min-width`, `min-height`, `max-width`,
  `max-height`, `block-size`, `inline-size`, `min-block-size`,
  `min-inline-size`, `max-block-size`, `max-inline-size`, `aspect-ratio`.
- **Margin:** `margin`, `margin-top`, `margin-right`, `margin-bottom`,
  `margin-left`, `margin-block`, `margin-block-start`, `margin-block-end`,
  `margin-inline`, `margin-inline-start`, `margin-inline-end`,
  `margin-trim`.
- **Padding:** `padding`, `padding-top|right|bottom|left`,
  `padding-block`, `padding-block-start|end`, `padding-inline-*`.
- **Border (shorthand):** `border`, `border-style`, `border-width`,
  `border-color`, `border-top|right|bottom|left` (+ их `-style`,
  `-width`, `-color`), `border-block-*`, `border-inline-*`.
- **Border radius:** `border-radius`, `border-top-left-radius`,
  `border-top-right-radius`, `border-bottom-left-radius`,
  `border-bottom-right-radius`, + логические `border-start-start-radius`,
  …
- **Border image:** `border-image`, `border-image-source`,
  `border-image-slice`, `border-image-width`, `border-image-outset`,
  `border-image-repeat`.
- **Outline:** `outline`, `outline-color`, `outline-style`,
  `outline-width`, `outline-offset`.
- **Box sizing:** `box-sizing` (`content-box|border-box`).

### 3.2. Positioning

- `position` (`static|relative|absolute|fixed|sticky`)
- `top`, `right`, `bottom`, `left`, `inset` (+ `inset-block-*`,
  `inset-inline-*`)
- `z-index`
- `float` (`left|right|none|inline-start|inline-end`)
- `clear` (`left|right|both|none|inline-start|inline-end`)
- `clip-path`
- `clip` (deprecated)
- `vertical-align`

### 3.3. Display / visibility

- `display` (значения: `block`, `inline`, `inline-block`, `flex`,
  `inline-flex`, `grid`, `inline-grid`, `flow-root`, `none`, `contents`,
  `table`, `table-row`, `table-cell`, …, + two-value syntax: `block flex`)
- `visibility` (`visible|hidden|collapse`)
- `opacity`

### 3.4. Flexbox

- На контейнере: `flex-direction`, `flex-wrap`, `flex-flow` (shorthand),
  `justify-content`, `align-items`, `align-content`, `gap`,
  `row-gap`, `column-gap`, `place-content` (shorthand),
  `place-items` (shorthand).
- На items: `flex` (shorthand), `flex-grow`, `flex-shrink`, `flex-basis`,
  `align-self`, `justify-self`, `place-self`, `order`.

### 3.5. Grid

- На контейнере: `grid` (shorthand), `grid-template`,
  `grid-template-rows`, `grid-template-columns`, `grid-template-areas`,
  `grid-auto-rows`, `grid-auto-columns`, `grid-auto-flow`, `gap`,
  `row-gap`, `column-gap`, `justify-items`, `align-items`,
  `justify-content`, `align-content`, `place-items`, `place-content`.
- На items: `grid-area`, `grid-row`, `grid-column`, `grid-row-start`,
  `grid-row-end`, `grid-column-start`, `grid-column-end`, `justify-self`,
  `align-self`, `place-self`.

### 3.6. Typography & Text

**Шрифты:**
- `font` (shorthand), `font-family`, `font-size`, `font-weight`,
  `font-style`, `font-stretch`, `font-variant` (+ десятки sub-properties:
  `font-variant-caps`, `font-variant-numeric`, `font-variant-ligatures`,
  `font-variant-alternates`, `font-variant-east-asian`,
  `font-variant-position`, `font-variant-emoji`).
- `font-feature-settings`, `font-variation-settings`,
  `font-optical-sizing`, `font-kerning`, `font-size-adjust`,
  `font-synthesis`, `font-language-override`, `font-palette`.

**Текст:**
- `line-height`, `letter-spacing`, `word-spacing`, `tab-size`,
  `text-align`, `text-align-last`, `text-justify`, `text-decoration`
  (+ sub: `text-decoration-line`, `text-decoration-style`,
  `text-decoration-color`, `text-decoration-thickness`,
  `text-underline-offset`, `text-underline-position`),
  `text-transform` (`none|capitalize|uppercase|lowercase|full-width|
  full-size-kana`), `text-indent`, `text-shadow`, `text-overflow`,
  `text-wrap`, `text-wrap-mode`, `text-wrap-style`,
  `text-emphasis` (+ sub), `text-orientation`, `text-rendering`,
  `text-size-adjust`, `white-space`, `white-space-collapse`,
  `word-break`, `overflow-wrap` (alias `word-wrap`), `hyphens`,
  `hyphenate-character`, `hyphenate-limit-chars`,
  `line-break`, `line-clamp`, `direction`, `writing-mode`,
  `unicode-bidi`, `text-anchor` (SVG), `text-combine-upright`.

### 3.7. Colors & Backgrounds

- `color`, `caret-color`, `accent-color`, `color-scheme`.
- `background` (shorthand) + `background-color`, `background-image`,
  `background-repeat`, `background-position` (+ `background-position-x`,
  `-y`), `background-size`, `background-attachment`,
  `background-origin`, `background-clip`, `background-blend-mode`.

### 3.8. Effects

- `box-shadow`
- `opacity`
- `filter` (см. §3.13)
- `backdrop-filter`
- `mix-blend-mode`
- `isolation`
- `mask`, `mask-image`, `mask-position`, `mask-size`, `mask-repeat`,
  `mask-clip`, `mask-origin`, `mask-mode`, `mask-composite`,
  `mask-type`, `mask-border` (+ sub).

### 3.9. Transforms

- `transform` (см. §3.12)
- `transform-origin`
- `transform-style` (`flat|preserve-3d`)
- `perspective`
- `perspective-origin`
- `backface-visibility`
- Индивидуальные: `translate`, `rotate`, `scale` (применяются в порядке
  translate→rotate→scale→transform).

### 3.10. Transitions / Animations

**Transitions:** `transition` (shorthand), `transition-property`,
`transition-duration`, `transition-timing-function`, `transition-delay`,
`transition-behavior`.

**Animations:** `animation` (shorthand), `animation-name`,
`animation-duration`, `animation-timing-function`, `animation-delay`,
`animation-iteration-count`, `animation-direction`,
`animation-fill-mode`, `animation-play-state`, `animation-timeline`,
`animation-range`, `animation-range-start`, `animation-range-end`,
`animation-composition`.

**Scroll-driven animations:** `scroll-timeline`, `scroll-timeline-name`,
`scroll-timeline-axis`, `view-timeline`, `view-timeline-name`,
`view-timeline-axis`, `view-timeline-inset`, `timeline-scope`.

**Timing functions (значения):** `linear`, `ease`, `ease-in`,
`ease-out`, `ease-in-out`, `step-start`, `step-end`,
`steps(n, jump-start|jump-end|jump-none|jump-both|start|end)`,
`cubic-bezier(x1, y1, x2, y2)`, `linear(...)` (CSS L2).

### 3.11. Overflow / Scrolling

- `overflow` (shorthand), `overflow-x`, `overflow-y`, `overflow-block`,
  `overflow-inline`, `overflow-clip-margin`, `overflow-anchor`,
  `overflow-wrap`.
- `scroll-behavior` (`auto|smooth`)
- `scroll-snap-type`, `scroll-snap-align`, `scroll-snap-stop`,
  `scroll-padding` (+ logical), `scroll-margin` (+ logical),
  `scrollbar-color`, `scrollbar-gutter`, `scrollbar-width`,
  `overscroll-behavior` (+ `-x`, `-y`, `-block`, `-inline`).

### 3.12. Transform functions

`matrix()`, `matrix3d()`, `translate()`, `translate3d()`, `translateX()`,
`translateY()`, `translateZ()`, `scale()`, `scale3d()`, `scaleX()`,
`scaleY()`, `scaleZ()`, `rotate()`, `rotate3d()`, `rotateX()`,
`rotateY()`, `rotateZ()`, `skew()`, `skewX()`, `skewY()`, `perspective()`.

### 3.13. Filter functions

`blur(length)`, `brightness(n|%)`, `contrast(n|%)`,
`drop-shadow(color? length{2,3})`, `grayscale(n|%)`,
`hue-rotate(angle|zero)`, `invert(n|%)`, `opacity(n|%)`, `sepia(n|%)`,
`saturate(n|%)`, `url(<svg-filter>)`.

### 3.14. Gradients (значения `background-image`)

`linear-gradient(...)`, `radial-gradient(...)`, `conic-gradient(...)`,
`repeating-linear-gradient(...)`, `repeating-radial-gradient(...)`,
`repeating-conic-gradient(...)`.

### 3.15. Cursor & interaction

- `cursor` (огромный enum: `auto`, `default`, `pointer`, `text`,
  `wait`, `crosshair`, `move`, `not-allowed`, `grab`, `grabbing`,
  `help`, `progress`, `cell`, `col-resize`, `row-resize`,
  `e-resize`/`ne-resize`/…/`nwse-resize`/`zoom-in`/`zoom-out`,
  `copy`, `alias`, `context-menu`, `all-scroll`, `none`, `url(...)`).
- `pointer-events` (`auto|none|visiblePainted|visibleFill|visibleStroke|
  visible|painted|fill|stroke|all`)
- `user-select` (`auto|text|none|all|contain|element`)
- `touch-action` (`auto|none|pan-x|pan-left|pan-right|pan-y|pan-up|
  pan-down|pinch-zoom|manipulation`)
- `caret-color`
- `appearance` (`auto|none|<compat>`)
- `field-sizing` (`fixed|content`)
- `accent-color`

### 3.16. Lists

- `list-style` (shorthand), `list-style-type`, `list-style-position`,
  `list-style-image`.

### 3.17. Tables

- `border-collapse` (`collapse|separate`), `border-spacing`,
  `caption-side` (`top|bottom`), `empty-cells` (`show|hide`),
  `table-layout` (`auto|fixed`).

### 3.18. Multi-column

- `column-count`, `column-width`, `columns` (shorthand), `column-gap`,
  `column-rule` (+ `-color`, `-style`, `-width`), `column-span` (`none|
  all`), `column-fill` (`auto|balance|balance-all`),
  `break-before`, `break-after`, `break-inside`.

### 3.19. Custom Properties (CSS Variables)

- `--name: value;` — объявление.
- `var(--name, fallback)` — использование.
- Property-валидация через `@property` at-rule.

### 3.20. Container queries

- `container-name`, `container-type` (`normal|size|inline-size`),
  `container` (shorthand).
- В типе медиа-запросов: `@container <name>? (<feature>)`.
- Container query length units: `cqw`, `cqh`, `cqi`, `cqb`, `cqmin`,
  `cqmax`.

### 3.21. Anchor positioning (Baseline 2024)

- `anchor-name`, `anchor-scope`, `position-anchor`, `position-area`,
  `position-try`, `position-try-fallbacks`, `position-try-order`,
  `position-visibility`.
- Функция `anchor()`.

### 3.22. Прочее (важное)

- `content` (для `::before`/`::after`)
- `counter-reset`, `counter-set`, `counter-increment`
- `quotes`
- `will-change` (performance hint: `auto|scroll-position|contents|<prop>`)
- `contain` (`none|strict|content|<keyword>+`)
- `content-visibility` (`visible|hidden|auto`)
- `image-rendering` (`auto|smooth|crisp-edges|pixelated`)
- `object-fit` (`fill|contain|cover|none|scale-down`)
- `object-position`
- `forced-color-adjust`
- `print-color-adjust`
- `resize` (`none|both|horizontal|vertical|block|inline`)
- `view-transition-name`, `view-transition-class`
- `zoom` (нестандартный, но широко поддержан)

---

## 4. CSS unit-ы

### 4.1. Absolute length units

- `px` (1/96 in) — фактический стандарт.
- `cm`, `mm`, `Q` (1/40cm), `in`, `pt` (1/72in), `pc` (12pt).

### 4.2. Font-relative

- `em` — font-size элемента (или родителя для самого `font-size`).
- `rem` — font-size root (`<html>`).
- `ex` — x-height.
- `cap` — cap-height.
- `ch` — ширина "0".
- `ic` — ширина "水" (CJK).
- `lh` — line-height элемента.
- `rlh` — line-height root.
- `rex`, `rch`, `ric`, `rcap` — root-варианты (CSS Values L4).

### 4.3. Viewport-relative

Каждая ось имеет 4 варианта по поведению мобильного browser chrome:

- Дефолт: `vw`, `vh`, `vi` (inline), `vb` (block), `vmin`, `vmax`.
- Small (chrome visible): `svw`, `svh`, `svi`, `svb`, `svmin`, `svmax`.
- Large (chrome hidden): `lvw`, `lvh`, `lvi`, `lvb`, `lvmin`, `lvmax`.
- Dynamic (real-time): `dvw`, `dvh`, `dvi`, `dvb`, `dvmin`, `dvmax`.

### 4.4. Container query units

`cqw`, `cqh`, `cqi`, `cqb`, `cqmin`, `cqmax`.

### 4.5. Angle

`deg`, `grad`, `rad`, `turn`.

### 4.6. Time

`s`, `ms`.

### 4.7. Frequency

`Hz`, `kHz`.

### 4.8. Resolution

`dpi`, `dpcm`, `dppx` (= `x`).

### 4.9. Percentage `%`

Контекст-зависимый. Для большинства size-свойств — относительно соответствующего размера родителя.

### 4.10. Grid `fr`

Доля свободного пространства в grid-контейнере.

### 4.11. Специальные keyword-значения

`auto`, `none`, `initial`, `inherit`, `unset`, `revert`, `revert-layer`,
`min-content`, `max-content`, `fit-content`, `fit-content(size)`,
`stretch` (legacy `-webkit-fill-available`), `currentColor`,
`transparent`.

### 4.12. Функциональные значения

- `calc(<expression>)` — арифметика (+, -, *, /, %, mod).
- `min()`, `max()`, `clamp(min, val, max)`.
- `sin()`, `cos()`, `tan()`, `asin()`, `acos()`, `atan()`, `atan2()`,
  `pow()`, `sqrt()`, `hypot()`, `log()`, `exp()`, `abs()`, `sign()`,
  `round()`, `mod()`, `rem()`.
- `var(--name, fallback)`.
- `env(safe-area-inset-top)` и пр.
- `attr(data-foo)`.

### 4.13. Color values

См. §3 — `rgb()`, `rgba()`, `hsl()`, `hsla()`, `hwb()`, `lab()`,
`lch()`, `oklab()`, `oklch()`, `color()` (с указанием colorspace —
`srgb`, `display-p3`, `rec2020`, `xyz`, `xyz-d50`, `xyz-d65`,
`prophoto-rgb`, `a98-rgb`, `srgb-linear`), `color-mix()`,
`device-cmyk()`, hex `#rgb`/`#rgba`/`#rrggbb`/`#rrggbbaa`,
160+ named colors, `currentColor`, `transparent`, system colors
(`Canvas`, `CanvasText`, `LinkText`, `ButtonFace`, …).

### 4.14. Relative color syntax (новое!)

`hsl(from red 240deg s l)`, `lch(from blue calc(l + 20) c h)` —
позволяет выводить цвета из других.

---

## 5. DOM Events — полная иерархия

Источник: W3C UI Events spec, MDN DOM events, W3C Pointer Events 4,
W3C Input Events L2, WHATWG HTML living std.

### 5.1. Иерархия наследования (Event interfaces)

```
Event
├── UIEvent
│   ├── MouseEvent
│   │   ├── DragEvent
│   │   ├── PointerEvent
│   │   │   └── (auxclick, click, dblclick, contextmenu — теперь
│   │   │       тоже PointerEvent по UI Events spec 2024)
│   │   └── WheelEvent
│   ├── KeyboardEvent
│   ├── InputEvent (наследует от UIEvent)
│   ├── CompositionEvent
│   ├── FocusEvent
│   └── TouchEvent
├── ClipboardEvent
├── HashChangeEvent
├── PopStateEvent
├── PageTransitionEvent  (pageshow, pagehide)
├── BeforeUnloadEvent
├── ProgressEvent  (load/loadstart/loadend/progress/abort/error для
│                   XHR, Fetch, FileReader, …)
├── ErrorEvent
├── CloseEvent  (WebSocket, EventSource)
├── MessageEvent
├── AnimationEvent
├── TransitionEvent
├── SubmitEvent  (form submit; имеет .submitter)
├── FormDataEvent  (formdata)
├── ToggleEvent  (details, dialog, popover)
├── SecurityPolicyViolationEvent
├── BeforeInstallPromptEvent (PWA)
├── StorageEvent (window 'storage')
├── PromiseRejectionEvent (unhandledrejection)
└── CustomEvent  (с .detail для произвольных данных)
```

### 5.2. UIEvent

Свойства: `view: Window?`, `detail: long`, `which: long` (deprecated),
+ всё от Event.

Используется напрямую для: `abort` (на window/element), `load` (вне
img/script — там Event), `unload`, `select`, `resize` (на window/elem),
`scroll`, `scrollend`.

### 5.3. MouseEvent

Свойства: `screenX/Y`, `clientX/Y`, `pageX/Y`, `offsetX/Y`,
`movementX/Y`, `button` (`0/1/2/3/4`), `buttons` (битовая маска),
`ctrlKey`, `shiftKey`, `altKey`, `metaKey`, `relatedTarget`,
`getModifierState(key)`.

События: `click`, `auxclick`, `dblclick`, `contextmenu`, `mousedown`,
`mouseup`, `mousemove`, `mouseover`, `mouseout`, `mouseenter`
(не bubble), `mouseleave` (не bubble).

### 5.4. PointerEvent (объединяет mouse + touch + pen)

Наследует `MouseEvent`. Дополнительно: `pointerId`, `width`, `height`,
`pressure` (0.0-1.0), `tangentialPressure`, `tiltX`, `tiltY`,
`twist`, `pointerType` (`mouse|pen|touch`), `isPrimary`,
`altitudeAngle`, `azimuthAngle`.

События: `pointerdown`, `pointerup`, `pointermove`, `pointerover`,
`pointerout`, `pointerenter` (не bubble), `pointerleave` (не bubble),
`pointercancel`, `gotpointercapture`, `lostpointercapture`,
`pointerrawupdate`.

**Pointer capture API** (на Element):
- `setPointerCapture(pointerId)` — перенаправить все события
  данного pointer на этот элемент.
- `releasePointerCapture(pointerId)`.
- `hasPointerCapture(pointerId): boolean`.

Использование: drag/slider-handles, когда нужно продолжать получать
события даже если pointer ушёл за границы элемента.

### 5.5. TouchEvent (legacy iOS Safari)

`touches`, `targetTouches`, `changedTouches`, `altKey`, `ctrlKey`,
`metaKey`, `shiftKey`.

События: `touchstart`, `touchmove`, `touchend`, `touchcancel`.

**Рекомендация:** в новом API лучше базироваться на `PointerEvent`,
TouchEvent — для legacy compatibility.

### 5.6. KeyboardEvent

Свойства: `key` (string: `"a"`, `"Enter"`, `"ArrowUp"`, …),
`code` (физическая клавиша: `"KeyA"`, `"Enter"`), `location`
(0=standard, 1=left, 2=right, 3=numpad), `repeat`, `isComposing`,
`ctrlKey`, `shiftKey`, `altKey`, `metaKey`, `getModifierState(key)`,
+ deprecated: `charCode`, `keyCode`, `which`.

События: `keydown`, `keyup`, `keypress` (deprecated).

### 5.7. InputEvent (L2)

Наследует `UIEvent`. Свойства: `data` (вставленный текст или null),
`inputType` (огромный enum: см. spec — `insertText`,
`insertReplacementText`, `insertLineBreak`, `insertParagraph`,
`insertFromPaste`, `insertFromDrop`, `insertCompositionText`,
`deleteContentBackward`, `deleteContentForward`, `deleteByCut`,
`deleteWordBackward`, `deleteWordForward`, `deleteSoftLineBackward`,
`deleteHardLineBackward`, `deleteEntireSoftLine`, `formatBold`,
`formatItalic`, `formatUnderline`, `formatStrikeThrough`,
`formatSuperscript`, `formatSubscript`, `formatJustifyFull`,
`formatJustifyCenter`, `formatJustifyRight`, `formatJustifyLeft`,
`formatIndent`, `formatOutdent`, `formatRemove`, `formatSetBlockTextDirection`,
`formatSetInlineTextDirection`, `formatBackColor`, `formatFontColor`,
`formatFontName`, `historyUndo`, `historyRedo`),
`isComposing`, `dataTransfer`, `getTargetRanges(): StaticRange[]`.

События: `input`, `beforeinput`.

### 5.8. CompositionEvent (IME)

Свойства: `data`.

События: `compositionstart`, `compositionupdate`, `compositionend`.

### 5.9. FocusEvent

Свойства: `relatedTarget`.

События: `focus` (не bubble), `blur` (не bubble), `focusin`, `focusout`.

### 5.10. WheelEvent

Свойства: `deltaX`, `deltaY`, `deltaZ`, `deltaMode` (0=pixel, 1=line,
2=page).

Событие: `wheel`.

### 5.11. DragEvent

Свойства: `dataTransfer: DataTransfer`.

События: `drag`, `dragstart`, `dragend`, `dragenter`, `dragleave`,
`dragover`, `drop`.

`DataTransfer`: `dropEffect`, `effectAllowed`, `items`, `types`,
`files`, `getData(format)`, `setData(format, data)`,
`clearData(format?)`, `setDragImage(elem, x, y)`.

### 5.12. ClipboardEvent

Свойства: `clipboardData: DataTransfer?`.

События: `cut`, `copy`, `paste`.

Плюс отдельный async Clipboard API (на `navigator.clipboard`):
`readText()`, `writeText()`, `read()`, `write()` (требует secure
context + разрешения).

### 5.13. Form events

- На `<form>`: `submit` (SubmitEvent c `.submitter`), `reset` (Event),
  `formdata` (FormDataEvent с `.formData: FormData`).
- На form controls: `input`, `change`, `invalid` (Event),
  `select` (на textarea/input — выделение).
- На любом focusable: `focus`, `blur`, `focusin`, `focusout`.

### 5.14. Media events (HTMLMediaElement: `<audio>`, `<video>`)

Все 21 событие:

`abort`, `canplay`, `canplaythrough`, `durationchange`, `emptied`,
`ended`, `error`, `loadeddata`, `loadedmetadata`, `loadstart`,
`pause`, `play`, `playing`, `progress`, `ratechange`, `resize`
(только video), `seeked`, `seeking`, `stalled`, `suspend`,
`timeupdate`, `volumechange`, `waiting`.

Все Event (не специальный интерфейс), кроме `error` (ErrorEvent).

Дополнительно: `enterpictureinpicture`, `leavepictureinpicture` (video).

### 5.15. Window-level events

- `load`, `unload`, `beforeunload` (BeforeUnloadEvent с .returnValue),
  `pagehide`, `pageshow` (PageTransitionEvent с .persisted),
  `popstate` (PopStateEvent с .state),
  `hashchange` (HashChangeEvent с .oldURL/.newURL),
  `storage` (StorageEvent), `message`, `messageerror`,
  `online`, `offline`, `error` (ErrorEvent),
  `unhandledrejection`, `rejectionhandled` (PromiseRejectionEvent),
  `appinstalled`, `beforeinstallprompt`,
  `resize`, `scroll`, `orientationchange` (deprecated в пользу Screen
  Orientation API), `languagechange`, `gamepadconnected`,
  `gamepaddisconnected`.

### 5.16. Animation / Transition

- AnimationEvent: `animationstart`, `animationiteration`,
  `animationend`, `animationcancel`. Свойства: `animationName`,
  `elapsedTime`, `pseudoElement`.
- TransitionEvent: `transitionrun`, `transitionstart`, `transitionend`,
  `transitioncancel`. Свойства: `propertyName`, `elapsedTime`,
  `pseudoElement`.

### 5.17. ToggleEvent

Для `<details>` (`toggle`), `<dialog>` (`close`, `cancel`),
popover (`beforetoggle`, `toggle`).

Свойства: `oldState`, `newState` (`"open"`/`"closed"` для popover).

### 5.18. Element / DOM lifecycle

`scroll` (UIEvent), `scrollend` (Event, новый),
`securitypolicyviolation`, `slotchange`,
`fullscreenchange`, `fullscreenerror`,
`contextlost`, `contextrestored` (canvas).

### 5.19. Observer APIs (НЕ events, но критично для реактивности UI)

**IntersectionObserver:**
- `new IntersectionObserver(callback, options)`
- `observe(el)`, `unobserve(el)`, `disconnect()`, `takeRecords()`.
- Options: `root`, `rootMargin`, `threshold`.
- Entry: `target`, `isIntersecting`, `intersectionRatio`,
  `intersectionRect`, `boundingClientRect`, `rootBounds`, `time`.
- Применение: lazy-loading, infinite scroll, visibility tracking,
  scrollspy.

**ResizeObserver:**
- `new ResizeObserver(callback)`, `observe(el, {box})`, `unobserve`,
  `disconnect`.
- Box options: `content-box`, `border-box`, `device-pixel-content-box`.
- Entry: `target`, `contentRect`, `borderBoxSize[]`,
  `contentBoxSize[]`, `devicePixelContentBoxSize[]`.
- Применение: responsive components, contained queries fallback.

**MutationObserver:**
- DOM tree changes (attribute/child/subtree).
- `observe(el, {attributes, childList, subtree, characterData,
  attributeOldValue, characterDataOldValue, attributeFilter})`.

**Рекомендация для kou-web:**
В типизированном API дать тонкую обёртку с автоматической очисткой
при unmount компонента (`use_intersection_observer`, `use_resize`).

### 5.20. CustomEvent

```
new CustomEvent(type, {bubbles, cancelable, composed, detail})
```

`detail: any` — произвольные данные. `event.detail` в обработчике.

В типизированной модели — generic over data type:
`CustomEvent<T>` с `detail: T`.

### 5.21. Event-листенер опции

`addEventListener(type, handler, options)`:
- `capture: bool` — capture phase вместо bubble.
- `once: bool` — auto-remove после первого срабатывания.
- `passive: bool` — обещание не вызывать preventDefault (важно для
  `wheel`, `touchmove`, `scroll` — даёт smooth scrolling).
- `signal: AbortSignal` — отмена через AbortController (новое и
  идиоматичное).

В Rust API: `el.on(ev::click, |e| {...}).options(EventOptions::passive())`.

---

## 6. Подходы Dioxus / Leptos / Sycamore / Yew

### 6.1. Dioxus (`dioxus-html`)

**Архитектура:**
- Каждый HTML-тег = ZST struct: `struct div;`, `struct base;`, …
- Trait `DioxusElement`:
  ```rust
  trait DioxusElement {
      const TAG_NAME: &'static str;
      const NAME_SPACE: Option<&'static str>;
  }
  ```
- Атрибуты — `const` поля на структуре:
  ```rust
  impl base {
      const href: AttributeDescription = ("href", None, false);
      //                                  ^name  ^ns   ^volatile
      const target: AttributeDescription = ("target", None, false);
  }
  ```
- Глобальные атрибуты + ARIA + CSS-style — отдельный trait
  `GlobalAttributesExtension` (blanket impl, доступен всем). Включает
  ВСЕ CSS-свойства как методы (`.transform()`, `.padding()`, …).
- SVG атрибуты — отдельный trait `SvgAttributesExtension`.
- Boolean: переданный `bool` → атрибут опускается при `false`. Custom
  атрибуты — через raw string keys (`"data-id": "123"`,
  `"aria-label": "..."`). Также есть `aria_label` через extension trait.
- Намеспейсы: поле `NAME_SPACE` — `None` для HTML, `Some("svg")` /
  `Some("math")` для SVG/MathML.
- События: модуль `events` с типами + trait `point_interaction` для
  pointer/mouse общности.
- `rsx!` макрос валидирует ИМЕНА атрибутов (по конструкту "атрибут =
  ассоциированная константа"), но НЕ структуру children.
- Custom elements: `div-component` (с дефисом) → автоматически untyped
  web-component.

**Дополнительно — `extends`:**
```rust
#[props(extends = GlobalAttributes, extends = button)]
attributes: Vec<Attribute>,
```
позволяет компоненту принять любой набор HTML-атрибутов своего
"внутреннего" тега.

### 6.2. Leptos (`tachys`)

**Архитектура:**
- `HtmlElement<E, At, Ch>` — параметризован тегом, **type-level
  кортежем атрибутов** и children.
- Тег `E` — тип, реализующий `ElementType`.
- Атрибуты добавляются через chain: каждый `.id("...")` возвращает
  новый `HtmlElement<E, (At, Attr<Id, V>), Ch>` — то есть набор
  атрибутов кодируется в типе. Trait `AddAnyAttr` и `NextAttribute`
  реализуют HList-подобную операцию.
- Trait `Attribute` — общий интерфейс для всех атрибутов.
- Каждый атрибут — отдельный тип (`Id`, `Class`, `Style`, …)
  реализующий `AttributeKey`.
- События: `EventDescriptor` trait:
  ```rust
  trait EventDescriptor: Clone {
      type EventType: FromWasmAbi;  // web_sys::MouseEvent и пр.
      const BUBBLES: bool;
      const CAPTURE: bool = false;
      fn name(&self) -> Cow<'static, str>;
      fn event_delegation_key(&self) -> Cow<'static, str>;
      fn options(&self) -> Option<&AddEventListenerOptions>;
  }
  ```
- Дефолтные дескрипторы в модуле `ev` (`ev::click`, `ev::input`,
  `ev::keydown`, …). Все типизированы правильным `web_sys::*Event`.
- Custom events: `ev::Custom::<MyEvent>::new("name")`.
- Делегирование событий: если `BUBBLES`, регистрируется глобально (если
  включён feature `delegation`), иначе — на элементе.
- Атрибуты vs свойства: `value="x"` → attribute, `prop:value=x` →
  property. То же для `bind:value` (two-way).
- View-макрос: `view! { <div class="x"></div> }` — JSX-style.
- Может также использоваться builder syntax без макроса.
- Class toggles: `class:active=true_signal`, `class=("name", value)`.
- Style: `style:color="red"`, `style=("color", value)`.

### 6.3. Sycamore

**Архитектура:**
- `view! { div(class="...") { p { "..." } } }` — функция-вызов
  атрибутов в скобках.
- Builder API: `button().on(ev::click, ...).children(...).into()`.
- Каждый тег = функция, возвращающая конкретный тип (`HtmlButtonElement`).
- Все атрибуты типизированы (`disabled: bool`), custom — через
  `"data-x"="..."` (raw quoted) или `.attr("data-x", "...")`.
- Properties: `prop:indeterminate=true`, или builder `.prop(...)`.
- Events: `on:click=callback`, builder `.on(ev::click, cb)`.
- `dangerously_set_inner_html` — спец-атрибут.
- `r#ref` / `.r#ref()` — node ref.
- Optional attrs: `Option<T>` → если `None`, атрибут не добавляется.

### 6.4. Yew

**Архитектура:**
- `html!` macro: `html! { <div class="x">{content}</div> }`.
- Внутри: атрибуты — это динамические `Attributes` (enum: Static / Dynamic /
  IndexMap). Менее типизированно, чем Leptos/Dioxus — атрибуты как
  string key + `AttrValue` (Cow-like).
- Boolean: `<input disabled={my_bool} />` — нужно явно передавать
  `bool`.
- Optional: `<div id={Some("x")}>` — `None` пропускает атрибут.
- Custom: `<div "hx-on:click"="..."/>` или `{ attr_name }=value`
  (динамические имена).
- Properties: специальные spec'ed как property — фреймворк решает сам.
  `value` на input — property.
- Components: PascalCase: `<MyComponent prop="..." />`.
- Children — `Children`/`ChildrenWithProps`.

### 6.5. Сводная таблица подходов

| Аспект | Dioxus | Leptos | Sycamore | Yew |
|---|---|---|---|---|
| Тег как тип | ZST | Generic param | Function returning type | string in macro |
| Атрибуты | Const fields | HList in type | Method calls | Key-value (enum) |
| Глобальные | Extension trait | Trait method | Method | по умолчанию |
| Boolean | bool, false→drop | bool, false→drop | bool | bool |
| Property | (нет явного) | `prop:` | `prop:` | автомагия |
| Custom attr | raw string | raw via `.attr` | quoted name | string key / dynamic |
| Events | trait-based | `EventDescriptor` | `on:` / `.on()` | callback prop |
| SVG/MathML | trait + namespace const | Element types | Builder funcs | namespace handled |
| Controlled inputs | через `prop:value` | `prop:value`+`on:input` | `prop:value`+`on:input` | автоматически |
| Web components | dash → untyped | дефис в макросе | `my-element` works | можно |
| Optional attrs | (есть pattern) | `Option<T>` | `Option<T>` | `Option<T>` |
| Type-level children validation | нет | частично через `Render` | нет | нет |

### 6.6. Controlled vs Uncontrolled inputs

React-семантика:
- **Controlled**: `<input value={state} onChange={set} />` — React владеет
  состоянием. **Property** `value` обновляется на каждом render.
- **Uncontrolled**: `<input defaultValue="x" />` — браузер владеет, можно
  читать через ref.

Для соответствия:
- Передаваемое `value` (signal/state) при обновлении должно ставить
  **property `value`**, не атрибут. Иначе пользователь сможет печатать
  поверх состояния (т.к. атрибут — это `defaultValue`).
- То же для `checked` / `selected` (всегда property).
- `defaultValue`/`defaultChecked` → setAttribute("value"/"checked", …).

Все рассмотренные фреймворки решают это одинаково (явно через `prop:`
или автоматически), но **kou-web должен явно задокументировать**:
- `value=` на `<input>`/`<textarea>`/`<select>` → property update.
- `checked=` на `<input type="checkbox|radio">` → property update.
- `default_value=` → атрибут `value` (initial).

### 6.7. SVG / MathML namespaces

- HTML namespace: `http://www.w3.org/1999/xhtml`.
- SVG namespace: `http://www.w3.org/2000/svg`.
- MathML namespace: `http://www.w3.org/1998/Math/MathML`.
- XLink namespace (legacy в SVG): `http://www.w3.org/1999/xlink`.

`document.createElement("svg")` создаёт **HTMLUnknownElement** — не
работает! Нужно `createElementNS(SVG_NS, "svg")`. Та же ошибка в
Angular 17 для MathML.

Внутри `<svg>` обычные HTML-теги внутри могут быть SVG (вложенный SVG
context). Атрибуты тоже могут требовать namespace (хотя для большинства
SVG-атрибутов сейчас pass-through).

**Дизайн kou-web:**
- Каждый элемент знает свой `Namespace: Option<&'static str>`.
- Рендерер делает switch: если есть namespace — `createElementNS`,
  иначе `createElement`.
- SVG / MathML — отдельные модули с типизированными тегами.

### 6.8. Кастомные элементы / Web Components

- Tag names с дефисом (`my-element`) — кастомные элементы.
- Dioxus, Sycamore, Yew, Leptos — все поддерживают через специальный
  синтаксис.
- Дополнительно `<div is="my-element">` для customised built-ins —
  редко используется.

---

## 7. Дополнительные API, релевантные для UI-фреймворка

### 7.1. Focus management

- `element.focus({preventScroll, focusVisible})` / `.blur()`.
- `document.activeElement`.
- `element.matches(":focus-visible")`.
- Programmatic focus trap — обычно делается через JS-обход
  focusable элементов.

### 7.2. Selection / Range

- `window.getSelection()` → `Selection`.
- `document.createRange()` → `Range`.
- `input.setSelectionRange(start, end, direction)` / `select()`.

### 7.3. Constraint validation API

- `form.checkValidity()`, `form.reportValidity()`.
- `input.validity: ValidityState` — `valueMissing`, `typeMismatch`,
  `patternMismatch`, `tooLong`, `tooShort`, `rangeUnderflow`,
  `rangeOverflow`, `stepMismatch`, `badInput`, `customError`, `valid`.
- `input.setCustomValidity(msg)`.
- Событие `invalid`.

### 7.4. Dialog / Popover (Baseline 2024)

- `<dialog>.show()`, `.showModal()`, `.close()`. События `close`,
  `cancel`.
- `popover` атрибут (`auto|manual|hint`). Методы `.showPopover()`,
  `.hidePopover()`, `.togglePopover()`. События `toggle`,
  `beforetoggle` (ToggleEvent).

### 7.5. View Transitions API (Baseline 2024 для same-doc)

- `document.startViewTransition(() => updateDOM())`.
- CSS: `view-transition-name`, псевдо-элементы `::view-transition-group`,
  `::view-transition-image-pair`, `::view-transition-old`,
  `::view-transition-new`.

### 7.6. CSSStyleDeclaration

При обновлении inline-style: `el.style.setProperty(prop, value, priority)`,
`el.style.removeProperty(prop)`. Имена свойств — kebab или camelCase
(`background-color` или `backgroundColor`).

---

## 8. Рекомендации для kou-web (синтез)

### 8.1. Структура модулей (предложение)

- `kou-web::elements::html` — все HTML-теги.
- `kou-web::elements::svg` — SVG-теги.
- `kou-web::elements::mathml` — MathML-теги (опционально).
- `kou-web::attrs::global` — global trait.
- `kou-web::attrs::aria` — ARIA trait.
- `kou-web::attrs::input` — type-specific.
- `kou-web::events::*` — typed event descriptors.
- `kou-web::style` — typed CSS builder.

### 8.2. Что НЕЛЬЗЯ упустить

1. **Void elements** — нет children method.
2. **Boolean attribute serialization** — `false ⇒ skip`, не `="false"`.
3. **Property vs attribute** — явный API (`prop:` / `attr:`).
4. **Controlled inputs** — `value` / `checked` через property.
5. **SVG namespace** — `createElementNS`.
6. **Custom attrs (data-*, aria-*)** — escape hatch.
7. **Event delegation** — для bubble-событий можно делать один global
   handler (как Leptos с `event_delegation_key`).
8. **Passive listeners** — для `wheel`/`touchmove`/`scroll`.
9. **AbortSignal в addEventListener** — для cancellation.
10. **Pointer capture** — отдельный набор методов на Element.
11. **CSS custom properties (`--*`)** — нужны.
12. **Все 22 типа `<input>`** — желательно с разной матрицей атрибутов.
13. **Все 27 boolean attrs** — в едином списке для сериализатора.
14. **InputEvent.inputType** — для richtext / contenteditable.

### 8.3. Что МОЖНО отложить (для plan-2.0, в следующих итерациях)

- MathML namespace (редко используется).
- Микроформаты (`itemprop`/`itemscope`/`itemtype`).
- Pointer Lock / Fullscreen / Screen Capture (отдельные API).
- WebRTC, WebSocket, Worker events — это runtime API, не "UI".
- Часть deprecated событий: `keypress`, `DOMNodeInserted`, etc.
- View Transitions (можно добавить позже как hook).
- Anchor positioning CSS (новый, можно отложить).
- Scroll-driven animations (новый).
- Relative color syntax (новый CSS L4).

### 8.4. Реестр в виде машинно-читаемых файлов

Для генерации кода предлагаю в репозитории держать в формате
`data/elements.ron` или `data/elements.toml`:

```toml
[[element]]
name = "input"
namespace = "html"
void = true
content_model = "nothing"
implicit_role = "textbox"  # для type=text
[[element.attributes]]
name = "type"
kind = "enumerated"
values = ["text", "password", "email", ...]
[[element.attributes]]
name = "value"
kind = "string"
property_sync = true   # ← critical
...
```

Из этого файла генерировать ZST-типы + trait impls + serializer.

---

## 9. Источники (полный список)

**HTML / DOM spec:**
- WHATWG HTML Living Standard: https://html.spec.whatwg.org/
- HTML dev edition: https://html.spec.whatwg.org/dev/
- W3C HTML Standard indices: https://dev.w3.org/html5/indices.html
- MDN HTML Reference: https://developer.mozilla.org/en-US/docs/Web/HTML/Reference

**Specific elements / attributes:**
- MDN Global attributes: https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Global_attributes
- MDN attributes reference: https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes
- MDN `<input>`: https://developer.mozilla.org/en-US/docs/Web/HTML/Element/input
- Content categories: https://developer.mozilla.org/en-US/docs/Web/HTML/Guides/Content_categories
- Boolean attrs list: https://meiert.com/blog/boolean-attributes-of-html
- autocomplete tokens: https://html.spec.whatwg.org/dev/form-control-infrastructure.html

**ARIA:**
- ARIA 1.3 WD: https://w3c.github.io/aria/
- MDN ARIA reference: https://developer.mozilla.org/en-US/docs/Web/Accessibility/ARIA/Reference
- MDN ARIA states/properties: https://developer.mozilla.org/en-US/docs/Web/Accessibility/ARIA/Reference/Attributes
- WAI-ARIA structural roles: https://www.w3.org/WAI/ARIA/apg/practices/structural-roles/

**CSS:**
- W3C CSS all properties: https://www.w3.org/Style/CSS/all-properties.en.html
- MDN CSS reference: https://developer.mozilla.org/en-US/docs/Web/CSS/Reference
- MDN CSS properties: https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties
- CSS-Tricks Almanac: https://css-tricks.com/almanac/properties
- CSS Color L4: https://www.w3.org/TR/css-color/
- CSS Transforms: https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Values/transform-function
- CSS Length units: https://developer.mozilla.org/en-US/docs/Web/CSS/length, https://modern-css.com/css-units/
- CSS Filters: https://developer.mozilla.org/en-US/docs/Web/CSS/filter-function
- CSS Gradients guide: https://developer.mozilla.org/en-US/docs/Web/CSS/Guides/Images/Using_gradients

**DOM events:**
- W3C UI Events: https://www.w3.org/TR/uievents/
- MDN DOM events: https://developer.mozilla.org/en-US/docs/Web/API/Document_Object_Model/Events
- MDN UI Events: https://developer.mozilla.org/en-US/docs/Web/API/UI_Events
- Pointer Events 4: https://www.w3.org/TR/pointerevents4/
- Input Events L2: https://www.w3.org/TR/input-events-2/
- Clipboard API: https://www.w3.org/TR/clipboard-apis/
- HTMLMediaElement events: https://developer.mozilla.org/en-US/docs/Web/API/HTMLMediaElement
- ResizeObserver: https://drafts.csswg.org/resize-observer/
- IntersectionObserver: https://developer.mozilla.org/en-US/docs/Web/API/IntersectionObserver

**Property vs Attribute:**
- jakearchibald.com 2024: https://jakearchibald.com/2024/attributes-vs-properties/
- MDN Reflected attributes: https://developer.mozilla.org/en-US/docs/Web/API/Document_Object_Model/Reflected_attributes
- javascript.info: https://javascript.info/dom-attributes-and-properties

**Frameworks:**
- dioxus-html docs: https://docs.rs/dioxus-html/latest/
- dioxus README: https://github.com/DioxusLabs/dioxus/blob/main/packages/html/README.md
- dioxus elements.rs: https://github.com/DioxusLabs/dioxus/blob/master/packages/html/src/elements.rs
- Leptos view macro: https://docs.rs/leptos_macro/latest/leptos_macro/macro.view.html
- Leptos HtmlElement: https://docs.rs/leptos/latest/leptos/html/struct.HtmlElement.html
- Leptos EventDescriptor: https://docs.rs/leptos/latest/leptos/tachys/html/event/trait.EventDescriptor.html
- Leptos ARCHITECTURE: https://github.com/leptos-rs/leptos/blob/main/ARCHITECTURE.md
- Sycamore view: https://sycamore.dev/book/guide/view-dsl
- Sycamore builder: https://sycamore.dev/book/guide/view-builder
- Yew elements: https://yew.rs/docs/next/concepts/html/elements
- Yew html: https://yew.rs/docs/concepts/basic-web-technologies/html
- React input: https://react.dev/reference/react-dom/components/input
- React forms: https://legacy.reactjs.org/docs/forms.html

**Namespaces:**
- createElementNS: https://developer.mozilla.org/en-US/docs/Web/API/Document/createElementNS
- Issue про MathML в Angular: https://github.com/angular/angular/issues/55608

---
