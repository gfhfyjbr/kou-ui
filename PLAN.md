# kou-ui — план разработки

> React-подобный UI-фреймворк на Rust с честной Fiber-архитектурой и
> поддержкой множества рендереров (TUI, Web, Native) через единый API.

## 1. Цель проекта

Построить **идиоматичный Rust-аналог React** с:

- честным Fiber-реконсайлером (двойная буферизация, child/sibling/return),
- хуками (`use_state`, `use_effect`, `use_memo`, `use_context`, `use_ref`),
- signals как опт-ин-оптимизацией (гибрид как в Dioxus 0.5+),
- унифицированным event-API (`on_click` работает одинаково в TUI/Web/Native,
  никаких `events.iter()`),
- Lanes/Scheduler/Suspense/Transitions во второй фазе (concurrent mode),
- единым набором стилей и layout (Taffy) для всех платформ.

Первый работающий рендерер — **TUI** (быстрее всего получить демо).

## 2. Зафиксированные архитектурные решения

| Решение | Выбор | Обоснование |
|---|---|---|
| Модель state | Гибрид: hooks + signals | Hooks как дефолт (React-like), signals как opt-in для перфа |
| Concurrent rendering | После MVP | Сначала синхронный реконсайлер, потом lanes/time-slicing/Suspense |
| Первый рендерер | TUI | Нет wasm/winit/GPU — быстрее всего отдебажить ядро |
| Layout engine | Taffy (flex + grid + block) | Production-ready, работает на всех платформах включая TUI |
| Синтаксис view | Builder API → `rsx!` макрос | Builder для MVP без proc-macro боли, макрос на этапе 4-5 |
| Async runtime | `tokio` (native/tui) + `wasm-bindgen-futures` (web) | Стандарт экосистемы |
| Арена для fiber | `slotmap` | Стабильные ID, fast alloc/free, generation-aware |
| Hashmap | `rustc_hash::FxHashMap` | Быстрее SipHash для маленьких ключей |
| Bitflags | `bitflags` | Для lanes, effect flags |

## 3. Структура workspace

```
kou-ui/
├── Cargo.toml                       # workspace root
├── PLAN.md                          # этот файл
├── crates/
│   ├── kou-core/                    # 🧠 Fiber, Reconciler, Scheduler
│   ├── kou-renderer/                # 🔌 trait Renderer, Mutation, DomEvent
│   ├── kou-events/                  # Унифицированные event payload-ы
│   ├── kou-style/                   # Style: width/height/flex/color/...
│   ├── kou-layout/                  # Тонкий wrapper над taffy
│   ├── kou-hooks/                   # use_state/use_effect/use_memo/use_context/use_ref
│   ├── kou-signals/                 # (Фаза 3) Fine-grained reactive primitives
│   ├── kou-macro/                   # (Фаза 5) rsx! { ... } proc-macro
│   ├── kou-tui/                     # 📟 рендерер на crossterm + ratatui
│   ├── kou-web/                     # (Фаза 4) рендерер на web-sys
│   ├── kou-native/                  # (Фаза 6) рендерер на winit + vello + taffy
│   └── kou-ui/                      # 🎁 фасадный крейт (feature-flags)
└── examples/
    ├── counter/                     # use_state + on_click
    ├── todo/                        # списки + keys + use_effect
    └── async-data/                  # (Фаза 4+) Suspense + async
```

Зависимости между crate-ами (стрелка = "зависит от"):

```
kou-ui ──► kou-tui ──► kou-core ──► kou-renderer ──► kou-events ──► kou-style
 │       kou-web                                                  kou-layout
 │       kou-native
 └────► kou-hooks ──► kou-core
        kou-signals ──► kou-core
        kou-macro ──► kou-core
```

Главное правило: **`kou-core` ничего не знает про `web-sys`, `crossterm`,
`winit`, `vello`, `ratatui`**. Только trait `Renderer` из `kou-renderer`.

## 4. Crate-by-crate breakdown

### 4.1. `kou-renderer` — точка унификации

Определяет всё, что позволяет одному `kou-core` работать с любым хостом.

```rust
// crates/kou-renderer/src/lib.rs

/// Идентификатор узла в host-дереве.
pub trait HostNodeId: Copy + Eq + Hash + Debug + Send + Sync + 'static {}

/// Мутации, сформированные core в commit phase.
pub enum Mutation<Id: HostNodeId> {
    CreateElement { id: Id, tag: ElementTag },
    CreateText    { id: Id, text: String },
    RemoveNode    { id: Id },

    SetAttribute    { id: Id, name: AttrName, value: AttrValue },
    RemoveAttribute { id: Id, name: AttrName },
    SetText         { id: Id, text: String },
    SetStyle        { id: Id, style: kou_style::Style },

    AppendChild  { parent: Id, child: Id },
    InsertBefore { parent: Id, new_child: Id, anchor: Id },
    RemoveChild  { parent: Id, child: Id },

    AttachListener { id: Id, kind: EventKind },
    DetachListener { id: Id, kind: EventKind },
}

/// Главный trait — реализация для каждой платформы.
pub trait Renderer: 'static {
    type NodeId: HostNodeId;

    /// Создать корневой узел (window root, root <div>, root TUI rect).
    fn create_root(&mut self) -> Self::NodeId;

    /// Применить пачку мутаций атомарно.
    fn apply_mutations(&mut self, mutations: &[Mutation<Self::NodeId>]);

    /// Канал, в который рендерер пушит унифицированные события для core.
    fn event_receiver(&mut self) -> EventReceiver;

    /// Запустить event loop: ядро будет вызвано через коллбек на каждом тике.
    fn run(self, root: Element, scheduler: Scheduler);
}
```

### 4.2. `kou-events` — единая событийная модель

Главная фишка проекта. `on_click` пишется одинаково на всех платформах.

```rust
pub enum DomEvent {
    Pointer  { kind: PointerKind, target: NodeId, pos: (f32, f32),
               button: MouseButton, modifiers: Modifiers },
    Click    { target: NodeId, button: MouseButton, modifiers: Modifiers },
    Keyboard { kind: KeyKind, target: NodeId, key: Key, modifiers: Modifiers },
    Input    { target: NodeId, value: String },
    Focus    { kind: FocusKind, target: NodeId },
    Scroll   { target: NodeId, delta: (f32, f32) },
}

pub enum PointerKind { Down, Up, Move, Enter, Leave }
pub enum KeyKind     { Down, Up }
pub enum FocusKind   { Focus, Blur }
```

Каждый рендерер сам отвечает за **синтез высокоуровневых событий** из
нативных:
- `Click` = `PointerDown` + `PointerUp` на одном target,
- TUI: hit-test по `taffy`-rect-ам,
- Web: native browser event → `DomEvent`,
- Native: `winit::WindowEvent` → `DomEvent`.

### 4.3. `kou-style` + `kou-layout`

Свой типизированный subset стилей. Не Stylo (слишком тяжёлый для MVP).

```rust
pub struct Style {
    // Box model
    pub width:   Option<Dimension>,
    pub height:  Option<Dimension>,
    pub padding: Edges,
    pub margin:  Edges,
    pub border:  Edges,

    // Flexbox
    pub display:         Display,        // Flex, Grid, Block, None
    pub flex_direction:  FlexDirection,
    pub flex_wrap:       FlexWrap,
    pub justify_content: JustifyContent,
    pub align_items:     AlignItems,
    pub gap:             Size<Dimension>,

    // Visual
    pub background: Option<Color>,
    pub color:      Option<Color>,
    pub border_color: Option<Color>,
    pub border_radius: Option<f32>,

    // Text (для TUI/Native)
    pub font_size: Option<f32>,
    pub font_weight: FontWeight,

    // Position
    pub position: Position,              // Relative, Absolute
    pub inset:    Edges,
}

pub enum Dimension {
    Length(f32),
    Percent(f32),
    Auto,
}
```

`kou-layout` — тонкий wrapper над `taffy::TaffyTree`, конвертирующий
`kou_style::Style` в `taffy::Style`. Один и тот же layout-engine для всех
рендереров.

### 4.4. `kou-core` — мозг

```
kou-core/
├── src/
│   ├── lib.rs
│   ├── element.rs           # enum Element { Host, Component, Text, Fragment }
│   ├── fiber/
│   │   ├── mod.rs           # struct Fiber, enum FiberKind, FiberFlags
│   │   ├── arena.rs         # SlotMap<FiberId, Fiber> + double-buffering
│   │   └── traversal.rs     # iterative begin/complete loop
│   ├── reconciler/
│   │   ├── mod.rs           # main reconcile entry
│   │   ├── begin_work.rs    # вниз по дереву
│   │   ├── complete_work.rs # вверх (effects bubble)
│   │   ├── diff_props.rs
│   │   ├── diff_unkeyed.rs  # front-to-front (как Yew #4099)
│   │   └── diff_keyed.rs    # FxHashMap-based + опционально LIS
│   ├── scope.rs             # ScopeState: props, hooks storage, context
│   ├── hooks_storage.rs     # Vec<Box<dyn Any>>, indexed by call-order
│   ├── context.rs           # type-erased context propagation
│   ├── commit.rs            # формирует Vec<Mutation<R::NodeId>>
│   ├── scheduler/
│   │   ├── mod.rs           # work_loop, should_yield (Фаза 3)
│   │   ├── lanes.rs         # bitflags Lane: u32 (Фаза 3)
│   │   └── runtime.rs       # async runtime adapter (Фаза 3)
│   ├── suspense.rs          # (Фаза 4)
│   └── error_boundary.rs    # (Фаза 4)
└── tests/                   # юнит-тесты с NoOpRenderer
```

### 4.5. `kou-hooks`

```rust
pub fn use_state<T: 'static>(init: impl FnOnce() -> T) -> (State<T>, Setter<T>);
pub fn use_effect(deps: impl Deps, effect: impl FnOnce() -> impl Cleanup);
pub fn use_memo<T, D: Deps>(deps: D, compute: impl FnOnce() -> T) -> Memo<T>;
pub fn use_ref<T: 'static>(init: impl FnOnce() -> T) -> Ref<T>;
pub fn use_context<T: Clone + 'static>() -> Option<T>;

// Фаза 3:
pub fn use_transition() -> (bool, impl Fn(impl FnOnce()));
pub fn use_deferred_value<T: Clone>(value: T) -> T;
```

Все hooks хранят состояние в `Vec<Box<dyn Any>>` внутри `ScopeState`,
индексируются по порядку вызова (debug-assert на rules of hooks).

### 4.6. `kou-tui` — первый рендерер

```rust
pub struct TuiRenderer {
    nodes:    SlotMap<TuiNodeId, TuiNode>,
    taffy:    TaffyTree<TuiNodeId>,
    listeners: FxHashMap<(TuiNodeId, EventKind), ()>,

    focused:    Option<TuiNodeId>,
    hovered:    Option<TuiNodeId>,
    last_press: Option<(TuiNodeId, MouseButton)>,  // для синтеза Click

    event_tx:   mpsc::Sender<DomEvent>,
    terminal:   Terminal<CrosstermBackend<Stdout>>,
}

struct TuiNode {
    tag:      ElementTag,
    style:    kou_style::Style,
    text:     Option<String>,
    taffy_id: NodeId,
    parent:   Option<TuiNodeId>,
}

impl Renderer for TuiRenderer {
    type NodeId = TuiNodeId;

    fn apply_mutations(&mut self, muts: &[Mutation<Self::NodeId>]) {
        for m in muts { /* CreateElement → taffy.new_leaf, ... */ }
    }

    fn run(mut self, root: Element, scheduler: Scheduler) {
        loop {
            // 1) опрос терминальных событий
            if event::poll(Duration::from_millis(16))? {
                match event::read()? {
                    Event::Mouse(me) => {
                        let target = self.hit_test(me.column, me.row);
                        // синтезируем PointerDown/Up/Move/Enter/Leave/Click
                        self.translate_mouse(me, target);
                    }
                    Event::Key(ke) => {
                        let target = self.focused.unwrap_or(self.root);
                        self.event_tx.send(translate_key(ke, target))?;
                    }
                    _ => {}
                }
            }
            // 2) даём ядру обработать события и сформировать мутации
            scheduler.tick(&mut self);
            // 3) layout + paint, если дерево грязное
            if self.dirty {
                self.taffy.compute_layout(self.root_taffy,
                    AvailableSpace::Definite(...))?;
                self.paint();
            }
        }
    }
}
```

**Hit-testing**: DFS по `taffy`-дереву (с учётом z-order и `position:
absolute`), ищем самый глубокий узел, чей rect содержит `(col, row)`.

**Painter**: обход layout-tree, для каждого узла рисуем background-rect и
текст через `ratatui::buffer::Buffer` либо напрямую через `crossterm::queue!`.

## 5. Дизайн API (то, что увидит пользователь)

```rust
use kou_ui::prelude::*;

fn counter() -> Element {
    let (count, set_count) = use_state(|| 0i32);

    div()
        .style(Style::flex_row().gap(1))
        .child(button()
            .on_click({
                let set_count = set_count.clone();
                move |_| set_count.update(|n| *n -= 1)
            })
            .child(text("-")))
        .child(text(format!("{count}")))
        .child(button()
            .on_click(move |_| set_count.update(|n| *n += 1))
            .child(text("+")))
        .build()
}

fn main() {
    #[cfg(feature = "tui")]    kou_ui::tui::launch(counter);
    #[cfg(feature = "web")]    kou_ui::web::launch(counter);
    #[cfg(feature = "native")] kou_ui::native::launch(counter);
}
```

Этот же код запускается на трёх платформах. На этапе 5 появится макрос
и можно будет писать:

```rust
#[component]
fn Counter() -> Element {
    let mut count = use_signal(|| 0i32);
    rsx! {
        div { style: "flex-direction: row; gap: 1;",
            button { onclick: move |_| count -= 1, "-" }
            "{count}"
            button { onclick: move |_| count += 1, "+" }
        }
    }
}
```

## 6. Маппинг React → kou-ui

| React | kou-core | Файл |
|---|---|---|
| `React.createElement` | `Element::Host { tag, props, children, key }` | `element.rs` |
| `Fiber` JS-объект | `struct Fiber` в `SlotMap<FiberId, Fiber>` | `fiber/mod.rs` |
| `current` ↔ `workInProgress` | Двойная буферизация: 2 root-а в одной арене + `alternate: Option<FiberId>` | `fiber/arena.rs` |
| `beginWork(fiber)` | `fn begin_work(&mut self, id: FiberId) -> Option<FiberId>` (возвращает первого ребёнка) | `reconciler/begin_work.rs` |
| `completeWork(fiber)` + bubble flags | `fn complete_work(&mut self, id: FiberId)` | `reconciler/complete_work.rs` |
| FiberTag (Function/Host/...) | `enum FiberKind { Host { tag }, Function { fn_ptr }, Fragment, Text, Suspense, ErrorBoundary }` | `fiber/mod.rs` |
| `flags`, `subtreeFlags` | `bitflags struct FiberFlags: u32 { PLACEMENT, UPDATE, DELETION, ... }` | `fiber/mod.rs` |
| Lanes (31-bit) | `bitflags struct Lane: u32` | `scheduler/lanes.rs` |
| `MessageChannel.postMessage` для yield | `tokio::task::yield_now()` (native), `gloo_timers` (web), no-op (TUI MVP) | `scheduler/runtime.rs` |
| `setState` batching | `mpsc::UnboundedSender<UpdateMsg>` + drain в начале тика | `scheduler/mod.rs` |
| Hooks linked list | `Vec<Box<dyn Any>>`, индекс по порядку вызова | `hooks_storage.rs` |
| `useState` | Hook-slot, сеттер триггерит `mark_dirty(scope_id)` | `kou-hooks/use_state.rs` |
| `useEffect` | Очередь после-commit-эффектов | `kou-hooks/use_effect.rs` |
| `useMemo` / `React.memo` | `PartialEq` на props + кэш в hook-slot | `kou-hooks/use_memo.rs` |
| `useRef` | `Rc<Cell<Option<T>>>` или `Rc<RefCell<T>>` | `kou-hooks/use_ref.rs` |
| `createContext` / `useContext` | `FxHashMap<TypeId, Box<dyn Any>>` в `ScopeState`, наследование вверх | `context.rs` |
| ReactDOM.render | `Renderer::run(root, scheduler)` | `kou-renderer` |
| Reconciler diff keyed | `FxHashMap<Key, FiberId>` + LIS (опционально) | `reconciler/diff_keyed.rs` |
| Reconciler diff unkeyed | front-to-front zip + drain хвоста | `reconciler/diff_unkeyed.rs` |
| Synthetic events | `enum DomEvent` в `kou-events` | `kou-events` |

## 7. Roadmap по фазам

### Фаза 0 — Скелет проекта (1-2 дня)

- [ ] Превратить `kou-ui` в workspace, создать crate-ы из раздела 3
- [ ] Базовые типы: `FiberId`, `ScopeId`, `HostNodeId`, `Element`, `Mutation<Id>`
- [ ] `NoOpRenderer` для юнит-тестов ядра
- [ ] CI: `cargo build`, `cargo test`, `cargo clippy -- -D warnings`

### Фаза 1 — Synchronous MVP (TUI counter работает)

- [ ] `kou-core`: synchronous `begin_work` / `complete_work`, единый корень
- [ ] `kou-core`: diff_unkeyed (front-to-front)
- [ ] `kou-core`: scope state, hooks storage (без concurrent)
- [ ] `kou-core`: commit phase, отдаём `Vec<Mutation>` рендереру
- [ ] `kou-hooks`: `use_state`, `use_effect` (минимум)
- [ ] `kou-events`: `DomEvent`, `PointerKind`, `KeyKind`
- [ ] `kou-style`: минимум (`width/height/flex_*/color/background`)
- [ ] `kou-layout`: wrapper над `taffy`
- [ ] `kou-tui`: рендерер, hit-test, синтез Click
- [ ] **DoD**: `examples/counter` запускается в терминале, кнопки кликаются

### Фаза 2 — Production-ready core

- [ ] `kou-core`: diff_keyed (FxHashMap-based)
- [ ] `kou-core`: правильный effect-list (PLACEMENT/UPDATE/DELETION с
      bubble-up subtreeFlags)
- [ ] `kou-core`: проверка hook-order (debug-assert)
- [ ] `kou-hooks`: `use_memo`, `use_ref`, `use_context`
- [ ] `kou-core`: error handling (panic в компоненте не валит весь VDOM)
- [ ] Бенчи: js-framework-benchmark стиль (TUI-эквивалент)
- [ ] `examples/todo` с keyed списком

### Фаза 3 — Concurrent mode (lanes)

- [ ] `kou-scheduler`: `bitflags Lane: u32`, `pendingLanes` атомик
- [ ] `kou-scheduler`: priority queue (`BinaryHeap<ScheduledTask>`)
- [ ] `kou-scheduler`: time-slicing — `should_yield()` по `Instant`
- [ ] `kou-scheduler`: async runtime adapter (`tokio` + `wasm-bindgen-futures`)
- [ ] `kou-scheduler`: preemption через `CancellationToken`
- [ ] `kou-scheduler`: automatic batching
- [ ] `kou-hooks`: `use_transition`, `use_deferred_value`
- [ ] `kou-signals`: fine-grained reactive primitives (опт-ин)
- [ ] **DoD**: long render не блокирует TUI input

### Фаза 4 — Web renderer + Suspense

- [ ] `kou-web`: рендерер на `web-sys` + `wasm-bindgen`
- [ ] `kou-web`: event-listeners + унифицированные `DomEvent`
- [ ] `kou-core`: `<Suspense fallback>`
- [ ] `kou-core`: `<ErrorBoundary>`
- [ ] `kou-core`: async-компоненты
- [ ] `examples/async-data` (fetch + Suspense)
- [ ] **DoD**: тот же `counter`/`todo` собирается в wasm и работает в браузере

### Фаза 5 — Макрос rsx!

- [ ] `kou-macro`: парсер RSX (адаптировать `dioxus-rsx`-style)
- [ ] `kou-macro`: codegen в builder API
- [ ] `kou-macro`: `#[component]` атрибут
- [ ] Шаблоны (templates): статические части RSX → const, диффится только динамика
- [ ] Перевести `examples/*` на rsx!

### Фаза 6 — Native renderer

- [ ] `kou-native`: интеграция `winit` + `vello` (или `tiny-skia` для CPU)
- [ ] `kou-native`: text shaping (`parley` / `cosmic-text`)
- [ ] `kou-native`: focus management + accessibility (`accesskit`)
- [ ] `kou-native`: clipboard, file dialogs
- [ ] **DoD**: тот же код запускается нативно через GPU

### Фаза 7 — Polish & ecosystem

- [ ] SSR + hydration
- [ ] Router (`kou-router`)
- [ ] Devtools (component tree inspector через накладной TUI или HTTP)
- [ ] Hot-reload (для dev)

## 8. Зависимости (планируемые)

| Crate | Зачем |
|---|---|
| `slotmap` | арена для fiber/scope/host-node |
| `rustc-hash` | быстрый `FxHashMap` для key-diff и контекста |
| `bitflags` | `Lane`, `FiberFlags` |
| `taffy` | layout (flex/grid/block) для TUI/native |
| `tokio` (native/tui) | async runtime |
| `wasm-bindgen-futures` (web) | wasm async runtime |
| `tokio-util` | `CancellationToken` для preemption |
| `crossterm` (TUI) | терминальный ввод/вывод |
| `ratatui` (TUI) | painting helpers (опционально, можно напрямую crossterm) |
| `web-sys`, `wasm-bindgen` (web) | DOM bindings |
| `winit` (native) | window/event loop |
| `vello`, `wgpu` (native) | GPU painter |
| `parley` / `cosmic-text` (native) | text shaping |
| `accesskit` (native) | accessibility |
| `syn`, `quote`, `proc-macro2` | macro (Фаза 5) |
| `anyhow` / `thiserror` | errors |

## 9. Правила и конвенции

1. `kou-core` НЕ должен зависеть от `web-sys`, `winit`, `crossterm`,
   `ratatui`, `vello`. Только от `kou-renderer` (trait).
2. Все публичные API — `#[non_exhaustive]` на enum-ах где это уместно
   (для совместимости при добавлении вариантов).
3. Linked-list через индексы в `SlotMap`, никогда не `Rc<RefCell<Fiber>>`.
4. Mutations всегда формируются батчем, никаких per-node syscall-ов в
   рендер-цикле.
5. Один и тот же пример (`counter`, `todo`) должен запускаться на всех
   реализованных рендерерах — это smoke-test для портабельности.
6. Каждая фаза заканчивается рабочим демо (Definition of Done).
7. Stage rust-comments: `///` только на публичном API, инлайн-комменты —
   только для нетривиальных решений (рефактор > коммент).

## 10. Глоссарий

| Термин | Значение |
|---|---|
| **Fiber** | Узел в реконсайлере, представляющий компонент/host-узел/fragment |
| **Scope** | Состояние экземпляра компонента (props, hooks, context) |
| **WIP-tree** | Work-in-progress дерево, строится в render phase |
| **Current tree** | Дерево, отрисованное на экране сейчас |
| **Alternate** | Указатель fiber-а на его двойник в другом дереве |
| **Lane** | Один бит в 31-битной маске приоритета (sync/default/transition/idle) |
| **Mutation** | Атомарная операция над host-деревом (CreateElement/SetAttr/...) |
| **Host node** | Конкретный узел в платформе (DOM-узел, TUI-rect, native-view) |
| **Synthetic event** | Унифицированный `DomEvent`, синтезированный рендерером |
| **Suspense boundary** | Узел, который рендерит fallback пока async ребёнок не готов |

## 11. Чек-лист первой сессии разработки

После одобрения этого плана делаем по порядку:

1. Превратить корень в workspace + создать пустые crate-ы
2. Прописать минимальный `Cargo.toml` для каждого crate-а
3. `kou-renderer`: трейт + типы (без реализаций)
4. `kou-events`: enum-ы
5. `kou-core`: `Element`, `FiberId`, `Fiber`, пустой реконсайлер
6. `kou-tui`: skeleton — открыть терминал, считать одно событие, закрыть
7. Smoke-test: `cargo build --workspace` зелёный

Дальше — Фаза 1 по шагам.
