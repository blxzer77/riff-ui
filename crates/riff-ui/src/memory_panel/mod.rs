//! riff-uiux `MemoryPanel`: grouped, editable assistant memories with a master
//! "Use memory" switch, category radio filters, inline search, edit/pause/forget
//! row actions with timed Undo on the bottom tray, and a "+ New memory" form.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::Switch as BaseSwitch;
use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, CursorStyle, Edges, ElementId, Entity,
    FocusHandle, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, TestSupportExt as _, Window,
    canvas, div, font, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    DEFAULT_MAX_HEIGHT, DEFAULT_UNDO_FOR, HIDE_COUNTS_BP, HIDE_SWITCH_LABEL_BP, Look, MAX_WIDTH,
};

const DEFAULT_TITLE: &str = "Memory";
const DEFAULT_ADDED_SOURCE: &str = "You added";
const OFF_NOTE_TEXT: &str =
    "The assistant won't use or save memories in new chats. Nothing here is deleted.";

/// One memory entry displayed in [`MemoryPanel`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub id: SharedString,
    pub text: SharedString,
    pub category: SharedString,
    pub source: Option<SharedString>,
    pub date: Option<SharedString>,
    pub paused: bool,
}

impl Memory {
    pub fn new(
        id: impl Into<SharedString>,
        text: impl Into<SharedString>,
        category: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            category: category.into(),
            source: None,
            date: None,
            paused: false,
        }
    }

    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        let s = source.into();
        self.source = (!s.is_empty()).then_some(s);
        self
    }

    pub fn date(mut self, date: impl Into<SharedString>) -> Self {
        let d = date.into();
        self.date = (!d.is_empty()).then_some(d);
        self
    }

    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }
}

/// Callback invoked when a [`MemoryAction`] button is clicked.
pub type MemoryActionHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Optional bottom-right tray button shown when no Undo banner is active.
#[derive(Clone)]
pub struct MemoryAction {
    pub label: SharedString,
    pub on_click: MemoryActionHandler,
}

impl MemoryAction {
    pub fn new(
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            on_click: Rc::new(on_click),
        }
    }
}

pub type MemoriesChangeHandler = Rc<dyn Fn(&[Memory], &mut Window, &mut App) + 'static>;
pub type MemoryHandler = Rc<dyn Fn(&Memory, &mut Window, &mut App) + 'static>;
pub type EditHandler = Rc<dyn Fn(&str, &str, &mut Window, &mut App) + 'static>;
pub type PauseHandler = Rc<dyn Fn(&str, bool, &mut Window, &mut App) + 'static>;
pub type ForgetHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type EnabledChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;

/// Deterministic overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct MemoryPanelPin {
    pub hovered_id: Option<SharedString>,
    pub editing_id: Option<SharedString>,
    pub adding: Option<bool>,
    pub search_open: Option<bool>,
    pub new_draft: Option<SharedString>,
    pub edit_draft: Option<SharedString>,
}

/// Resolves category order from optional explicit `categories` plus appearance order in `memories`.
pub fn resolve_categories(
    explicit: Option<&[SharedString]>,
    memories: &[Memory],
) -> Vec<SharedString> {
    let mut out = Vec::new();
    if let Some(cats) = explicit {
        for cat in cats {
            if !cat.is_empty() && !out.contains(cat) {
                out.push(cat.clone());
            }
        }
    }
    for mem in memories {
        if !mem.category.is_empty() && !out.contains(&mem.category) {
            out.push(mem.category.clone());
        }
    }
    out
}

/// Filters `memories` by optional active category and case-insensitive search query.
pub fn filter_memories<'a>(
    memories: &'a [Memory],
    active_category: Option<&str>,
    query: &str,
) -> Vec<&'a Memory> {
    let q = query.trim().to_lowercase();
    memories
        .iter()
        .filter(|m| {
            if let Some(cat) = active_category
                && m.category.as_ref() != cat
            {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            m.text.to_lowercase().contains(&q)
                || m.category.to_lowercase().contains(&q)
                || m.source
                    .as_deref()
                    .is_some_and(|s| s.to_lowercase().contains(&q))
        })
        .collect()
}

/// Groups `filtered` memories into non-empty sections ordered by `categories`.
pub fn group_by_category<'a>(
    filtered: &[&'a Memory],
    categories: &[SharedString],
) -> Vec<(SharedString, Vec<&'a Memory>)> {
    let mut groups = Vec::new();
    for cat in categories {
        let items: Vec<&'a Memory> = filtered
            .iter()
            .copied()
            .filter(|m| &m.category == cat)
            .collect();
        if !items.is_empty() {
            groups.push((cat.clone(), items));
        }
    }
    groups
}

/// Joins optional `source` and `date` with `" · "`.
pub fn format_memory_meta(source: Option<&str>, date: Option<&str>) -> Option<String> {
    match (
        source.filter(|s| !s.is_empty()),
        date.filter(|d| !d.is_empty()),
    ) {
        (Some(s), Some(d)) => Some(format!("{s} \u{00b7} {d}")),
        (Some(s), None) => Some(s.to_owned()),
        (None, Some(d)) => Some(d.to_owned()),
        (None, None) => None,
    }
}

/// Returns the empty-state copy matching upstream `memory-panel.tsx`.
pub fn empty_state_message(total_count: usize, query: &str) -> String {
    if total_count == 0 {
        "Nothing remembered yet".to_owned()
    } else if !query.trim().is_empty() {
        format!("No memory mentions \u{201c}{}\u{201d}", query.trim())
    } else {
        "No memories here".to_owned()
    }
}

/// Singular/plural memory noun.
pub fn plural_memories(n: usize) -> &'static str {
    if n == 1 { "memory" } else { "memories" }
}

struct ForgottenEntry {
    memory: Memory,
    index: usize,
}

struct MemoryPanelState {
    initialized: bool,
    inner_memories: Vec<Memory>,
    inner_enabled: bool,
    active_category: Option<SharedString>,
    search_open: bool,
    search_query: SharedString,
    hovered_id: Option<SharedString>,
    editing_id: Option<SharedString>,
    edit_draft: SharedString,
    adding: bool,
    new_draft: SharedString,
    new_category: Option<SharedString>,
    forgotten: Option<ForgottenEntry>,
    next_seq: usize,
    root_width: Cell<Pixels>,
    // Latest synced props for input PressEnter handlers
    controlled_memories: bool,
    latest_memories: Vec<Memory>,
    latest_added_source: SharedString,
    latest_default_category: SharedString,
    on_change: Option<MemoriesChangeHandler>,
    on_add: Option<MemoryHandler>,
    on_edit: Option<EditHandler>,
    // Input entities
    search_input: Entity<InputState>,
    edit_input: Entity<InputState>,
    new_input: Entity<InputState>,
    suppress_search: Rc<Cell<bool>>,
    suppress_edit: Rc<Cell<bool>>,
    suppress_new: Rc<Cell<bool>>,
    // Focus handles
    switch_focus: FocusHandle,
    search_open_focus: FocusHandle,
    search_close_focus: FocusHandle,
    new_open_focus: FocusHandle,
    new_cancel_focus: FocusHandle,
    new_save_focus: FocusHandle,
    edit_cancel_focus: FocusHandle,
    edit_save_focus: FocusHandle,
    undo_focus: FocusHandle,
    action_focus: FocusHandle,
    chip_focuses: HashMap<SharedString, FocusHandle>,
    item_focuses: HashMap<String, FocusHandle>,
    _undo_task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl MemoryPanelState {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Search memories");
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("Search memories".into()))
                    .with_value_exposed(true),
            );
            s
        });
        let edit_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Edit memory");
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("Edit memory".into()))
                    .with_value_exposed(true),
            );
            s
        });
        let new_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx)
                .placeholder("Something the assistant should remember\u{2026}");
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("New memory text".into()))
                    .with_value_exposed(true),
            );
            s
        });

        let suppress_search = Rc::new(Cell::new(false));
        let suppress_edit = Rc::new(Cell::new(false));
        let suppress_new = Rc::new(Cell::new(false));

        let ss = suppress_search.clone();
        let sub_search = cx.subscribe_in(
            &search_input,
            window,
            move |this, inp, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) && !ss.get() {
                    this.search_query = inp.read(cx).value();
                    cx.notify();
                }
            },
        );

        let se = suppress_edit.clone();
        let sub_edit = cx.subscribe_in(
            &edit_input,
            window,
            move |this, inp, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change if !se.get() => {
                    this.edit_draft = inp.read(cx).value();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.commit_edit(window, cx);
                }
                _ => {}
            },
        );

        let sn = suppress_new.clone();
        let sub_new = cx.subscribe_in(
            &new_input,
            window,
            move |this, inp, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change if !sn.get() => {
                    this.new_draft = inp.read(cx).value();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.commit_new(window, cx);
                }
                _ => {}
            },
        );

        Self {
            initialized: false,
            inner_memories: Vec::new(),
            inner_enabled: true,
            active_category: None,
            search_open: false,
            search_query: SharedString::default(),
            hovered_id: None,
            editing_id: None,
            edit_draft: SharedString::default(),
            adding: false,
            new_draft: SharedString::default(),
            new_category: None,
            forgotten: None,
            next_seq: 1,
            root_width: Cell::new(MAX_WIDTH),
            controlled_memories: false,
            latest_memories: Vec::new(),
            latest_added_source: DEFAULT_ADDED_SOURCE.into(),
            latest_default_category: "General".into(),
            on_change: None,
            on_add: None,
            on_edit: None,
            search_input,
            edit_input,
            new_input,
            suppress_search,
            suppress_edit,
            suppress_new,
            switch_focus: cx.focus_handle(),
            search_open_focus: cx.focus_handle(),
            search_close_focus: cx.focus_handle(),
            new_open_focus: cx.focus_handle(),
            new_cancel_focus: cx.focus_handle(),
            new_save_focus: cx.focus_handle(),
            edit_cancel_focus: cx.focus_handle(),
            edit_save_focus: cx.focus_handle(),
            undo_focus: cx.focus_handle(),
            action_focus: cx.focus_handle(),
            chip_focuses: HashMap::new(),
            item_focuses: HashMap::new(),
            _undo_task: None,
            _subs: vec![sub_search, sub_edit, sub_new],
        }
    }

    fn set_search_value(&mut self, val: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.search_query = val.clone();
        self.suppress_search.set(true);
        self.search_input
            .update(cx, |s, cx| s.set_value(val, window, cx));
        self.suppress_search.set(false);
    }

    fn set_edit_value(&mut self, val: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_draft = val.clone();
        self.suppress_edit.set(true);
        self.edit_input
            .update(cx, |s, cx| s.set_value(val, window, cx));
        self.suppress_edit.set(false);
    }

    fn set_new_value(&mut self, val: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.new_draft = val.clone();
        self.suppress_new.set(true);
        self.new_input
            .update(cx, |s, cx| s.set_value(val, window, cx));
        self.suppress_new.set(false);
    }

    fn chip_focus(&mut self, key: &SharedString, cx: &mut Context<Self>) -> FocusHandle {
        self.chip_focuses
            .entry(key.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    fn item_focus(&mut self, key: String, cx: &mut Context<Self>) -> FocusHandle {
        self.item_focuses
            .entry(key)
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    fn current_list(&self) -> Vec<Memory> {
        if self.controlled_memories {
            self.latest_memories.clone()
        } else {
            self.inner_memories.clone()
        }
    }

    fn commit_list(&mut self, next: Vec<Memory>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.controlled_memories {
            self.inner_memories = next.clone();
        }
        if let Some(cb) = self.on_change.clone() {
            cb(&next, window, cx);
        }
        cx.notify();
    }

    fn commit_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(eid) = self.editing_id.clone() else {
            return;
        };
        let trimmed = self.edit_draft.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let mut next = self.current_list();
        if let Some(item) = next.iter_mut().find(|m| m.id == eid) {
            item.text = trimmed.clone().into();
        }
        self.editing_id = None;
        self.set_edit_value(SharedString::default(), window, cx);
        if let Some(cb) = self.on_edit.clone() {
            cb(eid.as_ref(), &trimmed, window, cx);
        }
        self.commit_list(next, window, cx);
    }

    fn commit_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let trimmed = self.new_draft.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let cat = self
            .new_category
            .clone()
            .unwrap_or_else(|| self.latest_default_category.clone());
        let id = SharedString::from(format!("mem-new-{}", self.next_seq));
        self.next_seq += 1;
        let created = Memory::new(id, trimmed, cat)
            .source(self.latest_added_source.clone())
            .date("Just now");
        let mut next = self.current_list();
        next.insert(0, created.clone());
        self.adding = false;
        self.set_new_value(SharedString::default(), window, cx);
        if let Some(cb) = self.on_add.clone() {
            cb(&created, window, cx);
        }
        self.commit_list(next, window, cx);
    }
}

/// Interactive assistant memory management panel matching riff-uiux `MemoryPanel`.
#[derive(IntoElement)]
pub struct MemoryPanel {
    id: ElementId,
    memories: Vec<Memory>,
    on_change: Option<MemoriesChangeHandler>,
    on_add: Option<MemoryHandler>,
    on_edit: Option<EditHandler>,
    on_pause: Option<PauseHandler>,
    on_forget: Option<ForgetHandler>,
    on_restore: Option<MemoryHandler>,
    enabled: Option<bool>,
    default_enabled: bool,
    on_enabled_change: Option<EnabledChangeHandler>,
    categories: Option<Vec<SharedString>>,
    title: SharedString,
    max_height: Pixels,
    undo_for: Duration,
    added_source: SharedString,
    action: Option<MemoryAction>,
    width: Option<Pixels>,
    pin: Option<MemoryPanelPin>,
}

impl MemoryPanel {
    pub fn new(id: impl Into<ElementId>, memories: impl IntoIterator<Item = Memory>) -> Self {
        Self {
            id: id.into(),
            memories: memories.into_iter().collect(),
            on_change: None,
            on_add: None,
            on_edit: None,
            on_pause: None,
            on_forget: None,
            on_restore: None,
            enabled: None,
            default_enabled: true,
            on_enabled_change: None,
            categories: None,
            title: DEFAULT_TITLE.into(),
            max_height: DEFAULT_MAX_HEIGHT,
            undo_for: DEFAULT_UNDO_FOR,
            added_source: DEFAULT_ADDED_SOURCE.into(),
            action: None,
            width: None,
            pin: None,
        }
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&[Memory], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn on_add(mut self, handler: impl Fn(&Memory, &mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(handler));
        self
    }

    pub fn on_edit(
        mut self,
        handler: impl Fn(&str, &str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_edit = Some(Rc::new(handler));
        self
    }

    pub fn on_pause(
        mut self,
        handler: impl Fn(&str, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_pause = Some(Rc::new(handler));
        self
    }

    pub fn on_forget(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_forget = Some(Rc::new(handler));
        self
    }

    pub fn on_restore(
        mut self,
        handler: impl Fn(&Memory, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_restore = Some(Rc::new(handler));
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = Some(enabled);
        self
    }

    pub fn default_enabled(mut self, enabled: bool) -> Self {
        self.default_enabled = enabled;
        self
    }

    pub fn on_enabled_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_enabled_change = Some(Rc::new(handler));
        self
    }

    pub fn categories(
        mut self,
        categories: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.categories = Some(categories.into_iter().map(Into::into).collect());
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let t = title.into();
        if !t.is_empty() {
            self.title = t;
        }
        self
    }

    pub fn max_height(mut self, height: Pixels) -> Self {
        self.max_height = height.max(px(120.));
        self
    }

    pub fn undo_for(mut self, duration: Duration) -> Self {
        self.undo_for = duration;
        self
    }

    pub fn added_source(mut self, source: impl Into<SharedString>) -> Self {
        let s = source.into();
        if !s.is_empty() {
            self.added_source = s;
        }
        self
    }

    pub fn action(mut self, action: MemoryAction) -> Self {
        self.action = Some(action);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: MemoryPanelPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for MemoryPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_controlled_memories = self.on_change.is_some();
        let is_controlled_enabled = self.enabled.is_some();

        let state: Entity<MemoryPanelState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            MemoryPanelState::new,
        );

        let editor_style = InputEditorStyle {
            foreground: look.ink,
            muted_foreground: look.muted,
            caret: look.ink,
            selection: look.focus.opacity(0.22),
            ..Default::default()
        };

        let (
            memories,
            inner_enabled,
            active_category,
            search_open_state,
            search_query,
            hovered_state,
            editing_state,
            adding_state,
            new_draft,
            new_category,
            forgotten_snapshot,
            measured_w,
            search_input,
            edit_input,
            new_input,
            switch_focus,
            search_open_focus,
            search_close_focus,
            new_open_focus,
            new_cancel_focus,
            new_save_focus,
            edit_cancel_focus,
            edit_save_focus,
            undo_focus,
            action_focus,
        ) = state.update(cx, |s, cx| {
            if !s.initialized {
                s.inner_memories = self.memories.clone();
                s.inner_enabled = self.default_enabled;
                s.initialized = true;
            }
            s.controlled_memories = is_controlled_memories;
            s.latest_memories = self.memories.clone();
            s.latest_added_source = self.added_source.clone();
            s.on_change = self.on_change.clone();
            s.on_add = self.on_add.clone();
            s.on_edit = self.on_edit.clone();

            for inp in [&s.search_input, &s.edit_input, &s.new_input] {
                let style = editor_style.clone();
                inp.update(cx, |i, _| {
                    i.set_editor_paddings(Edges::all(px(0.)));
                    i.set_editor_style(style);
                });
            }

            if let Some(nd) = &pin.new_draft
                && s.new_draft != *nd
            {
                s.set_new_value(nd.clone(), window, cx);
            }
            if let Some(ed) = &pin.edit_draft
                && s.edit_draft != *ed
            {
                s.set_edit_value(ed.clone(), window, cx);
            }

            let list = if is_controlled_memories {
                self.memories.clone()
            } else {
                s.inner_memories.clone()
            };
            let cats = resolve_categories(self.categories.as_deref(), &list);
            s.latest_default_category = cats
                .first()
                .cloned()
                .unwrap_or_else(|| SharedString::from("General"));

            (
                list,
                s.inner_enabled,
                s.active_category.clone(),
                s.search_open,
                s.search_query.clone(),
                s.hovered_id.clone(),
                s.editing_id.clone(),
                s.adding,
                s.new_draft.clone(),
                s.new_category.clone(),
                s.forgotten.as_ref().map(|f| (f.memory.clone(), f.index)),
                self.width.unwrap_or_else(|| s.root_width.get()),
                s.search_input.clone(),
                s.edit_input.clone(),
                s.new_input.clone(),
                s.switch_focus.clone(),
                s.search_open_focus.clone(),
                s.search_close_focus.clone(),
                s.new_open_focus.clone(),
                s.new_cancel_focus.clone(),
                s.new_save_focus.clone(),
                s.edit_cancel_focus.clone(),
                s.edit_save_focus.clone(),
                s.undo_focus.clone(),
                s.action_focus.clone(),
            )
        });

        let is_enabled = self.enabled.unwrap_or(inner_enabled);
        let search_open = pin.search_open.unwrap_or(search_open_state);
        let hovered_id = pin.hovered_id.clone().or(hovered_state);
        let editing_id = pin.editing_id.clone().or(editing_state);
        let is_adding = pin.adding.unwrap_or(adding_state);

        let hide_chip_counts = measured_w < HIDE_COUNTS_BP;
        let hide_switch_label = measured_w < HIDE_SWITCH_LABEL_BP;

        let all_categories = resolve_categories(self.categories.as_deref(), &memories);
        let active_categories: Vec<(SharedString, usize)> = all_categories
            .iter()
            .filter_map(|cat| {
                let count = memories.iter().filter(|m| &m.category == cat).count();
                (count > 0).then(|| (cat.clone(), count))
            })
            .collect();

        let effective_category =
            active_category.filter(|cat| active_categories.iter().any(|(c, _)| c == cat));

        let filtered = filter_memories(
            &memories,
            effective_category.as_deref(),
            if search_open {
                search_query.as_ref()
            } else {
                ""
            },
        );
        let grouped = group_by_category(&filtered, &all_categories);

        let total_count = memories.len();
        let paused_count = memories.iter().filter(|m| m.paused).count();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_medium = tnum_font.clone();
        tnum_medium.weight = FontWeight::MEDIUM;

        // --- Header ---
        let st_sw = state.clone();
        let cb_en = self.on_enabled_change.clone();
        let master_switch = BaseSwitch::new((self.id.clone(), "enabled-switch"))
            .checked(is_enabled)
            .track_focus(&switch_focus)
            .accessibility_label("Use memory")
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(8.))
            .on_change(move |next_en, _, window, cx| {
                if !is_controlled_enabled {
                    st_sw.update(cx, |s, cx| {
                        s.inner_enabled = next_en;
                        cx.notify();
                    });
                }
                if let Some(cb) = &cb_en {
                    cb(next_en, window, cx);
                }
            })
            .when(!hide_switch_label, |sw| {
                sw.child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child("Use memory"),
                )
            })
            .child(
                div()
                    .flex_none()
                    .w(px(28.))
                    .h(px(16.))
                    .p(px(2.))
                    .rounded(px(8.))
                    .bg(if is_enabled { look.ink } else { look.track })
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .size(px(12.))
                            .rounded_full()
                            .bg(if is_enabled {
                                look.knob_on
                            } else {
                                look.knob_off
                            })
                            .ml(if is_enabled { px(12.) } else { px(0.) }),
                    ),
            );

        let header = div()
            .w_full()
            .h(px(48.))
            .pl(px(14.))
            .pr(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(13.5))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .min_w(px(20.))
                    .h(px(20.))
                    .px(px(6.))
                    .rounded(px(5.))
                    .bg(look.well)
                    .flex()
                    .items_center()
                    .justify_center()
                    .font(tnum_medium.clone())
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child(total_count.to_string()),
            )
            .child(div().flex_1())
            .child(master_switch);

        // --- Off note banner ---
        let off_note = (!is_enabled).then(|| {
            div()
                .mx(px(12.))
                .mb(px(10.))
                .py(px(8.))
                .px(px(10.))
                .rounded(px(10.))
                .bg(look.well)
                .flex()
                .items_start()
                .gap(px(8.))
                .child(div().mt(px(2.)).flex_none().child(icon_info(look.muted)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.text)
                        .child(OFF_NOTE_TEXT),
                )
        });

        // --- Filters / Search bar ---
        let filters_row = if search_open {
            let st_close = state.clone();
            let st_esc = state.clone();
            let scf_click = search_close_focus.clone();
            let hover_bg = look.hover;

            div()
                .w_full()
                .pt(px(0.))
                .pr(px(10.))
                .pb(px(10.))
                .pl(px(12.))
                .when(!is_enabled, |d| d.opacity(0.5))
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    if ev.keystroke.key == "escape" {
                        cx.stop_propagation();
                        st_esc.update(cx, |s, cx| {
                            s.search_open = false;
                            s.set_search_value(SharedString::default(), window, cx);
                            cx.notify();
                        });
                    }
                })
                .child(
                    div()
                        .w_full()
                        .h(px(26.))
                        .pl(px(8.))
                        .pr(px(4.))
                        .rounded(px(8.))
                        .bg(look.well)
                        .shadow(look.inset_line.clone())
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icon_search(look.muted))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.ink)
                                .child(Input::new(&search_input)),
                        )
                        .child(
                            div()
                                .id(ElementId::from((self.id.clone(), "search-close")))
                                .role(Role::Button)
                                .aria_label("Close search")
                                .test_support()
                                .track_focus(&search_close_focus)
                                .flex_none()
                                .size(px(20.))
                                .rounded(px(5.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor(CursorStyle::PointingHand)
                                .hover(move |s| s.bg(hover_bg))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    scf_click.focus(window, cx);
                                    st_close.update(cx, |s, cx| {
                                        s.search_open = false;
                                        s.set_search_value(SharedString::default(), window, cx);
                                        cx.notify();
                                    });
                                })
                                .child(icon_x(look.muted)),
                        ),
                )
        } else {
            let mut chips = div()
                .id(ElementId::from((self.id.clone(), "cat-radiogroup")))
                .role(Role::Group)
                .aria_label("Filter by category")
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(4.))
                .overflow_hidden();

            // "All" chip
            let all_active = effective_category.is_none();
            let all_focus =
                state.update(cx, |s, cx| s.chip_focus(&SharedString::from("__all"), cx));
            let all_focus_click = all_focus.clone();
            let st_all = state.clone();
            let well_bg = look.well;

            chips = chips.child(
                div()
                    .id(ElementId::from((self.id.clone(), "cat-all")))
                    .role(Role::Button)
                    .aria_label("All")
                    .test_support()
                    .track_focus(&all_focus)
                    .flex_none()
                    .h(px(26.))
                    .px(px(8.))
                    .rounded(px(8.))
                    .when(all_active, |d| {
                        d.bg(look.well)
                            .shadow(look.inset_line.clone())
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                    })
                    .when(!all_active, |d| {
                        d.text_color(look.muted).hover(move |s| s.bg(well_bg))
                    })
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        all_focus_click.focus(window, cx);
                        st_all.update(cx, |s, cx| {
                            s.active_category = None;
                            cx.notify();
                        });
                    })
                    .child("All")
                    .when(!hide_chip_counts, |d| {
                        d.child(
                            div()
                                .font(tnum_font.clone())
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .child(total_count.to_string()),
                        )
                    }),
            );

            for (idx, (cat, count)) in active_categories.iter().enumerate() {
                let is_active = effective_category.as_ref() == Some(cat);
                let cf = state.update(cx, |s, cx| s.chip_focus(cat, cx));
                let cf_click = cf.clone();
                let st_cat = state.clone();
                let cat_val = cat.clone();
                let w_bg = look.well;

                chips = chips.child(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("cat-{idx}"))))
                        .role(Role::Button)
                        .aria_label(cat.clone())
                        .test_support()
                        .track_focus(&cf)
                        .flex_none()
                        .h(px(26.))
                        .px(px(8.))
                        .rounded(px(8.))
                        .when(is_active, |d| {
                            d.bg(look.well)
                                .shadow(look.inset_line.clone())
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                        })
                        .when(!is_active, |d| {
                            d.text_color(look.muted).hover(move |s| s.bg(w_bg))
                        })
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            cf_click.focus(window, cx);
                            st_cat.update(cx, |s, cx| {
                                s.active_category = Some(cat_val.clone());
                                cx.notify();
                            });
                        })
                        .child(cat.clone())
                        .when(!hide_chip_counts, |d| {
                            d.child(
                                div()
                                    .font(tnum_font.clone())
                                    .text_size(px(11.5))
                                    .text_color(look.muted)
                                    .child(count.to_string()),
                            )
                        }),
                );
            }

            let sof_click = search_open_focus.clone();
            let st_open_s = state.clone();
            let w_bg = look.well;

            div()
                .w_full()
                .pt(px(0.))
                .pr(px(10.))
                .pb(px(10.))
                .pl(px(12.))
                .flex()
                .items_center()
                .gap(px(4.))
                .when(!is_enabled, |d| d.opacity(0.5))
                .child(chips)
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "search-open")))
                        .role(Role::Button)
                        .aria_label("Search memories")
                        .test_support()
                        .track_focus(&search_open_focus)
                        .flex_none()
                        .size(px(26.))
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .hover(move |s| s.bg(w_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            sof_click.focus(window, cx);
                            st_open_s.update(cx, |s, cx| {
                                s.search_open = true;
                                s.search_input.update(cx, |i, cx| i.focus(window, cx));
                                cx.notify();
                            });
                        })
                        .child(icon_search(look.muted)),
                )
        };

        // --- Scrollable grouped memory list ---
        let mut list = div()
            .id(ElementId::from((self.id.clone(), "list")))
            .role(Role::List)
            .aria_label("Memories")
            .w_full()
            .max_h(self.max_height)
            .overflow_y_scroll()
            .border_t_1()
            .border_color(look.line)
            .pt(px(2.))
            .px(px(6.))
            .pb(px(6.))
            .flex()
            .flex_col()
            .when(!is_enabled, |d| d.opacity(0.5));

        if grouped.is_empty() {
            let empty_msg = empty_state_message(
                total_count,
                if search_open {
                    search_query.as_ref()
                } else {
                    ""
                },
            );
            list = list.child(
                div()
                    .w_full()
                    .py(px(28.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(empty_msg),
            );
        } else {
            for (cat, items) in &grouped {
                list = list.child(
                    div()
                        .pt(px(10.))
                        .px(px(8.))
                        .pb(px(2.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child(cat.clone()),
                );

                for mem in items {
                    let is_editing = editing_id.as_ref() == Some(&mem.id);
                    let is_hovered = hovered_id.as_ref() == Some(&mem.id);

                    let st_hov = state.clone();
                    let mid_hov = mem.id.clone();

                    let item_content: AnyElement = if is_editing {
                        let ecf_click = edit_cancel_focus.clone();
                        let esf_click = edit_save_focus.clone();
                        let st_cancel = state.clone();
                        let st_save = state.clone();
                        let st_esc = state.clone();
                        let hov_bg = look.hover;

                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                                if ev.keystroke.key == "escape" {
                                    cx.stop_propagation();
                                    st_esc.update(cx, |s, cx| {
                                        s.editing_id = None;
                                        s.set_edit_value(SharedString::default(), window, cx);
                                        cx.notify();
                                    });
                                }
                            })
                            .child(
                                div()
                                    .w_full()
                                    .py(px(5.))
                                    .px(px(8.))
                                    .rounded(px(7.))
                                    .bg(look.card)
                                    .shadow(look.inset_line.clone())
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .text_color(look.ink)
                                    .child(Input::new(&edit_input)),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_end()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .id(ElementId::from((
                                                self.id.clone(),
                                                format!("edit-cancel-{}", mem.id),
                                            )))
                                            .role(Role::Button)
                                            .aria_label("Cancel edit")
                                            .test_support()
                                            .track_focus(&edit_cancel_focus)
                                            .h(px(26.))
                                            .px(px(9.))
                                            .rounded(px(7.))
                                            .flex()
                                            .items_center()
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.muted)
                                            .cursor(CursorStyle::PointingHand)
                                            .hover(move |s| s.bg(hov_bg))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(move |_, window, cx| {
                                                ecf_click.focus(window, cx);
                                                st_cancel.update(cx, |s, cx| {
                                                    s.editing_id = None;
                                                    s.set_edit_value(
                                                        SharedString::default(),
                                                        window,
                                                        cx,
                                                    );
                                                    cx.notify();
                                                });
                                            })
                                            .child("Cancel"),
                                    )
                                    .child(
                                        div()
                                            .id(ElementId::from((
                                                self.id.clone(),
                                                format!("edit-save-{}", mem.id),
                                            )))
                                            .role(Role::Button)
                                            .aria_label("Save edit")
                                            .test_support()
                                            .track_focus(&edit_save_focus)
                                            .h(px(26.))
                                            .px(px(10.))
                                            .rounded(px(7.))
                                            .bg(look.ink)
                                            .flex()
                                            .items_center()
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.on_ink)
                                            .cursor(CursorStyle::PointingHand)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(move |_, window, cx| {
                                                esf_click.focus(window, cx);
                                                st_save.update(cx, |s, cx| {
                                                    s.commit_edit(window, cx);
                                                });
                                            })
                                            .child("Save"),
                                    ),
                            )
                            .into_any_element()
                    } else {
                        let meta_text =
                            format_memory_meta(mem.source.as_deref(), mem.date.as_deref());

                        let edit_f =
                            state.update(cx, |s, cx| s.item_focus(format!("ed-{}", mem.id), cx));
                        let pause_f =
                            state.update(cx, |s, cx| s.item_focus(format!("pa-{}", mem.id), cx));
                        let forget_f =
                            state.update(cx, |s, cx| s.item_focus(format!("fg-{}", mem.id), cx));

                        let edit_f_click = edit_f.clone();
                        let pause_f_click = pause_f.clone();
                        let forget_f_click = forget_f.clone();

                        let st_ed = state.clone();
                        let mid_ed = mem.id.clone();
                        let mtext_ed = mem.text.clone();

                        let st_pa = state.clone();
                        let mid_pa = mem.id.clone();
                        let next_paused = !mem.paused;
                        let cb_pa = self.on_pause.clone();

                        let st_fg = state.clone();
                        let mid_fg = mem.id.clone();
                        let undo_dur = self.undo_for;
                        let cb_fg = self.on_forget.clone();

                        let hov_bg = look.hover;
                        let red_bg = look.red_bg;
                        let red_fg = look.red;

                        let actions_row = div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .opacity(if is_hovered { 1.0 } else { 0.0 })
                            .child(
                                div()
                                    .id(ElementId::from((
                                        self.id.clone(),
                                        format!("edit-{}", mem.id),
                                    )))
                                    .role(Role::Button)
                                    .aria_label(format!("Edit {}", mem.id))
                                    .test_support()
                                    .track_focus(&edit_f)
                                    .size(px(26.))
                                    .rounded(px(8.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(move |s| s.bg(hov_bg))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        edit_f_click.focus(window, cx);
                                        st_ed.update(cx, |s, cx| {
                                            s.adding = false;
                                            s.editing_id = Some(mid_ed.clone());
                                            s.set_edit_value(mtext_ed.clone(), window, cx);
                                            s.edit_input.update(cx, |i, cx| i.focus(window, cx));
                                            cx.notify();
                                        });
                                    })
                                    .child(icon_pencil(look.muted)),
                            )
                            .child(
                                div()
                                    .id(ElementId::from((
                                        self.id.clone(),
                                        format!("pause-{}", mem.id),
                                    )))
                                    .role(Role::Button)
                                    .aria_label(if mem.paused {
                                        format!("Resume {}", mem.id)
                                    } else {
                                        format!("Pause {}", mem.id)
                                    })
                                    .test_support()
                                    .track_focus(&pause_f)
                                    .size(px(26.))
                                    .rounded(px(8.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(move |s| s.bg(hov_bg))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        pause_f_click.focus(window, cx);
                                        st_pa.update(cx, |s, cx| {
                                            let mut next = s.current_list();
                                            if let Some(m) =
                                                next.iter_mut().find(|m| m.id == mid_pa)
                                            {
                                                m.paused = next_paused;
                                            }
                                            if let Some(cb) = &cb_pa {
                                                cb(mid_pa.as_ref(), next_paused, window, cx);
                                            }
                                            s.commit_list(next, window, cx);
                                        });
                                    })
                                    .child(if mem.paused {
                                        icon_play(look.muted)
                                    } else {
                                        icon_pause(look.muted)
                                    }),
                            )
                            .child(
                                div()
                                    .id(ElementId::from((
                                        self.id.clone(),
                                        format!("forget-{}", mem.id),
                                    )))
                                    .role(Role::Button)
                                    .aria_label(format!("Forget {}", mem.id))
                                    .test_support()
                                    .track_focus(&forget_f)
                                    .size(px(26.))
                                    .rounded(px(8.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(move |s| s.bg(red_bg).text_color(red_fg))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        forget_f_click.focus(window, cx);
                                        st_fg.update(cx, |s, cx| {
                                            let mut next = s.current_list();
                                            if let Some(idx) =
                                                next.iter().position(|m| m.id == mid_fg)
                                            {
                                                let removed = next.remove(idx);
                                                s.forgotten = Some(ForgottenEntry {
                                                    memory: removed,
                                                    index: idx,
                                                });
                                                if s.hovered_id.as_ref() == Some(&mid_fg) {
                                                    s.hovered_id = None;
                                                }
                                                let fid = mid_fg.clone();
                                                s._undo_task =
                                                    Some(cx.spawn(async move |weak, cx| {
                                                        cx.background_executor()
                                                            .timer(undo_dur)
                                                            .await;
                                                        let _ = weak.update(cx, |s, cx| {
                                                            if s.forgotten
                                                                .as_ref()
                                                                .is_some_and(|f| f.memory.id == fid)
                                                            {
                                                                s.forgotten = None;
                                                                cx.notify();
                                                            }
                                                        });
                                                    }));
                                                if let Some(cb) = &cb_fg {
                                                    cb(mid_fg.as_ref(), window, cx);
                                                }
                                                s.commit_list(next, window, cx);
                                            }
                                        });
                                    })
                                    .child(icon_trash(look.muted)),
                            );

                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .w_full()
                                    .text_size(px(13.))
                                    .line_height(px(19.))
                                    .text_color(if mem.paused { look.muted } else { look.ink })
                                    .child(mem.text.clone()),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .min_h(px(24.))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .when_some(meta_text, |d, txt| {
                                        d.child(
                                            div()
                                                .text_size(px(12.))
                                                .line_height(px(16.))
                                                .text_color(look.muted)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .child(txt),
                                        )
                                    })
                                    .when(mem.paused, |d| {
                                        d.child(
                                            div()
                                                .flex_none()
                                                .h(px(18.))
                                                .px(px(6.))
                                                .rounded(px(5.))
                                                .bg(look.tag_bg)
                                                .flex()
                                                .items_center()
                                                .text_size(px(11.5))
                                                .line_height(px(16.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.tag)
                                                .child("Paused"),
                                        )
                                    })
                                    .child(div().flex_1())
                                    .child(actions_row),
                            )
                            .into_any_element()
                    };

                    let item_box = div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("item-{}", mem.id),
                        )))
                        .role(Role::ListItem)
                        .aria_label(mem.text.clone())
                        .w_full()
                        .pt(px(6.))
                        .px(px(8.))
                        .pb(px(5.))
                        .rounded(px(10.))
                        .when(is_hovered || is_editing, |d| d.bg(look.well))
                        .on_hover(move |over, _, cx| {
                            st_hov.update(cx, |s, cx| {
                                if *over {
                                    if s.hovered_id.as_ref() != Some(&mid_hov) {
                                        s.hovered_id = Some(mid_hov.clone());
                                        cx.notify();
                                    }
                                } else if s.hovered_id.as_ref() == Some(&mid_hov) {
                                    s.hovered_id = None;
                                    cx.notify();
                                }
                            });
                        })
                        .child(item_content);

                    list = list.child(item_box);
                }
            }
        }

        // --- Bottom card section: "+ New memory" or inline form ---
        let new_cats: Vec<SharedString> = if all_categories.is_empty() {
            vec![SharedString::from("General")]
        } else {
            all_categories.clone()
        };
        let chosen_new_cat = new_category
            .filter(|c| new_cats.contains(c))
            .unwrap_or_else(|| new_cats[0].clone());

        let bottom_section = if is_adding {
            let ncf_click = new_cancel_focus.clone();
            let nsf_click = new_save_focus.clone();
            let st_cancel = state.clone();
            let st_save = state.clone();
            let st_esc = state.clone();
            let can_save = !new_draft.trim().is_empty();
            let hov_bg = look.hover;

            let mut cat_pills = div()
                .id(ElementId::from((self.id.clone(), "new-cats")))
                .role(Role::Group)
                .aria_label("New memory category")
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.));

            for (i, cat) in new_cats.iter().enumerate() {
                let selected = *cat == chosen_new_cat;
                let pill_f = state.update(cx, |s, cx| s.item_focus(format!("ncat-{i}"), cx));
                let pill_f_click = pill_f.clone();
                let st_pick = state.clone();
                let c_val = cat.clone();
                let h_bg = look.hover;

                cat_pills = cat_pills.child(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("new-cat-{i}"))))
                        .role(Role::Button)
                        .aria_label(format!("Category {cat}"))
                        .test_support()
                        .track_focus(&pill_f)
                        .h(px(24.))
                        .px(px(8.))
                        .rounded(px(7.))
                        .when(selected, |d| {
                            d.bg(look.card)
                                .shadow(look.inset_line.clone())
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                        })
                        .when(!selected, |d| {
                            d.text_color(look.muted).hover(move |s| s.bg(h_bg))
                        })
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            pill_f_click.focus(window, cx);
                            st_pick.update(cx, |s, cx| {
                                s.new_category = Some(c_val.clone());
                                cx.notify();
                            });
                        })
                        .child(cat.clone()),
                );
            }

            div()
                .w_full()
                .border_t_1()
                .border_color(look.line)
                .pt(px(6.))
                .px(px(6.))
                .pb(px(6.))
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    if ev.keystroke.key == "escape" {
                        cx.stop_propagation();
                        st_esc.update(cx, |s, cx| {
                            s.adding = false;
                            s.set_new_value(SharedString::default(), window, cx);
                            cx.notify();
                        });
                    }
                })
                .child(
                    div()
                        .w_full()
                        .pt(px(8.))
                        .px(px(8.))
                        .pb(px(6.))
                        .rounded(px(10.))
                        .bg(look.well)
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .w_full()
                                .py(px(5.))
                                .px(px(8.))
                                .rounded(px(7.))
                                .bg(look.card)
                                .shadow(look.inset_line.clone())
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.ink)
                                .child(Input::new(&new_input)),
                        )
                        .child(cat_pills)
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .id(ElementId::from((self.id.clone(), "new-cancel")))
                                        .role(Role::Button)
                                        .aria_label("Cancel new memory")
                                        .test_support()
                                        .track_focus(&new_cancel_focus)
                                        .h(px(26.))
                                        .px(px(9.))
                                        .rounded(px(7.))
                                        .flex()
                                        .items_center()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.muted)
                                        .cursor(CursorStyle::PointingHand)
                                        .hover(move |s| s.bg(hov_bg))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(move |_, window, cx| {
                                            ncf_click.focus(window, cx);
                                            st_cancel.update(cx, |s, cx| {
                                                s.adding = false;
                                                s.set_new_value(
                                                    SharedString::default(),
                                                    window,
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        })
                                        .child("Cancel"),
                                )
                                .child(
                                    div()
                                        .id(ElementId::from((self.id.clone(), "new-save")))
                                        .role(Role::Button)
                                        .aria_label("Save new memory")
                                        .test_support()
                                        .track_focus(&new_save_focus)
                                        .h(px(26.))
                                        .px(px(10.))
                                        .rounded(px(7.))
                                        .bg(look.ink)
                                        .when(!can_save, |d| d.opacity(0.4))
                                        .flex()
                                        .items_center()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.on_ink)
                                        .cursor(if can_save {
                                            CursorStyle::PointingHand
                                        } else {
                                            CursorStyle::Arrow
                                        })
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(move |_, window, cx| {
                                            nsf_click.focus(window, cx);
                                            if can_save {
                                                st_save.update(cx, |s, cx| {
                                                    s.commit_new(window, cx);
                                                });
                                            }
                                        })
                                        .child("Save"),
                                ),
                        ),
                )
        } else {
            let nof_click = new_open_focus.clone();
            let st_open_new = state.clone();
            let default_cat = chosen_new_cat.clone();
            let w_bg = look.well;

            div()
                .w_full()
                .border_t_1()
                .border_color(look.line)
                .pt(px(4.))
                .px(px(6.))
                .pb(px(6.))
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "new-open")))
                        .role(Role::Button)
                        .aria_label("New memory")
                        .test_support()
                        .track_focus(&new_open_focus)
                        .w_full()
                        .h(px(32.))
                        .px(px(8.))
                        .rounded(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .cursor(CursorStyle::PointingHand)
                        .hover(move |s| s.bg(w_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            nof_click.focus(window, cx);
                            st_open_new.update(cx, |s, cx| {
                                s.editing_id = None;
                                s.adding = true;
                                if s.new_category.is_none() {
                                    s.new_category = Some(default_cat.clone());
                                }
                                s.new_input.update(cx, |i, cx| i.focus(window, cx));
                                cx.notify();
                            });
                        })
                        .child(icon_plus(look.muted))
                        .child("New memory"),
                )
        };

        let card = div()
            .w_full()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(header)
            .when_some(off_note, |d, note| d.child(note))
            .child(filters_row)
            .child(list)
            .child(bottom_section);

        // --- Bottom tray footer ---
        let hovered_mem = hovered_id
            .as_ref()
            .and_then(|hid| memories.iter().find(|m| &m.id == hid));

        let caption_el: AnyElement = if let Some((ref fmem, _)) = forgotten_snapshot {
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(look.muted)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(format!("Forgot \u{201c}{}\u{201d}", fmem.text))
                .into_any_element()
        } else if editing_id.is_some() {
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(look.muted)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child("Enter to save \u{00b7} Esc to cancel")
                .into_any_element()
        } else if is_adding {
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(look.muted)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child("Pick a category \u{00b7} Enter to save")
                .into_any_element()
        } else if let Some(hm) = hovered_mem {
            let suffix = if !is_enabled {
                " \u{00b7} memory is off"
            } else if hm.paused {
                " \u{00b7} paused, not used in answers"
            } else {
                " \u{00b7} used in answers"
            };
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .overflow_hidden()
                .text_size(px(12.5))
                .line_height(px(18.))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(hm.category.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(suffix),
                )
                .into_any_element()
        } else if !is_enabled {
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(look.muted)
                .child("Memory is off")
                .into_any_element()
        } else {
            let rest = if paused_count > 0 {
                format!(
                    " {} \u{00b7} {paused_count} paused",
                    plural_memories(total_count)
                )
            } else {
                format!(" {}", plural_memories(total_count))
            };
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .text_size(px(12.5))
                .line_height(px(18.))
                .child(
                    div()
                        .flex_none()
                        .font(tnum_medium)
                        .text_color(look.ink)
                        .child(total_count.to_string()),
                )
                .child(
                    div()
                        .font(tnum_font)
                        .text_color(look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(rest),
                )
                .into_any_element()
        };

        let right_foot: Option<AnyElement> = if let Some((fmem, fidx)) = forgotten_snapshot {
            let uf_click = undo_focus.clone();
            let st_undo = state.clone();
            let cb_restore = self.on_restore.clone();
            let h_bg = look.well;

            Some(
                div()
                    .id(ElementId::from((self.id.clone(), "undo")))
                    .role(Role::Button)
                    .aria_label("Undo forget")
                    .test_support()
                    .track_focus(&undo_focus)
                    .flex_none()
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(9.))
                    .bg(look.card)
                    .shadow(look.undo_shadow.clone())
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(h_bg))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        uf_click.focus(window, cx);
                        st_undo.update(cx, |s, cx| {
                            let mut next = s.current_list();
                            let insert_at = fidx.min(next.len());
                            next.insert(insert_at, fmem.clone());
                            s.forgotten = None;
                            s._undo_task = None;
                            if let Some(cb) = &cb_restore {
                                cb(&fmem, window, cx);
                            }
                            s.commit_list(next, window, cx);
                        });
                    })
                    .child(icon_undo(look.ink))
                    .child("Undo")
                    .into_any_element(),
            )
        } else {
            self.action.map(|act| {
                let af_click = action_focus.clone();
                let h_bg = look.hover;
                let cb = act.on_click;
                div()
                    .id(ElementId::from((self.id.clone(), "tray-action")))
                    .role(Role::Button)
                    .aria_label(act.label.clone())
                    .test_support()
                    .track_focus(&action_focus)
                    .flex_none()
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.text)
                    .cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(h_bg))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        af_click.focus(window, cx);
                        cb(window, cx);
                    })
                    .child(act.label)
                    .child(icon_arrow_right(look.muted))
                    .into_any_element()
            })
        };

        let footer = div()
            .w_full()
            .min_h(px(38.))
            .pt(px(4.))
            .pr(px(4.))
            .pl(px(10.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(caption_el)
            .when_some(right_foot, |d, btn| d.child(btn));

        let st_measure = state;
        let measure_overlay = canvas(
            move |b, window, cx| {
                if b.size.width > px(0.) {
                    let prev = st_measure.read(cx).root_width.get();
                    if (prev - b.size.width).abs() > px(0.5) {
                        let crossed = (prev < HIDE_COUNTS_BP) != (b.size.width < HIDE_COUNTS_BP)
                            || (prev < HIDE_SWITCH_LABEL_BP)
                                != (b.size.width < HIDE_SWITCH_LABEL_BP);
                        st_measure.update(cx, |s, _| s.root_width.set(b.size.width));
                        if crossed {
                            window.request_animation_frame();
                        }
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.text)
            .flex()
            .flex_col();

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(measure_overlay))
            .child(card)
            .child(footer)
    }
}

// --- Vector icons ------------------------------------------------------------

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn stroke_circle(center: Point<Pixels>, r: Pixels, sw: Pixels, color: Hsla, window: &mut Window) {
    let mut pb = PathBuilder::stroke(sw);
    let radii = point(r, r);
    pb.move_to(point(center.x + r, center.y));
    pb.arc_to(radii, px(0.), false, true, point(center.x, center.y + r));
    pb.arc_to(radii, px(0.), false, true, point(center.x - r, center.y));
    pb.arc_to(radii, px(0.), false, true, point(center.x, center.y - r));
    pb.arc_to(radii, px(0.), false, true, point(center.x + r, center.y));
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn icon_info(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.35 / 14.0);
            stroke_circle(b.center(), b.size.width * (5.4 / 14.0), sw, color, window);
            paint_circle(p(7.0, 4.5), b.size.width * (0.75 / 14.0), color, window);
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(7.0, 6.6));
            stem.line_to(p(7.0, 9.8));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_search(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.4 / 14.0);
            stroke_circle(p(6.2, 6.2), b.size.width * (3.9 / 14.0), sw, color, window);
            let mut h = PathBuilder::stroke(sw);
            h.move_to(p(9.1, 9.1));
            h.line_to(p(12.0, 12.0));
            if let Ok(path) = h.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_x(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.4 / 12.0);
            let mut a = PathBuilder::stroke(sw);
            a.move_to(p(3.2, 3.2));
            a.line_to(p(8.8, 8.8));
            if let Ok(path) = a.build() {
                window.paint_path(path, color);
            }
            let mut c = PathBuilder::stroke(sw);
            c.move_to(p(8.8, 3.2));
            c.line_to(p(3.2, 8.8));
            if let Ok(path) = c.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_plus(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.45 / 14.0);
            let mut h = PathBuilder::stroke(sw);
            h.move_to(p(3.2, 7.0));
            h.line_to(p(10.8, 7.0));
            if let Ok(path) = h.build() {
                window.paint_path(path, color);
            }
            let mut v = PathBuilder::stroke(sw);
            v.move_to(p(7.0, 3.2));
            v.line_to(p(7.0, 10.8));
            if let Ok(path) = v.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_pencil(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.3 / 14.0);
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(9.5, 2.5));
            pb.line_to(p(11.5, 4.5));
            pb.line_to(p(4.7, 11.3));
            pb.line_to(p(2.4, 11.6));
            pb.line_to(p(2.7, 9.3));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_pause(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.7 / 12.0);
            for x in [4.1, 7.9] {
                let mut bar = PathBuilder::stroke(sw);
                bar.move_to(p(x, 2.6));
                bar.line_to(p(x, 9.4));
                if let Ok(path) = bar.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_play(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(3.5, 2.2));
            pb.line_to(p(9.8, 6.0));
            pb.line_to(p(3.5, 9.8));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_trash(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.3 / 14.0);
            let mut lid = PathBuilder::stroke(sw);
            lid.move_to(p(2.6, 4.0));
            lid.line_to(p(11.4, 4.0));
            if let Ok(path) = lid.build() {
                window.paint_path(path, color);
            }
            let mut handle = PathBuilder::stroke(sw);
            handle.move_to(p(5.2, 4.0));
            handle.line_to(p(5.2, 2.5));
            handle.line_to(p(8.8, 2.5));
            handle.line_to(p(8.8, 4.0));
            if let Ok(path) = handle.build() {
                window.paint_path(path, color);
            }
            let mut bin = PathBuilder::stroke(sw);
            bin.move_to(p(3.8, 4.0));
            bin.line_to(p(4.4, 11.4));
            bin.line_to(p(9.6, 11.4));
            bin.line_to(p(10.2, 4.0));
            if let Ok(path) = bin.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_undo(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.35 / 12.0);
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(4.4, 2.4));
            head.line_to(p(2.0, 4.7));
            head.line_to(p(4.4, 7.0));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
            let r = b.size.width * (2.5 / 12.0);
            let mut curve = PathBuilder::stroke(sw);
            curve.move_to(p(2.4, 4.7));
            curve.line_to(p(7.2, 4.7));
            curve.arc_to(point(r, r), px(0.), false, true, p(7.2, 9.7));
            curve.line_to(p(4.6, 9.7));
            if let Ok(path) = curve.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_arrow_right(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.4 / 12.0);
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(2.5, 6.0));
            stem.line_to(p(9.5, 6.0));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(6.5, 3.0));
            head.line_to(p(9.5, 6.0));
            head.line_to(p(6.5, 9.0));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}
