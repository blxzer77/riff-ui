//! riff-uiux `PromptLibrary`: searchable prompt template catalog with inline
//! variable input chips, live rendered preview with token count, copy-to-clipboard
//! feedback, and guarded "Use prompt" action.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ClipboardItem, Context, CursorStyle, Edges,
    ElementId, Entity, FocusHandle, FontWeight, HighlightStyle, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, PathBuilder, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, Subscription,
    Task, TestSupportExt as _, TextRun, Window, canvas, div, font, point,
    prelude::FluentBuilder as _, px,
};

use crate::paint::{format_grouped, tabular_figures};
use crate::theme::RiffTheme;
use style::{COMPACT_BP, Look, MAX_WIDTH, NARROW_BP};

pub use style::PromptTone;

const FEEDBACK_MS: u64 = 1800;

/// Metadata for a `{variable}` placeholder inside a [`PromptTemplate`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PromptVariable {
    pub description: Option<SharedString>,
    pub default_value: Option<SharedString>,
}

impl PromptVariable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn description(mut self, desc: impl Into<SharedString>) -> Self {
        let d = desc.into();
        self.description = (!d.is_empty()).then_some(d);
        self
    }

    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        let v = value.into();
        self.default_value = (!v.is_empty()).then_some(v);
        self
    }
}

/// One prompt template entry in [`PromptLibrary`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptTemplate {
    pub id: SharedString,
    pub title: SharedString,
    pub category: Option<SharedString>,
    pub tone: Option<PromptTone>,
    pub body: SharedString,
    pub variables: BTreeMap<SharedString, PromptVariable>,
}

impl PromptTemplate {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        body: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            category: None,
            tone: None,
            body: body.into(),
            variables: BTreeMap::new(),
        }
    }

    pub fn category(mut self, category: impl Into<SharedString>) -> Self {
        let c = category.into();
        self.category = (!c.is_empty()).then_some(c);
        self
    }

    pub fn tone(mut self, tone: PromptTone) -> Self {
        self.tone = Some(tone);
        self
    }

    pub fn variable(mut self, name: impl Into<SharedString>, var: PromptVariable) -> Self {
        self.variables.insert(name.into(), var);
        self
    }
}

/// Built-in 4 sample templates matching riff-uiux's `PromptLibrary` demo.
pub fn default_templates() -> Vec<PromptTemplate> {
    vec![
        PromptTemplate::new(
            "meeting",
            "Summarize a meeting",
            "Summarize the meeting below for {audience} in under {length}. Lead with the decisions, then list open questions about {topic}.",
        )
        .category("Notes")
        .variable(
            "audience",
            PromptVariable::new().description("Who reads the summary"),
        )
        .variable(
            "length",
            PromptVariable::new()
                .description("How long it may be")
                .default_value("150 words"),
        )
        .variable(
            "topic",
            PromptVariable::new().description("What the open questions are about"),
        ),
        PromptTemplate::new(
            "release",
            "Write release notes",
            "Write release notes for {product} {version} for {audience}. Keep the tone {tone} and group the changes into New, Improved and Fixed.",
        )
        .category("Product")
        .variable("tone", PromptVariable::new().default_value("friendly")),
        PromptTemplate::new(
            "error",
            "Explain an error",
            "Explain this {language} error in plain words: {error}. Say what most likely caused it and suggest a fix that works with {framework}.",
        )
        .category("Debug"),
        PromptTemplate::new(
            "email",
            "Draft a cold email",
            "Draft a short cold email to {name}, {role} at {company}. Open with {hook} and ask for a 15-minute call. No more than {length}.",
        )
        .category("Sales")
        .variable("length", PromptVariable::new().default_value("120 words")),
    ]
}

/// One parsed segment of a prompt template body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BodyPart {
    Text(String),
    Var { name: String, glue: String },
}

fn is_var_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

fn is_glue_punct(c: char) -> bool {
    matches!(
        c,
        '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '"' | '\'' | '\u{2019}' | '\u{2026}'
    )
}

/// Tokenizes `body` into plain text and `{name}` variable spans with immediately
/// trailing punctuation glued onto the variable span.
pub(crate) fn tokenize_body(body: &str) -> Vec<BodyPart> {
    let mut parts = Vec::new();
    let mut cursor = 0usize;
    let mut text_start = 0usize;
    let bytes = body.as_bytes();

    while cursor < bytes.len() {
        if bytes[cursor] == b'{' {
            let mut end = cursor + 1;
            while end < bytes.len() && is_var_char(bytes[end] as char) {
                end += 1;
            }
            if end > cursor + 1 && end < bytes.len() && bytes[end] == b'}' {
                if cursor > text_start {
                    parts.push(BodyPart::Text(body[text_start..cursor].to_owned()));
                }
                let name = body[cursor + 1..end].to_owned();
                let mut after = end + 1;
                while after < bytes.len() {
                    let ch = body[after..].chars().next().unwrap();
                    if is_glue_punct(ch) {
                        after += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                let glue = body[end + 1..after].to_owned();
                parts.push(BodyPart::Var { name, glue });
                cursor = after;
                text_start = after;
                continue;
            }
        }
        let ch = body[cursor..].chars().next().unwrap();
        cursor += ch.len_utf8();
    }

    if text_start < bytes.len() {
        parts.push(BodyPart::Text(body[text_start..].to_owned()));
    }
    parts
}

/// Unique variable names in order of first appearance.
pub(crate) fn unique_vars(parts: &[BodyPart]) -> Vec<String> {
    let mut seen = Vec::new();
    for p in parts {
        if let BodyPart::Var { name, .. } = p
            && !seen.contains(name)
        {
            seen.push(name.clone());
        }
    }
    seen
}

/// Renders a prompt string by substituting filled `{name}` placeholders and
/// leaving unfilled ones as `{name}`.
pub(crate) fn render_prompt(body: &str, values: &BTreeMap<String, String>) -> String {
    let parts = tokenize_body(body);
    let mut out = String::with_capacity(body.len());
    for part in parts {
        match part {
            BodyPart::Text(t) => out.push_str(&t),
            BodyPart::Var { name, glue } => {
                if let Some(v) = values.get(&name)
                    && !v.trim().is_empty()
                {
                    out.push_str(v);
                } else {
                    out.push('{');
                    out.push_str(&name);
                    out.push('}');
                }
                out.push_str(&glue);
            }
        }
    }
    out
}

/// Builds preview text plus highlight ranges for filled and unfilled variables.
pub(crate) fn build_preview_runs(
    parts: &[BodyPart],
    values: &BTreeMap<String, String>,
) -> (String, Vec<(Range<usize>, bool)>) {
    let mut text = String::new();
    let mut spans = Vec::new();
    for part in parts {
        match part {
            BodyPart::Text(t) => text.push_str(t),
            BodyPart::Var { name, glue } => {
                let start = text.len();
                let filled = values
                    .get(name)
                    .filter(|v| !v.trim().is_empty())
                    .map(String::as_str);
                if let Some(v) = filled {
                    text.push_str(v);
                    spans.push((start..text.len(), true));
                } else {
                    text.push('{');
                    text.push_str(name);
                    text.push('}');
                    spans.push((start..text.len(), false));
                }
                text.push_str(glue);
            }
        }
    }
    (text, spans)
}

/// Matches JS `Math.max(1, Math.round(s.length / 4))` using UTF-16 code units.
pub(crate) fn estimate_tokens(s: &str) -> usize {
    let utf16_len = s.encode_utf16().count();
    ((utf16_len as f64 / 4.0).round() as usize).max(1)
}

/// Resolves category tones in order of first appearance, with `template.tone`
/// taking precedence.
pub(crate) fn category_tone_map(templates: &[PromptTemplate]) -> HashMap<String, PromptTone> {
    let mut map = HashMap::new();
    let mut next_idx = 0usize;
    for tpl in templates {
        if let Some(cat) = &tpl.category {
            map.entry(cat.to_string()).or_insert_with(|| {
                let tone = PromptTone::CYCLE[next_idx % PromptTone::CYCLE.len()];
                next_idx += 1;
                tone
            });
        }
    }
    map
}

/// Splits a plain text segment into inline-wrappable words preserving trailing
/// spaces so `flex_wrap()` wraps cleanly at word boundaries.
fn split_inline_words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_space = false;
    for ch in text.chars() {
        let sp = ch.is_whitespace();
        if sp {
            cur.push(ch);
            in_space = true;
        } else {
            if in_space && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
                in_space = false;
            }
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Feedback {
    Copied,
    Used,
}

type SelectCb = Arc<dyn Fn(&str, &mut Window, &mut App)>;
type UseCb = Arc<dyn Fn(&str, &PromptTemplate, &BTreeMap<String, String>, &mut Window, &mut App)>;
type CopyCb = Arc<dyn Fn(&str, &mut Window, &mut App)>;

struct LibraryState {
    selected_id: SharedString,
    /// Per-template variable values: `template_id -> (var_name -> value)`.
    values: HashMap<String, BTreeMap<String, String>>,
    /// Per-occurrence `InputState`: `(template_id, var_name, occ_idx) -> Entity<InputState>`.
    var_inputs: HashMap<(String, String, usize), Entity<InputState>>,
    /// Active template snapshot and variable order synced on render for Enter navigation.
    active_tpl: Option<PromptTemplate>,
    var_order: Vec<String>,
    on_use: Option<UseCb>,
    search_input: Entity<InputState>,
    list_focus: FocusHandle,
    focused_var: Option<String>,
    hovered_var: Option<String>,
    use_hovered: bool,
    feedback: Option<Feedback>,
    _feedback_task: Option<Task<()>>,
    root_width: Cell<Pixels>,
    suppress_change: Rc<Cell<bool>>,
    _subs: Vec<Subscription>,
}

impl LibraryState {
    fn set_feedback(&mut self, fb: Feedback, cx: &mut Context<Self>) {
        self.feedback = Some(fb);
        cx.notify();
        self._feedback_task = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(FEEDBACK_MS))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.feedback = None;
                cx.notify();
            });
        }));
    }

    fn ensure_template_defaults(&mut self, tpl: &PromptTemplate) {
        self.values.entry(tpl.id.to_string()).or_insert_with(|| {
            let mut defaults = BTreeMap::new();
            for (k, meta) in &tpl.variables {
                if let Some(dv) = &meta.default_value {
                    defaults.insert(k.to_string(), dv.to_string());
                }
            }
            defaults
        });
    }
}

/// Searchable prompt template catalog with inline variable inputs, live
/// preview, token estimation, copy feedback, and use confirmation.
#[derive(IntoElement)]
pub struct PromptLibrary {
    id: ElementId,
    templates: Vec<PromptTemplate>,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    title: SharedString,
    use_label: SharedString,
    width: Option<Pixels>,
    on_select: Option<SelectCb>,
    on_use: Option<UseCb>,
    on_copy: Option<CopyCb>,
}

impl PromptLibrary {
    pub fn new(
        id: impl Into<ElementId>,
        templates: impl IntoIterator<Item = PromptTemplate>,
    ) -> Self {
        Self {
            id: id.into(),
            templates: templates.into_iter().collect(),
            value: None,
            default_value: None,
            title: "Prompts".into(),
            use_label: "Use prompt".into(),
            width: None,
            on_select: None,
            on_use: None,
            on_copy: None,
        }
    }

    pub fn value(mut self, id: impl Into<SharedString>) -> Self {
        self.value = Some(id.into());
        self
    }

    pub fn default_value(mut self, id: impl Into<SharedString>) -> Self {
        self.default_value = Some(id.into());
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn use_label(mut self, label: impl Into<SharedString>) -> Self {
        self.use_label = label.into();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_select(mut self, cb: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Arc::new(cb));
        self
    }

    pub fn on_use(
        mut self,
        cb: impl Fn(&str, &PromptTemplate, &BTreeMap<String, String>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_use = Some(Arc::new(cb));
        self
    }

    pub fn on_copy(mut self, cb: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Arc::new(cb));
        self
    }
}

fn search_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(13.))
        .h(px(13.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 13.0),
                            b.origin.y + b.size.height * (y / 13.0),
                        )
                    };
                    let mut circle = PathBuilder::stroke(px(1.4));
                    let steps = 20;
                    for i in 0..=steps {
                        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                        let p = pt(5.8 + a.cos() * 3.8, 5.8 + a.sin() * 3.8);
                        if i == 0 {
                            circle.move_to(p);
                        } else {
                            circle.line_to(p);
                        }
                    }
                    if let Ok(p) = circle.build() {
                        window.paint_path(p, color);
                    }
                    let mut tail = PathBuilder::stroke(px(1.4));
                    tail.move_to(pt(8.6, 8.6));
                    tail.line_to(pt(11.0, 11.0));
                    if let Ok(p) = tail.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn copy_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 12.0),
                            b.origin.y + b.size.height * (y / 12.0),
                        )
                    };
                    let mut front = PathBuilder::stroke(px(1.4));
                    front.move_to(pt(5.2, 3.8));
                    front.line_to(pt(8.8, 3.8));
                    front.line_to(pt(10.2, 5.2));
                    front.line_to(pt(10.2, 8.8));
                    front.line_to(pt(8.8, 10.2));
                    front.line_to(pt(5.2, 10.2));
                    front.line_to(pt(3.8, 8.8));
                    front.line_to(pt(3.8, 5.2));
                    front.close();
                    if let Ok(p) = front.build() {
                        window.paint_path(p, color);
                    }
                    let mut back = PathBuilder::stroke(px(1.4));
                    back.move_to(pt(8.2, 3.6));
                    back.line_to(pt(8.2, 2.5));
                    back.line_to(pt(7.5, 1.8));
                    back.line_to(pt(2.5, 1.8));
                    back.line_to(pt(1.8, 2.5));
                    back.line_to(pt(1.8, 7.5));
                    back.line_to(pt(2.5, 8.2));
                    back.line_to(pt(3.6, 8.2));
                    if let Ok(p) = back.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn check_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 12.0),
                            b.origin.y + b.size.height * (y / 12.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.6));
                    pb.move_to(pt(2.6, 6.3));
                    pb.line_to(pt(4.8, 8.5));
                    pb.line_to(pt(9.4, 3.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn arrow_right_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 12.0),
                            b.origin.y + b.size.height * (y / 12.0),
                        )
                    };
                    let mut shaft = PathBuilder::stroke(px(1.4));
                    shaft.move_to(pt(2.5, 6.0));
                    shaft.line_to(pt(9.5, 6.0));
                    if let Ok(p) = shaft.build() {
                        window.paint_path(p, color);
                    }
                    let mut head = PathBuilder::stroke(px(1.4));
                    head.move_to(pt(6.5, 3.0));
                    head.line_to(pt(9.5, 6.0));
                    head.line_to(pt(6.5, 9.0));
                    if let Ok(p) = head.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn measure_chip_width(
    text: &str,
    font_family: &SharedString,
    filled: bool,
    color: Hsla,
    window: &mut Window,
) -> Pixels {
    let mut f = font(font_family.clone());
    if filled {
        f.weight = FontWeight::MEDIUM;
    }
    let s: SharedString = text.to_owned().into();
    let run = TextRun {
        len: s.len(),
        font: f,
        color,
        ..Default::default()
    };
    let shaped = window.text_system().shape_line(s, px(13.), &[run], None);
    (shaped.width + px(4.)).clamp(px(24.), px(320.))
}

fn ensure_var_input(
    state: &Entity<LibraryState>,
    key: (String, String, usize),
    initial: String,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    if let Some(existing) = state.read(cx).var_inputs.get(&key) {
        return existing.clone();
    }
    let var_name = key.1.clone();
    let tpl_id = key.0.clone();
    let suppress = state.read(cx).suppress_change.clone();
    state.update(cx, |s, cx| {
        let inp = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder(var_name.clone());
            if !initial.is_empty() {
                st = st.default_value(initial);
            }
            st.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some(var_name.clone().into()))
                    .with_value_exposed(true),
            );
            st.set_editor_paddings(Edges::all(px(0.)));
            st
        });
        let vn_sub = var_name.clone();
        let tid_sub = tpl_id.clone();
        let key_sub = key.clone();
        let sub = cx.subscribe_in(&inp, window, move |this, entity, ev, window, cx| match ev {
            InputEvent::Change => {
                if suppress.get() {
                    return;
                }
                let val = entity.read(cx).value().to_string();
                this.values
                    .entry(tid_sub.clone())
                    .or_default()
                    .insert(vn_sub.clone(), val.clone());
                // Sync any duplicate occurrences of the same variable in this template
                suppress.set(true);
                let dups: Vec<Entity<InputState>> = this
                    .var_inputs
                    .iter()
                    .filter(|(k, _)| k.0 == tid_sub && k.1 == vn_sub && **k != key_sub)
                    .map(|(_, e)| e.clone())
                    .collect();
                for dup in dups {
                    dup.update(cx, |d, cx| d.set_value(val.clone(), window, cx));
                }
                suppress.set(false);
                cx.notify();
            }
            InputEvent::Focus => {
                this.focused_var = Some(vn_sub.clone());
                cx.notify();
            }
            InputEvent::Blur => {
                if this.focused_var.as_deref() == Some(vn_sub.as_str()) {
                    this.focused_var = None;
                    cx.notify();
                }
            }
            InputEvent::PressEnter { .. } => {
                let vals = this.values.get(&tid_sub).cloned().unwrap_or_default();
                let order = &this.var_order;
                let cur_pos = order.iter().position(|n| n == &vn_sub).unwrap_or(0);
                let len = order.len();
                let next_empty = (1..=len).find_map(|step| {
                    let name = &order[(cur_pos + step) % len];
                    if vals.get(name).is_none_or(|v| v.trim().is_empty()) {
                        this.var_inputs
                            .get(&(tid_sub.clone(), name.clone(), 0))
                            .cloned()
                    } else {
                        None
                    }
                });
                if let Some(target) = next_empty {
                    target.update(cx, |t, cx| t.focus(window, cx));
                } else if let Some(tpl) = this.active_tpl.clone() {
                    let prompt = render_prompt(tpl.body.as_ref(), &vals);
                    let cb = this.on_use.clone();
                    this.set_feedback(Feedback::Used, cx);
                    if let Some(cb) = cb {
                        cb(&prompt, &tpl, &vals, window, cx);
                    }
                }
            }
        });
        s._subs.push(sub);
        s.var_inputs.insert(key, inp.clone());
        inp
    })
}

impl RenderOnce for PromptLibrary {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_selected = self
            .default_value
            .clone()
            .or_else(|| self.templates.first().map(|t| t.id.clone()))
            .unwrap_or_default();
        let look_init = look.clone();

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                let search_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("Search templates");
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Search prompts".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_paddings(Edges::all(px(0.)));
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st
                });
                let sub = cx.subscribe(&search_input, |_: &mut LibraryState, _, ev, cx| {
                    if matches!(ev, InputEvent::Change) {
                        cx.notify();
                    }
                });
                LibraryState {
                    selected_id: init_selected,
                    values: HashMap::new(),
                    var_inputs: HashMap::new(),
                    active_tpl: None,
                    var_order: Vec::new(),
                    on_use: None,
                    search_input,
                    list_focus: cx.focus_handle(),
                    focused_var: None,
                    hovered_var: None,
                    use_hovered: false,
                    feedback: None,
                    _feedback_task: None,
                    root_width: Cell::new(px(0.)),
                    suppress_change: Rc::new(Cell::new(false)),
                    _subs: vec![sub],
                }
            },
        );

        state.update(cx, |s, _| {
            for tpl in &self.templates {
                s.ensure_template_defaults(tpl);
            }
            s.on_use = self.on_use.clone();
        });

        let (
            own_selected,
            search_input,
            list_focus,
            focused_var,
            hovered_var,
            use_hovered,
            feedback,
            measured_w,
        ) = {
            let s = state.read(cx);
            (
                s.selected_id.clone(),
                s.search_input.clone(),
                s.list_focus.clone(),
                s.focused_var.clone(),
                s.hovered_var.clone(),
                s.use_hovered,
                s.feedback,
                s.root_width.get(),
            )
        };

        search_input.update(cx, |inp, _| {
            inp.set_editor_paddings(Edges::all(px(0.)));
            inp.set_editor_style(InputEditorStyle {
                foreground: look.ink,
                muted_foreground: look.muted,
                caret: look.ink,
                selection: look.accent.opacity(0.22),
                ..Default::default()
            });
        });

        let eff_w = self.width.unwrap_or(measured_w);
        let narrow = eff_w > px(0.) && eff_w <= NARROW_BP;
        let compact = eff_w > px(0.) && eff_w <= COMPACT_BP;

        let query = search_input.read(cx).value().to_string();
        let q = query.trim().to_lowercase();
        let visible: Vec<&PromptTemplate> = self
            .templates
            .iter()
            .filter(|t| {
                if q.is_empty() {
                    return true;
                }
                let hay = format!(
                    "{} {} {}",
                    t.title,
                    t.category.as_deref().unwrap_or(""),
                    t.body
                )
                .to_lowercase();
                hay.contains(&q)
            })
            .collect();

        let selected_id = self.value.clone().unwrap_or(own_selected);
        let active_tpl = self
            .templates
            .iter()
            .find(|t| t.id == selected_id)
            .or_else(|| visible.first().copied())
            .or_else(|| self.templates.first());

        let tone_map = category_tone_map(&self.templates);
        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let visible_ids: Vec<SharedString> = visible.iter().map(|t| t.id.clone()).collect();
        let controlled = self.value.is_some();

        // Sidebar: header + search + listbox
        let side_head = div()
            .w_full()
            .h(px(22.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.text)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .font(tnum_font.clone())
                    .text_size(px(12.))
                    .text_color(look.muted)
                    .child(format_grouped(self.templates.len() as u64)),
            );

        let search_clr = search_input.clone();
        let lf_from_search = list_focus.clone();
        let search_box = div()
            .w_full()
            .h(px(30.))
            .mt(px(8.))
            .px(px(9.))
            .rounded(look.search_radius)
            .bg(look.well)
            .flex()
            .items_center()
            .gap(px(7.))
            .on_key_down(
                move |ev: &KeyDownEvent, window, cx| match ev.keystroke.key.as_str() {
                    "escape" => {
                        search_clr.update(cx, |inp, cx| inp.set_value("", window, cx));
                    }
                    "down" => {
                        lf_from_search.focus(window, cx);
                    }
                    _ => {}
                },
            )
            .child(search_icon(look.muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .font_family(theme.font_family.clone())
                    .text_size(px(12.5))
                    .text_color(look.ink)
                    .child(Input::new(&search_input)),
            );

        let st_list_key = state.clone();
        let ids_key = visible_ids.clone();
        let on_sel_key = self.on_select.clone();
        let cur_sel_key = active_tpl.map(|t| t.id.clone()).unwrap_or_default();

        let mut list = div()
            .id(ElementId::from((self.id.clone(), "list")))
            .role(Role::ListBox)
            .aria_label(self.title.clone())
            .track_focus(&list_focus)
            .w_full()
            .mt(px(6.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .when(visible.len() > 12, |d| {
                d.max_h(px(400.)).overflow_y_scroll()
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if ids_key.is_empty() {
                    return;
                }
                let pos = ids_key
                    .iter()
                    .position(|id| id == &cur_sel_key)
                    .unwrap_or(0);
                let next_pos = match ev.keystroke.key.as_str() {
                    "down" => Some((pos + 1) % ids_key.len()),
                    "up" => Some((pos + ids_key.len() - 1) % ids_key.len()),
                    "home" => Some(0),
                    "end" => Some(ids_key.len() - 1),
                    _ => None,
                };
                if let Some(np) = next_pos {
                    cx.stop_propagation();
                    let next_id = ids_key[np].clone();
                    if !controlled {
                        st_list_key.update(cx, |s, cx| {
                            s.selected_id = next_id.clone();
                            s.focused_var = None;
                            s.hovered_var = None;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_sel_key {
                        cb(&next_id, window, cx);
                    }
                }
            });

        if visible.is_empty() {
            list = list.child(
                div()
                    .w_full()
                    .py(px(18.))
                    .px(px(8.))
                    .text_size(px(12.5))
                    .text_color(look.muted)
                    .child("No matching prompts"),
            );
        } else {
            for tpl in &visible {
                let is_sel = active_tpl.is_some_and(|a| a.id == tpl.id);
                let st_opt = state.clone();
                let tid = tpl.id.clone();
                let on_sel = self.on_select.clone();
                let ink_c = look.ink;
                let well_c = look.well;
                let tag_el = tpl.category.as_ref().map(|cat| {
                    let tone = tpl
                        .tone
                        .or_else(|| tone_map.get(cat.as_ref()).copied())
                        .unwrap_or(PromptTone::Gray);
                    let tc = look.tag(tone);
                    div()
                        .flex_none()
                        .h(px(18.))
                        .px(px(5.))
                        .rounded(look.tag_radius)
                        .bg(tc.bg)
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(18.))
                        .text_color(tc.fg)
                        .whitespace_nowrap()
                        .child(cat.clone())
                });

                list = list.child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("opt-{}", tpl.id),
                        )))
                        .role(Role::ListBoxOption)
                        .aria_label(tpl.title.clone())
                        .aria_toggled(if is_sel {
                            gpui_kit::accesskit::Toggled::True
                        } else {
                            gpui_kit::accesskit::Toggled::False
                        })
                        .w_full()
                        .h(px(34.))
                        .pl(px(8.))
                        .pr(px(6.))
                        .rounded(look.option_radius)
                        .when(is_sel, |d| d.bg(well_c).text_color(ink_c))
                        .when(!is_sel, |d| {
                            d.text_color(look.text)
                                .hover(move |s| s.bg(well_c.opacity(0.55)).text_color(ink_c))
                        })
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if !controlled {
                                st_opt.update(cx, |s, cx| {
                                    s.selected_id = tid.clone();
                                    s.focused_var = None;
                                    s.hovered_var = None;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &on_sel {
                                cb(&tid, window, cx);
                            }
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(tpl.title.clone()),
                        )
                        .when_some(tag_el, |d, tag| d.child(tag))
                        .test_support(),
                );
            }
        }

        let side = div()
            .when(narrow, |d| d.w_full().border_b_1().border_color(look.line))
            .when(!narrow, |d| {
                d.flex_none()
                    .w(px(220.))
                    .border_r_1()
                    .border_color(look.line)
            })
            .pt(px(12.))
            .px(px(8.))
            .pb(px(8.))
            .flex()
            .flex_col()
            .child(side_head)
            .child(search_box)
            .child(list);

        // Right panel + footer computation
        let (panel, rendered_prompt, all_filled, missing_count, active_tpl_cloned, cur_values) =
            if let Some(tpl) = active_tpl {
                let parts = tokenize_body(tpl.body.as_ref());
                let vars = unique_vars(&parts);
                state.update(cx, |s, _| {
                    s.active_tpl = Some(tpl.clone());
                    s.var_order = vars.clone();
                });

                let cur_vals = state
                    .read(cx)
                    .values
                    .get(tpl.id.as_ref())
                    .cloned()
                    .unwrap_or_default();

                let filled_count = vars
                    .iter()
                    .filter(|v| cur_vals.get(*v).is_some_and(|s| !s.trim().is_empty()))
                    .count();
                let total_vars = vars.len();
                let missing = total_vars.saturating_sub(filled_count);
                let ready = missing == 0;

                // Panel header
                let panel_tag_el = tpl.category.as_ref().map(|cat| {
                    let tone = tpl
                        .tone
                        .or_else(|| tone_map.get(cat.as_ref()).copied())
                        .unwrap_or(PromptTone::Gray);
                    let tc = look.tag(tone);
                    div()
                        .flex_none()
                        .h(px(18.))
                        .px(px(5.))
                        .rounded(look.tag_radius)
                        .bg(tc.bg)
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(18.))
                        .text_color(tc.fg)
                        .whitespace_nowrap()
                        .child(cat.clone())
                });

                let mut panel_head = div()
                    .w_full()
                    .min_h(px(22.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(8.))
                    .gap_y(px(4.))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(tpl.title.clone()),
                    )
                    .when_some(panel_tag_el, |d, tag| d.child(tag));

                if total_vars > 0 {
                    let mut count_row = div()
                        .ml_auto()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .text_color(look.muted);
                    if !compact {
                        let mut bars = div().flex().items_center().gap(px(2.));
                        for i in 0..total_vars {
                            bars = bars.child(div().w(px(8.)).h(px(4.)).rounded(px(2.)).bg(
                                if i < filled_count {
                                    look.accent
                                } else {
                                    look.line
                                },
                            ));
                        }
                        count_row = count_row.child(bars);
                    }
                    count_row = count_row.child(
                        div()
                            .font(tnum_font.clone())
                            .child(format!("{filled_count} of {total_vars} filled")),
                    );
                    panel_head = panel_head.child(count_row);
                }

                // Inline editable body with variable token chips
                let mut occ_counts: HashMap<String, usize> = HashMap::new();
                let mut body_flow = div()
                    .w_full()
                    .mt(px(10.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .text_size(px(13.))
                    .line_height(px(26.))
                    .text_color(look.text);

                for (p_idx, part) in parts.iter().enumerate() {
                    match part {
                        BodyPart::Text(t) => {
                            let prev_was_var =
                                p_idx > 0 && matches!(parts[p_idx - 1], BodyPart::Var { .. });
                            let slice = if prev_was_var {
                                t.strip_prefix(' ').unwrap_or(t.as_str())
                            } else {
                                t.as_str()
                            };
                            for word in split_inline_words(slice) {
                                body_flow = body_flow.child(
                                    div()
                                        .h(px(26.))
                                        .flex()
                                        .items_center()
                                        .whitespace_nowrap()
                                        .child(word),
                                );
                            }
                        }
                        BodyPart::Var { name, glue } => {
                            let occ = *occ_counts.entry(name.clone()).or_insert(0);
                            *occ_counts.get_mut(name).unwrap() += 1;

                            let val = cur_vals.get(name).cloned().unwrap_or_default();
                            let is_filled = !val.trim().is_empty();
                            let input_ent = ensure_var_input(
                                &state,
                                (tpl.id.to_string(), name.clone(), occ),
                                val.clone(),
                                window,
                                cx,
                            );

                            let fg = if is_filled {
                                look.accent_ink
                            } else {
                                look.muted
                            };
                            input_ent.update(cx, |inp, _| {
                                inp.set_editor_paddings(Edges::all(px(0.)));
                                inp.set_editor_style(InputEditorStyle {
                                    foreground: fg,
                                    muted_foreground: look.muted,
                                    caret: look.ink,
                                    selection: look.accent.opacity(0.22),
                                    ..Default::default()
                                });
                            });

                            let display_text = if is_filled {
                                val.as_str()
                            } else {
                                name.as_str()
                            };
                            let inner_w = measure_chip_width(
                                display_text,
                                &theme.font_family,
                                is_filled,
                                fg,
                                window,
                            );

                            let st_hv = state.clone();
                            let vn_hv = name.clone();
                            let chip = div()
                                .id(ElementId::from((
                                    self.id.clone(),
                                    format!("tok-{}-{}-{occ}", tpl.id, name),
                                )))
                                .flex_none()
                                .h(px(22.))
                                .my(px(2.))
                                .px(px(6.))
                                .rounded(look.token_radius)
                                .when(is_filled, |d| {
                                    d.bg(look.accent_bg)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.accent_ink)
                                })
                                .when(!is_filled, |d| {
                                    d.bg(look.well)
                                        .border_1()
                                        .border_color(look.line)
                                        .text_color(look.muted)
                                })
                                .flex()
                                .items_center()
                                .on_hover(move |h, _, cx| {
                                    st_hv.update(cx, |s, cx| {
                                        if *h {
                                            s.hovered_var = Some(vn_hv.clone());
                                        } else if s.hovered_var.as_deref() == Some(vn_hv.as_str()) {
                                            s.hovered_var = None;
                                        }
                                        cx.notify();
                                    });
                                })
                                .child(
                                    div().w(inner_w).h_full().flex().items_center().child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .font_family(theme.font_family.clone())
                                            .text_size(px(13.))
                                            .when(is_filled, |d| d.font_weight(FontWeight::MEDIUM))
                                            .text_color(fg)
                                            .child(Input::new(&input_ent)),
                                    ),
                                );

                            let trailing_space = matches!(
                                parts.get(p_idx + 1),
                                Some(BodyPart::Text(nt)) if nt.starts_with(' ')
                            );
                            let mut glued = div()
                                .flex_none()
                                .h(px(26.))
                                .when(trailing_space, |d| d.mr(px(4.)))
                                .flex()
                                .items_center()
                                .whitespace_nowrap()
                                .child(chip);
                            if !glue.is_empty() {
                                glued = glued.child(glue.clone());
                            }
                            body_flow = body_flow.child(glued);
                        }
                    }
                }

                // Preview box
                let (preview_text, spans) = build_preview_runs(&parts, &cur_vals);
                let highlights: Vec<(Range<usize>, HighlightStyle)> = spans
                    .into_iter()
                    .map(|(range, filled)| {
                        if filled {
                            (
                                range,
                                HighlightStyle {
                                    color: Some(look.ink),
                                    font_weight: Some(FontWeight::MEDIUM),
                                    ..Default::default()
                                },
                            )
                        } else {
                            (
                                range,
                                HighlightStyle {
                                    color: Some(look.hole),
                                    ..Default::default()
                                },
                            )
                        }
                    })
                    .collect();

                let preview_box = div()
                    .id(ElementId::from((self.id.clone(), "preview")))
                    .w_full()
                    .mt(px(4.))
                    .py(px(9.))
                    .px(px(11.))
                    .max_h(px(168.))
                    .overflow_y_scroll()
                    .rounded(look.preview_radius)
                    .bg(look.well)
                    .text_size(px(12.5))
                    .line_height(px(20.))
                    .text_color(look.text)
                    .child(StyledText::new(preview_text.clone()).with_highlights(highlights));

                let panel = div()
                    .flex_1()
                    .min_w_0()
                    .pt(px(12.))
                    .px(px(14.))
                    .pb(px(14.))
                    .flex()
                    .flex_col()
                    .child(panel_head)
                    .child(body_flow)
                    .child(
                        div()
                            .mt(px(12.))
                            .text_size(px(12.))
                            .text_color(look.muted)
                            .child("Preview"),
                    )
                    .child(preview_box);

                (
                    panel,
                    preview_text,
                    ready,
                    missing,
                    Some(tpl.clone()),
                    cur_vals,
                )
            } else {
                state.update(cx, |s, _| {
                    s.active_tpl = None;
                    s.var_order.clear();
                });
                let empty_panel = div()
                    .flex_1()
                    .min_w_0()
                    .p(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child("No prompt templates");
                (empty_panel, String::new(), false, 0, None, BTreeMap::new())
            };

        let card = div()
            .w_full()
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .overflow_hidden()
            .flex()
            .when(narrow, |d| d.flex_col())
            .child(side)
            .child(panel);

        // Footer caption priority:
        // 1. feedback (copied / used)
        // 2. focused or hovered variable hint
        // 3. hovered disabled Use button
        // 4. token count estimate
        let active_var = focused_var.or(hovered_var);
        let caption_el: AnyElement = if let Some(fb) = feedback {
            let msg = match fb {
                Feedback::Copied => "Copied to clipboard",
                Feedback::Used => "Prompt sent",
            };
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.5))
                .text_color(look.ok)
                .child(msg)
                .into_any_element()
        } else if let Some(var_name) = active_var {
            let filled = cur_values
                .get(&var_name)
                .is_some_and(|v| !v.trim().is_empty());
            let desc = active_tpl_cloned
                .as_ref()
                .and_then(|t| t.variables.get(var_name.as_str()))
                .and_then(|m| m.description.as_deref())
                .unwrap_or(if filled { "filled" } else { "fill this in" });
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.5))
                .text_color(look.muted)
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(var_name),
                )
                .child(format!("· {desc}"))
                .into_any_element()
        } else if use_hovered && !all_filled && missing_count > 0 {
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.5))
                .text_color(look.muted)
                .child(format!("Fill {missing_count} more to use"))
                .into_any_element()
        } else {
            let tokens = estimate_tokens(&rendered_prompt);
            div()
                .flex_1()
                .min_w_0()
                .font(tnum_font)
                .text_size(px(12.5))
                .text_color(look.muted)
                .child(format!(
                    "~{} {}",
                    format_grouped(tokens as u64),
                    if tokens == 1 { "token" } else { "tokens" }
                ))
                .into_any_element()
        };

        let is_copied = feedback == Some(Feedback::Copied);
        let st_copy = state.clone();
        let prompt_copy = rendered_prompt.clone();
        let on_copy = self.on_copy.clone();
        let card_bg = look.card;
        let ink_c = look.ink;

        let copy_btn = div()
            .id(ElementId::from((self.id.clone(), "copy")))
            .role(Role::Button)
            .aria_label(if is_copied { "Copied" } else { "Copy" })
            .flex_none()
            .h(px(28.))
            .pl(px(8.))
            .pr(if compact { px(8.) } else { px(9.) })
            .rounded(look.btn_radius)
            .hover(move |s| s.bg(card_bg).text_color(ink_c))
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if is_copied { look.ok } else { look.text })
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(prompt_copy.clone()));
                st_copy.update(cx, |s, cx| s.set_feedback(Feedback::Copied, cx));
                if let Some(cb) = &on_copy {
                    cb(&prompt_copy, window, cx);
                }
            })
            .child(if is_copied {
                check_icon(look.ok)
            } else {
                copy_icon(look.text)
            })
            .when(!compact, |d| {
                d.child(if is_copied { "Copied" } else { "Copy" })
            })
            .test_support();

        let st_use = state.clone();
        let st_use_hv = state.clone();
        let on_use = self.on_use.clone();
        let prompt_use = rendered_prompt;
        let tpl_use = active_tpl_cloned;
        let vals_use = cur_values;

        let use_btn = div()
            .id(ElementId::from((self.id.clone(), "use")))
            .role(Role::Button)
            .aria_label(self.use_label.clone())
            .flex_none()
            .h(px(28.))
            .pl(px(11.))
            .pr(px(9.))
            .rounded(look.btn_radius)
            .when(all_filled, |d| {
                d.bg(look.ink)
                    .text_color(look.on_ink)
                    .cursor(CursorStyle::PointingHand)
            })
            .when(!all_filled, |d| {
                d.bg(look.use_disabled_bg)
                    .text_color(look.muted)
                    .cursor(CursorStyle::Arrow)
            })
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .on_hover(move |h, _, cx| {
                st_use_hv.update(cx, |s, cx| {
                    if s.use_hovered != *h {
                        s.use_hovered = *h;
                        cx.notify();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                if !all_filled {
                    return;
                }
                st_use.update(cx, |s, cx| s.set_feedback(Feedback::Used, cx));
                if let (Some(cb), Some(tpl)) = (&on_use, &tpl_use) {
                    cb(&prompt_use, tpl, &vals_use, window, cx);
                }
            })
            .child(self.use_label)
            .child(arrow_right_icon(if all_filled {
                look.on_ink
            } else {
                look.muted
            }))
            .test_support();

        let foot = div()
            .w_full()
            .min_h(px(40.))
            .pt(px(4.))
            .pr(px(2.))
            .pl(px(10.))
            .flex()
            .items_center()
            .gap(px(4.))
            .child(caption_el)
            .child(copy_btn)
            .child(use_btn);

        let st_root = state.clone();
        let width_probe = canvas(
            move |b, window, cx| {
                let prev = st_root.read(cx).root_width.get();
                if (prev - b.size.width).abs() > px(0.5) {
                    st_root.update(cx, |s, _| s.root_width.set(b.size.width));
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.text)
            .flex()
            .flex_col()
            .child(width_probe)
            .child(card)
            .child(foot)
    }
}
