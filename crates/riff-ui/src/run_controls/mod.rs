//! riff-uiux `RunControls`: live agent run viewer and composer with stop,
//! resume, retry, dismiss, mid-answer steer pills, queued follow-ups,
//! Chat/Act mode segmented switch, permission popover, and context meter.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::Easing;
use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, Textarea, TextareaState,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, CursorStyle, Edges, ElementId, Entity,
    FocusHandle, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, TestSupportExt as _, Window,
    canvas, div, font, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{paint_circle, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, NARROW_BP};

const CARET_PERIOD_MS: f32 = 1000.;
const DOTS_PERIOD_MS: f32 = 1200.;
const PERM_OPTIONS: [RunPermission; 3] = [
    RunPermission::Ask,
    RunPermission::Edits,
    RunPermission::Full,
];

pub type TextCallback = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type VoidCallback = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
pub type ModeCallback = Rc<dyn Fn(RunMode, &mut Window, &mut App) + 'static>;
pub type PermissionCallback = Rc<dyn Fn(RunPermission, &mut Window, &mut App) + 'static>;

/// Agent identity rendered in the run header and empty state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunAgent {
    pub id: SharedString,
    pub name: SharedString,
}

impl Default for RunAgent {
    fn default() -> Self {
        Self {
            id: "agent".into(),
            name: "Agent".into(),
        }
    }
}

impl RunAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

/// Execution phase of [`RunControls`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunStatus {
    #[default]
    Idle,
    Running,
    Stopped,
    Error,
    Done,
}

/// Composer operating mode (`Chat` disables tool permissions).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunMode {
    Chat,
    #[default]
    Act,
}

/// Tool permission level selected in the permission menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunPermission {
    #[default]
    Ask,
    Edits,
    Full,
}

impl RunPermission {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ask => "Ask first",
            Self::Edits => "Auto-edit",
            Self::Full => "Full access",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Ask => "Asks before every change",
            Self::Edits => "Edits files, asks for the rest",
            Self::Full => "Runs commands without asking",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Ask => 0,
            Self::Edits => 1,
            Self::Full => 2,
        }
    }
}

/// Inline steer note injected into the answer at character offset `at`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunSteer {
    pub at: usize,
    pub text: SharedString,
}

impl RunSteer {
    pub fn new(at: usize, text: impl Into<SharedString>) -> Self {
        Self {
            at,
            text: text.into(),
        }
    }
}

/// Follow-up prompt queued above the composer card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedPrompt {
    pub id: SharedString,
    pub text: SharedString,
}

impl QueuedPrompt {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
        }
    }
}

/// Deterministic overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct RunControlsPin {
    pub draft: Option<SharedString>,
    pub perm_open: Option<bool>,
    pub freeze: Option<Duration>,
}

/// Computes the deterministic 3x3 horizontally symmetric pixel mark matching
/// `run-controls.tsx`'s `h(id)`.
pub fn pixel_mark(id: &str) -> [bool; 9] {
    let mut t: u32 = 0;
    for ch in id.chars() {
        let mut buf = [0u16; 2];
        let unit = ch.encode_utf16(&mut buf)[0];
        t = t.wrapping_mul(31).wrapping_add(u32::from(unit));
    }
    for i in 0..64u32 {
        let n = (t >> (i % 26)) & 63;
        let mut r = [false; 9];
        let mut on = 0usize;
        for row in 0..3 {
            let b0 = ((n >> (row * 2)) & 1) != 0;
            let b1 = ((n >> (row * 2 + 1)) & 1) != 0;
            r[row * 3] = b0;
            r[row * 3 + 1] = b1;
            r[row * 3 + 2] = b0;
            on += usize::from(b0) * 2 + usize::from(b1);
        }
        if on >= 5 {
            return r;
        }
        t = t.wrapping_mul(1_103_515_245).wrapping_add(12_345);
    }
    [true, false, true, false, true, false, true, false, true]
}

/// Formats elapsed seconds as `m:ss` or `h:mm:ss`.
pub fn format_took(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AnswerPart<'a> {
    Text(&'a str),
    Steer(&'a str),
}

fn utf16_offset_to_byte(text: &str, utf16_pos: usize) -> usize {
    let mut units = 0usize;
    for (byte_idx, ch) in text.char_indices() {
        if units >= utf16_pos {
            return byte_idx;
        }
        units += ch.len_utf16();
    }
    text.len()
}

pub(crate) fn split_answer_with_steers<'a>(
    answer: &'a str,
    steers: &'a [RunSteer],
) -> Vec<AnswerPart<'a>> {
    if steers.is_empty() {
        return if answer.is_empty() {
            Vec::new()
        } else {
            vec![AnswerPart::Text(answer)]
        };
    }

    let mut ordered: Vec<(usize, &RunSteer)> = steers.iter().enumerate().collect();
    ordered.sort_by_key(|(orig_idx, s)| (s.at, *orig_idx));

    let mut parts = Vec::with_capacity(ordered.len() * 2 + 1);
    let mut cursor = 0usize;
    for (_, steer) in ordered {
        let byte_at = utf16_offset_to_byte(answer, steer.at).max(cursor);
        if byte_at > cursor {
            parts.push(AnswerPart::Text(&answer[cursor..byte_at]));
        }
        parts.push(AnswerPart::Steer(steer.text.as_ref()));
        cursor = byte_at;
    }
    if cursor < answer.len() {
        parts.push(AnswerPart::Text(&answer[cursor..]));
    }
    parts
}

fn split_flow_pieces(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let len = text.len();
    let mut i = 0;

    while i < len {
        let ch = text[i..].chars().next().unwrap_or(' ');
        if ch.is_whitespace() && ch != '\n' {
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    if i > 0 {
        out.push(&text[..i]);
    }

    while i < len {
        let start = i;
        while i < len {
            let ch = text[i..].chars().next().unwrap_or(' ');
            if ch.is_whitespace() {
                break;
            }
            i += ch.len_utf8();
        }
        while i < len {
            let ch = text[i..].chars().next().unwrap_or(' ');
            if ch.is_whitespace() && ch != '\n' {
                i += ch.len_utf8();
            } else {
                break;
            }
        }
        if i > start {
            out.push(&text[start..i]);
        } else if i < len {
            let ch = text[i..].chars().next().unwrap_or('\n');
            i += ch.len_utf8();
        }
    }
    out
}

struct RunControlsState {
    root_focus: FocusHandle,
    mode_focus: FocusHandle,
    perm_focus: FocusHandle,
    input: Entity<TextareaState>,
    suppress_change: Rc<Cell<bool>>,
    draft: SharedString,
    mode: RunMode,
    permission: RunPermission,
    perm_open: bool,
    perm_highlight: usize,
    started: Instant,
    measured_width: Option<f32>,
    last_placeholder: SharedString,
    pin_draft_applied: Option<SharedString>,
    pin_perm_applied: bool,
    _sub: Subscription,
}

impl RunControlsState {
    fn new(
        placeholder: SharedString,
        default_mode: RunMode,
        default_permission: RunPermission,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx)
                .placeholder(placeholder.clone())
                .soft_wrap(true)
                .auto_grow(1, 2);
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("Composer input".into()))
                    .with_value_exposed(true),
            );
            s
        });

        let suppress_change = Rc::new(Cell::new(false));
        let suppress = suppress_change.clone();
        let sub = cx.subscribe_in(
            &input,
            window,
            move |this, inp, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) && !suppress.get() {
                    let val = inp.read(cx).value();
                    if this.draft != val {
                        this.draft = val;
                        cx.notify();
                    }
                }
            },
        );

        Self {
            root_focus: cx.focus_handle(),
            mode_focus: cx.focus_handle(),
            perm_focus: cx.focus_handle(),
            input,
            suppress_change,
            draft: SharedString::default(),
            mode: default_mode,
            permission: default_permission,
            perm_open: false,
            perm_highlight: default_permission.index(),
            started: Instant::now(),
            measured_width: None,
            last_placeholder: placeholder,
            pin_draft_applied: None,
            pin_perm_applied: false,
            _sub: sub,
        }
    }

    fn set_input_value(&mut self, val: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).value() == val {
            return;
        }
        self.suppress_change.set(true);
        self.input.update(cx, |s, cx| s.set_value(val, window, cx));
        self.suppress_change.set(false);
    }

    fn take_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<String> {
        let trimmed = self.draft.trim().to_owned();
        if trimmed.is_empty() {
            return None;
        }
        self.draft = SharedString::default();
        self.set_input_value(SharedString::default(), window, cx);
        cx.notify();
        Some(trimmed)
    }
}

/// Interactive agent run viewer and composer matching riff-uiux `RunControls`.
#[derive(IntoElement)]
pub struct RunControls {
    id: ElementId,
    agent: RunAgent,
    prompt: Option<SharedString>,
    answer: SharedString,
    status: RunStatus,
    steers: Vec<RunSteer>,
    queue: Vec<QueuedPrompt>,
    mode: Option<RunMode>,
    default_mode: RunMode,
    permission: Option<RunPermission>,
    default_permission: RunPermission,
    context: Option<f32>,
    took: Option<u64>,
    placeholder: Option<SharedString>,
    width: Option<Pixels>,
    on_send: Option<TextCallback>,
    on_steer: Option<TextCallback>,
    on_queue: Option<TextCallback>,
    on_unqueue: Option<TextCallback>,
    on_stop: Option<VoidCallback>,
    on_resume: Option<VoidCallback>,
    on_retry: Option<VoidCallback>,
    on_dismiss: Option<VoidCallback>,
    on_mode_change: Option<ModeCallback>,
    on_permission_change: Option<PermissionCallback>,
    pin: Option<RunControlsPin>,
}

impl RunControls {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            agent: RunAgent::default(),
            prompt: None,
            answer: SharedString::default(),
            status: RunStatus::Idle,
            steers: Vec::new(),
            queue: Vec::new(),
            mode: None,
            default_mode: RunMode::Act,
            permission: None,
            default_permission: RunPermission::Ask,
            context: None,
            took: None,
            placeholder: None,
            width: None,
            on_send: None,
            on_steer: None,
            on_queue: None,
            on_unqueue: None,
            on_stop: None,
            on_resume: None,
            on_retry: None,
            on_dismiss: None,
            on_mode_change: None,
            on_permission_change: None,
            pin: None,
        }
    }

    pub fn agent(mut self, agent: RunAgent) -> Self {
        self.agent = agent;
        self
    }

    pub fn prompt(mut self, prompt: impl Into<SharedString>) -> Self {
        let s = prompt.into();
        self.prompt = (!s.is_empty()).then_some(s);
        self
    }

    pub fn answer(mut self, answer: impl Into<SharedString>) -> Self {
        self.answer = answer.into();
        self
    }

    pub fn status(mut self, status: RunStatus) -> Self {
        self.status = status;
        self
    }

    pub fn steers(mut self, steers: impl IntoIterator<Item = RunSteer>) -> Self {
        self.steers = steers.into_iter().collect();
        self
    }

    pub fn queue(mut self, queue: impl IntoIterator<Item = QueuedPrompt>) -> Self {
        self.queue = queue.into_iter().collect();
        self
    }

    pub fn mode(mut self, mode: RunMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn default_mode(mut self, mode: RunMode) -> Self {
        self.default_mode = mode;
        self
    }

    pub fn permission(mut self, permission: RunPermission) -> Self {
        self.permission = Some(permission);
        self
    }

    pub fn default_permission(mut self, permission: RunPermission) -> Self {
        self.default_permission = permission;
        self
    }

    pub fn context(mut self, context: f32) -> Self {
        self.context = Some(context.clamp(0.0, 1.0));
        self
    }

    pub fn took(mut self, seconds: u64) -> Self {
        self.took = Some(seconds);
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_send(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_send = Some(Rc::new(f));
        self
    }

    pub fn on_steer(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_steer = Some(Rc::new(f));
        self
    }

    pub fn on_queue(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_queue = Some(Rc::new(f));
        self
    }

    pub fn on_unqueue(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_unqueue = Some(Rc::new(f));
        self
    }

    pub fn on_stop(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(f));
        self
    }

    pub fn on_resume(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_resume = Some(Rc::new(f));
        self
    }

    pub fn on_retry(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(f));
        self
    }

    pub fn on_dismiss(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    pub fn on_mode_change(mut self, f: impl Fn(RunMode, &mut Window, &mut App) + 'static) -> Self {
        self.on_mode_change = Some(Rc::new(f));
        self
    }

    pub fn on_permission_change(
        mut self,
        f: impl Fn(RunPermission, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_permission_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: RunControlsPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for RunControls {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_running = self.status == RunStatus::Running;
        let is_frozen = pin.freeze.is_some();

        let effective_placeholder: SharedString = self.placeholder.clone().unwrap_or_else(|| {
            if is_running {
                "Steer the agent, or queue what's next…".into()
            } else {
                "Ask the agent…".into()
            }
        });

        let init_ph = effective_placeholder.clone();
        let init_mode = self.mode.unwrap_or(self.default_mode);
        let init_perm = self.permission.unwrap_or(self.default_permission);
        let state: Entity<RunControlsState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| RunControlsState::new(init_ph, init_mode, init_perm, window, cx),
        );

        let controlled_mode = self.mode.is_some();
        let controlled_perm = self.permission.is_some();

        state.update(cx, |s, cx| {
            if let Some(d) = &pin.draft
                && s.pin_draft_applied.as_ref() != Some(d)
            {
                s.pin_draft_applied = Some(d.clone());
                s.draft = d.clone();
                s.set_input_value(d.clone(), window, cx);
            }
            if !s.pin_perm_applied
                && let Some(open) = pin.perm_open
            {
                s.pin_perm_applied = true;
                s.perm_open = open;
            }
            let ph_changed = s.last_placeholder != effective_placeholder;
            s.last_placeholder = effective_placeholder.clone();
            s.input.update(cx, |inp, cx| {
                if ph_changed {
                    inp.set_placeholder(effective_placeholder.clone(), window, cx);
                }
                inp.set_editor_paddings(Edges::all(px(0.)));
                inp.set_editor_style(InputEditorStyle {
                    foreground: look.ink,
                    muted_foreground: look.faint,
                    caret: look.ink,
                    selection: look.focus.opacity(0.22),
                    ..Default::default()
                });
            });
        });

        let (
            root_focus,
            mode_focus,
            perm_focus,
            input_entity,
            draft,
            uncontrolled_mode,
            uncontrolled_perm,
            perm_open,
            perm_highlight,
            started,
            measured_w,
        ) = {
            let s = state.read(cx);
            (
                s.root_focus.clone(),
                s.mode_focus.clone(),
                s.perm_focus.clone(),
                s.input.clone(),
                s.draft.clone(),
                s.mode,
                s.permission,
                s.perm_open,
                s.perm_highlight,
                s.started,
                s.measured_width,
            )
        };

        let active_mode = self.mode.unwrap_or(uncontrolled_mode);
        let active_perm = self.permission.unwrap_or(uncontrolled_perm);
        let perm_disabled = active_mode == RunMode::Chat;
        let show_perm_menu = perm_open && !perm_disabled;

        let width_px = self.width.map(f32::from).or(measured_w).unwrap_or(520.0);
        let narrow = px(width_px) <= NARROW_BP;

        if is_running && !is_frozen {
            window.request_animation_frame();
        }
        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        let caret_alpha = if is_running && !is_frozen {
            let p = (anim_ms % CARET_PERIOD_MS) / CARET_PERIOD_MS;
            let wave = if p < 0.5 { p * 2. } else { (1. - p) * 2. };
            0.25 + 0.75 * Easing::EaseInOut.sample(wave)
        } else {
            1.0
        };

        let dot_alphas: [f32; 3] = if is_running && !is_frozen {
            std::array::from_fn(|i| {
                let shifted = (anim_ms + i as f32 * 200.) % DOTS_PERIOD_MS;
                let p = shifted / DOTS_PERIOD_MS;
                let wave = if p < 0.5 { p * 2. } else { (1. - p) * 2. };
                0.3 + 0.7 * Easing::EaseInOut.sample(wave)
            })
        } else {
            [1.0, 1.0, 1.0]
        };

        let mark_bits = pixel_mark(self.agent.id.as_ref());

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Log card (.ui-rcl__log)
        let log_h = if narrow { px(280.) } else { px(252.) };
        let indent_l = if narrow { px(0.) } else { px(24.) };

        let log_card: AnyElement = if let Some(prompt_text) = &self.prompt {
            let prompt_bubble = div().w_full().flex().justify_end().child(
                div()
                    .max_w(px((width_px - 40.).max(160.) * 0.82))
                    .py(px(8.))
                    .px(px(13.))
                    .rounded_tl(px(16.))
                    .rounded_tr(px(16.))
                    .rounded_bl(px(16.))
                    .rounded_br(px(5.))
                    .bg(look.subtle)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child(prompt_text.clone()),
            );

            let status_label = match self.status {
                RunStatus::Running => {
                    if self.answer.is_empty() && self.steers.is_empty() {
                        "Thinking"
                    } else if !self.steers.is_empty() {
                        "Writing · steered"
                    } else {
                        "Writing"
                    }
                }
                RunStatus::Stopped => "Stopped",
                RunStatus::Error => "Connection lost",
                RunStatus::Done => "Done",
                RunStatus::Idle => "",
            };
            let status_col = if self.status == RunStatus::Error {
                look.alert
            } else {
                look.muted
            };

            let agent_row = div()
                .mt(px(14.))
                .h(px(20.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(pixel_mark_el(mark_bits, look.mark))
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .child(self.agent.name.clone()),
                )
                .when(!status_label.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .text_color(status_col)
                            .child(status_label),
                    )
                });

            // Answer content with inline steer pills and indicator
            let answer_el: AnyElement =
                if is_running && self.answer.is_empty() && self.steers.is_empty() {
                    div()
                        .flex_1()
                        .mt(px(6.))
                        .pl(indent_l)
                        .flex()
                        .items_start()
                        .child(
                            div().h(px(20.)).flex().items_center().gap(px(4.)).children(
                                dot_alphas
                                    .into_iter()
                                    .map(|a| thinking_dot_el(look.muted.opacity(a))),
                            ),
                        )
                        .into_any_element()
                } else {
                    let parts = split_answer_with_steers(self.answer.as_ref(), &self.steers);
                    let mut paragraphs: Vec<Vec<AnyElement>> = vec![Vec::new()];

                    for part in parts {
                        match part {
                            AnswerPart::Text(chunk) => {
                                for (line_i, line) in chunk.split('\n').enumerate() {
                                    if line_i > 0 {
                                        paragraphs.push(Vec::new());
                                    }
                                    if let Some(cur) = paragraphs.last_mut() {
                                        for piece in split_flow_pieces(line) {
                                            cur.push(
                                                div()
                                                    .h(px(20.))
                                                    .flex()
                                                    .items_center()
                                                    .text_size(px(14.))
                                                    .line_height(px(20.))
                                                    .text_color(look.ink)
                                                    .whitespace_nowrap()
                                                    .child(piece.to_owned())
                                                    .into_any_element(),
                                            );
                                        }
                                    }
                                }
                            }
                            AnswerPart::Steer(steer_text) => {
                                if let Some(cur) = paragraphs.last_mut() {
                                    cur.push(
                                        div()
                                            .h(px(20.))
                                            .pl(px(6.))
                                            .pr(px(8.))
                                            .mx(px(4.))
                                            .rounded_full()
                                            .bg(look.steer_bg)
                                            .flex()
                                            .items_center()
                                            .gap(px(4.))
                                            .text_size(px(12.5))
                                            .line_height(px(20.))
                                            .text_color(look.info)
                                            .whitespace_nowrap()
                                            .child(icon_steer(look.info))
                                            .child(steer_text.to_owned())
                                            .into_any_element(),
                                    );
                                }
                            }
                        }
                    }

                    // Trailing indicator on last paragraph
                    if let Some(last_p) = paragraphs.last_mut() {
                        match self.status {
                            RunStatus::Running => {
                                last_p.push(
                                    div()
                                        .w(px(7.))
                                        .h(px(14.))
                                        .ml(px(2.))
                                        .rounded(px(2.))
                                        .bg(look.ink.opacity(caret_alpha))
                                        .into_any_element(),
                                );
                            }
                            RunStatus::Stopped => {
                                last_p.push(
                                    div()
                                        .w(px(2.))
                                        .h(px(14.))
                                        .ml(px(3.))
                                        .rounded(px(1.))
                                        .bg(look.faint)
                                        .into_any_element(),
                                );
                            }
                            RunStatus::Error => {
                                last_p.push(
                                    div()
                                        .w(px(2.))
                                        .h(px(14.))
                                        .ml(px(3.))
                                        .rounded(px(1.))
                                        .bg(look.alert)
                                        .into_any_element(),
                                );
                            }
                            RunStatus::Idle | RunStatus::Done => {}
                        }
                    }

                    div()
                        .flex_1()
                        .mt(px(6.))
                        .pl(indent_l)
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .children(paragraphs.into_iter().map(|items| {
                            div()
                                .w_full()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .children(items)
                        }))
                        .into_any_element()
                };

            // After bar (.ui-rcl__after)
            let words = self.answer.split_whitespace().count();
            let note_el: AnyElement = match self.status {
                RunStatus::Running => div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child(
                        div()
                            .min_w(px(20.))
                            .h(px(18.))
                            .px(px(4.))
                            .rounded(px(4.))
                            .bg(look.subtle)
                            .border_1()
                            .border_color(look.hair)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .text_color(look.muted)
                            .child("Esc"),
                    )
                    .child("to stop")
                    .into_any_element(),
                RunStatus::Stopped | RunStatus::Error => {
                    let msg = if words == 0 {
                        "Stopped before it answered".to_owned()
                    } else if self.status == RunStatus::Error {
                        "Stopped mid-answer".to_owned()
                    } else if words == 1 {
                        "Stopped at 1 word".to_owned()
                    } else {
                        format!("Stopped at {words} words")
                    };
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .child(msg)
                        .into_any_element()
                }
                RunStatus::Done => {
                    let msg = match self.took {
                        Some(secs) => format!("Done in {}", format_took(secs)),
                        None => "Done".to_owned(),
                    };
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .child(msg)
                        .into_any_element()
                }
                RunStatus::Idle => div().into_any_element(),
            };

            let mut after_actions: Vec<AnyElement> = Vec::new();
            if matches!(self.status, RunStatus::Stopped | RunStatus::Error) {
                let cb_res = self.on_resume.clone();
                let fh_res = root_focus.clone();
                after_actions.push(
                    div()
                        .id(ElementId::from((self.id.clone(), "resume")))
                        .role(Role::Button)
                        .aria_label("Resume")
                        .test_support()
                        .h(px(30.))
                        .pl(px(9.))
                        .pr(px(11.))
                        .rounded_full()
                        .bg(look.solid)
                        .hover(|s| s.opacity(0.9))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.on_solid)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh_res.focus(window, cx);
                            if let Some(f) = &cb_res {
                                f(window, cx);
                            }
                        })
                        .child(icon_play(look.on_solid))
                        .child("Resume")
                        .into_any_element(),
                );
            }
            if matches!(
                self.status,
                RunStatus::Stopped | RunStatus::Error | RunStatus::Done
            ) {
                let cb_ret = self.on_retry.clone();
                let fh_ret = root_focus.clone();
                let wash = look.wash;
                let ink = look.ink;
                after_actions.push(
                    div()
                        .id(ElementId::from((self.id.clone(), "retry")))
                        .role(Role::Button)
                        .aria_label("Retry")
                        .test_support()
                        .h(px(30.))
                        .pl(px(9.))
                        .pr(px(11.))
                        .rounded_full()
                        .hover(move |s| s.bg(wash).text_color(ink))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh_ret.focus(window, cx);
                            if let Some(f) = &cb_ret {
                                f(window, cx);
                            }
                        })
                        .child(icon_retry(look.muted))
                        .child("Retry")
                        .into_any_element(),
                );
            }
            if matches!(self.status, RunStatus::Stopped | RunStatus::Error) {
                let cb_dis = self.on_dismiss.clone();
                let fh_dis = root_focus.clone();
                let wash = look.wash;
                let ink = look.ink;
                after_actions.push(
                    div()
                        .id(ElementId::from((self.id.clone(), "dismiss")))
                        .role(Role::Button)
                        .aria_label("Dismiss")
                        .test_support()
                        .h(px(30.))
                        .pl(px(9.))
                        .pr(px(11.))
                        .rounded_full()
                        .hover(move |s| s.bg(wash).text_color(ink))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh_dis.focus(window, cx);
                            if let Some(f) = &cb_dis {
                                f(window, cx);
                            }
                        })
                        .child(icon_x(look.muted))
                        .child("Dismiss")
                        .into_any_element(),
                );
            }

            let after_bar = div()
                .w_full()
                .min_h(px(28.))
                .mt(px(10.))
                .pl(indent_l)
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(note_el)
                .when(!after_actions.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .children(after_actions),
                    )
                });

            div()
                .id(ElementId::from((self.id.clone(), "log")))
                .w_full()
                .h(log_h)
                .when(narrow, |d| d.pt(px(14.)).px(px(12.)).pb(px(8.)))
                .when(!narrow, |d| d.pt(px(16.)).px(px(16.)).pb(px(8.)))
                .rounded(px(16.))
                .bg(look.card)
                .shadow(look.shadow.clone())
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .child(prompt_bubble)
                .child(agent_row)
                .child(answer_el)
                .child(after_bar)
                .into_any_element()
        } else {
            // Empty idle state
            div()
                .w_full()
                .h(log_h)
                .when(narrow, |d| d.pt(px(14.)).px(px(12.)).pb(px(8.)))
                .when(!narrow, |d| d.pt(px(16.)).px(px(16.)).pb(px(8.)))
                .rounded(px(16.))
                .bg(look.card)
                .shadow(look.shadow.clone())
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .child(pixel_mark_el(mark_bits, look.mark))
                .child(
                    div()
                        .max_w(px(270.))
                        .text_center()
                        .text_size(px(13.))
                        .line_height(px(19.))
                        .text_color(look.muted)
                        .child(format!(
                            "Ask {} anything – steer it or stop it while it works.",
                            self.agent.name
                        )),
                )
                .into_any_element()
        };

        // Queue list (.ui-rcl__queue) above composer card
        let queue_el = (!self.queue.is_empty()).then(|| {
            let overflow_fade = self.queue.len() > 4;
            let mut rows = Vec::with_capacity(self.queue.len());
            for (idx, item) in self.queue.iter().enumerate() {
                let ord_label = if idx == 0 {
                    "Next".to_owned()
                } else {
                    format!("#{}", idx + 1)
                };
                let cb_unq = self.on_unqueue.clone();
                let item_id = item.id.clone();
                let fh_unq = root_focus.clone();
                let wash = look.wash;

                rows.push(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("qrow-{}", item.id),
                        )))
                        .role(Role::ListItem)
                        .w_full()
                        .h(px(30.))
                        .pl(px(8.))
                        .pr(px(2.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icon_queue(look.muted))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.ink)
                                .child(item.text.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .font(tnum_font.clone())
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(look.faint)
                                .child(ord_label),
                        )
                        .child(
                            div()
                                .id(ElementId::from((
                                    self.id.clone(),
                                    format!("unq-{}", item.id),
                                )))
                                .role(Role::Button)
                                .aria_label(format!("Remove queued {}", item.id))
                                .test_support()
                                .flex_none()
                                .size(px(24.))
                                .rounded(px(6.))
                                .hover(move |s| s.bg(wash))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    fh_unq.focus(window, cx);
                                    if let Some(f) = &cb_unq {
                                        f(item_id.as_ref(), window, cx);
                                    }
                                })
                                .child(icon_x(look.muted)),
                        ),
                );
            }

            div()
                .relative()
                .w_full()
                .pt(px(2.))
                .px(px(6.))
                .pb(px(4.))
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "queue")))
                        .role(Role::List)
                        .w_full()
                        .max_h(px(128.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .children(rows),
                )
                .when(overflow_fade, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(24.))
                            .bg(linear_gradient(
                                180.,
                                linear_color_stop(look.tray.opacity(0.), 0.),
                                linear_color_stop(look.tray, 1.),
                            )),
                    )
                })
        });

        // Mode segmented toggle (.ui-rcl__mode)
        let st_mode_key = state.clone();
        let on_mode_key = self.on_mode_change.clone();
        let mode_btn = |target: RunMode, label: &'static str| {
            let selected = active_mode == target;
            let st_m = state.clone();
            let fh_m = mode_focus.clone();
            let on_m = self.on_mode_change.clone();
            let ink = look.ink;
            div()
                .id(ElementId::from((self.id.clone(), format!("mode-{label}"))))
                .role(Role::Button)
                .aria_label(label)
                .test_support()
                .h(px(24.))
                .px(px(10.))
                .rounded(px(5.))
                .when(selected, |d| d.bg(look.card).shadow(look.shadow.clone()))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if selected { look.ink } else { look.muted })
                .when(!selected, |d| d.hover(move |s| s.text_color(ink)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    fh_m.focus(window, cx);
                    if !controlled_mode {
                        st_m.update(cx, |s, cx| {
                            s.mode = target;
                            if target == RunMode::Chat {
                                s.perm_open = false;
                            }
                            cx.notify();
                        });
                    } else if target == RunMode::Chat {
                        st_m.update(cx, |s, cx| {
                            s.perm_open = false;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_m {
                        cb(target, window, cx);
                    }
                })
                .child(label)
        };

        let mode_toggle = div()
            .id(ElementId::from((self.id.clone(), "mode-group")))
            .role(Role::Group)
            .track_focus(&mode_focus)
            .p(px(2.))
            .rounded(px(7.))
            .bg(look.subtle)
            .border_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let next = match ev.keystroke.key.as_str() {
                    "left" => Some(RunMode::Chat),
                    "right" => Some(RunMode::Act),
                    _ => None,
                };
                if let Some(target) = next {
                    if !controlled_mode {
                        st_mode_key.update(cx, |s, cx| {
                            s.mode = target;
                            if target == RunMode::Chat {
                                s.perm_open = false;
                            }
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_mode_key {
                        cb(target, window, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .child(mode_btn(RunMode::Chat, "Chat"))
            .child(mode_btn(RunMode::Act, "Act"));

        // Permission trigger button + popover menu
        let is_full = active_perm == RunPermission::Full;
        let perm_fg = if is_full { look.alert } else { look.muted };
        let perm_hover_bg = if is_full { look.alert_soft } else { look.wash };
        let perm_hover_fg = if is_full { look.alert } else { look.ink };

        let st_perm_btn = state.clone();
        let fh_perm_btn = perm_focus.clone();

        let perm_trigger = div()
            .id(ElementId::from((self.id.clone(), "perm-btn")))
            .role(Role::Button)
            .aria_label("Permission level")
            .test_support()
            .h(px(28.))
            .px(px(8.))
            .rounded(px(7.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.5))
            .line_height(px(16.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(perm_fg)
            .when(perm_disabled, |d| d.opacity(0.45))
            .when(!perm_disabled, |d| {
                d.cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(perm_hover_bg).text_color(perm_hover_fg))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                if perm_disabled {
                    return;
                }
                let opening = st_perm_btn.update(cx, |s, cx| {
                    s.perm_open = !s.perm_open;
                    if s.perm_open {
                        s.perm_highlight = active_perm.index();
                    }
                    cx.notify();
                    s.perm_open
                });
                if opening {
                    fh_perm_btn.focus(window, cx);
                }
            })
            .child(icon_perm(active_perm, perm_fg))
            .when(!narrow, |d| d.child(active_perm.label()))
            .child(icon_chevron_down(perm_fg));

        let perm_menu = show_perm_menu.then(|| {
            let st_pk = state.clone();
            let on_pk = self.on_permission_change.clone();
            let fh_pk = root_focus.clone();

            let mut opt_els = Vec::with_capacity(PERM_OPTIONS.len());
            for (idx, opt) in PERM_OPTIONS.iter().copied().enumerate() {
                let is_sel = opt == active_perm;
                let is_hl = idx == perm_highlight;
                let opt_alert = opt == RunPermission::Full;
                let opt_fg = if opt_alert { look.alert } else { look.ink };
                let opt_bg = if is_hl {
                    if opt_alert {
                        look.alert_soft
                    } else {
                        look.wash
                    }
                } else {
                    Hsla::transparent_black()
                };
                let hover_bg = if opt_alert {
                    look.alert_soft
                } else {
                    look.wash
                };
                let st_o = state.clone();
                let on_o = self.on_permission_change.clone();
                let fh_o = root_focus.clone();

                opt_els.push(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("perm-opt-{idx}"),
                        )))
                        .role(Role::Button)
                        .aria_label(opt.label())
                        .test_support()
                        .w_full()
                        .px(px(8.))
                        .py(px(7.))
                        .rounded(px(8.))
                        .bg(opt_bg)
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_start()
                        .gap(px(9.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh_o.focus(window, cx);
                            st_o.update(cx, |s, cx| {
                                if !controlled_perm {
                                    s.permission = opt;
                                }
                                s.perm_open = false;
                                s.perm_highlight = idx;
                                cx.notify();
                            });
                            if let Some(cb) = &on_o {
                                cb(opt, window, cx);
                            }
                        })
                        .child(div().mt(px(2.)).flex_none().child(icon_perm(opt, opt_fg)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .line_height(px(18.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(opt_fg)
                                        .child(opt.label()),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .line_height(px(16.))
                                        .text_color(look.muted)
                                        .child(opt.description()),
                                ),
                        )
                        .when(is_sel, |d| {
                            d.child(div().mt(px(3.)).flex_none().child(icon_check(opt_fg)))
                        }),
                );
            }

            div()
                .id(ElementId::from((self.id.clone(), "perm-menu")))
                .role(Role::Group)
                .track_focus(&perm_focus)
                .absolute()
                .left(px(0.))
                .bottom(px(34.))
                .w(px(272.))
                .p(px(4.))
                .rounded(px(12.))
                .bg(look.pop)
                .shadow(look.shadow_pop.clone())
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_key_down(
                    move |ev: &KeyDownEvent, window, cx| match ev.keystroke.key.as_str() {
                        "down" => {
                            st_pk.update(cx, |s, cx| {
                                s.perm_highlight = (s.perm_highlight + 1) % PERM_OPTIONS.len();
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }
                        "up" => {
                            st_pk.update(cx, |s, cx| {
                                s.perm_highlight = (s.perm_highlight + PERM_OPTIONS.len() - 1)
                                    % PERM_OPTIONS.len();
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }
                        "home" => {
                            st_pk.update(cx, |s, cx| {
                                s.perm_highlight = 0;
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }
                        "end" => {
                            st_pk.update(cx, |s, cx| {
                                s.perm_highlight = PERM_OPTIONS.len() - 1;
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }
                        "enter" | "space" => {
                            let idx = st_pk.read(cx).perm_highlight.min(PERM_OPTIONS.len() - 1);
                            let chosen = PERM_OPTIONS[idx];
                            st_pk.update(cx, |s, cx| {
                                if !controlled_perm {
                                    s.permission = chosen;
                                }
                                s.perm_open = false;
                                cx.notify();
                            });
                            fh_pk.focus(window, cx);
                            if let Some(cb) = &on_pk {
                                cb(chosen, window, cx);
                            }
                            cx.stop_propagation();
                        }
                        "escape" => {
                            st_pk.update(cx, |s, cx| {
                                s.perm_open = false;
                                cx.notify();
                            });
                            fh_pk.focus(window, cx);
                            cx.stop_propagation();
                        }
                        _ => {}
                    },
                )
                .children(opt_els)
        });

        let perm_wrap = div()
            .relative()
            .child(perm_trigger)
            .when_some(perm_menu, |d, m| d.child(m));

        // Context ring meter (.ui-rcl__ctx)
        let ctx_el = self.context.map(|c| {
            let pct = (c * 100.0).round() as u32;
            let col = if c >= 0.8 { look.warn } else { look.muted };
            div()
                .h(px(28.))
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(5.))
                .child(context_ring_el(c, look.line, col))
                .when(!narrow, |d| {
                    d.child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(col)
                            .child(format!("{pct}%")),
                    )
                })
        });

        // Right submit / stop / steer / queue controls
        let has_draft = !draft.trim().is_empty();
        let right_controls: AnyElement = if is_running && has_draft {
            let st_q = state.clone();
            let fh_q = root_focus.clone();
            let on_q = self.on_queue.clone();
            let wash = look.wash;

            let st_s = state.clone();
            let fh_s = root_focus.clone();
            let on_s = self.on_steer.clone();

            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "queue-btn")))
                        .role(Role::Button)
                        .aria_label("Queue")
                        .test_support()
                        .h(px(30.))
                        .pl(px(10.))
                        .pr(px(12.))
                        .rounded_full()
                        .bg(look.subtle)
                        .hover(move |s| s.bg(wash))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh_q.focus(window, cx);
                            if let Some(text) = st_q.update(cx, |s, cx| s.take_draft(window, cx))
                                && let Some(cb) = &on_q
                            {
                                cb(&text, window, cx);
                            }
                        })
                        .child(icon_queue(look.ink))
                        .child("Queue"),
                )
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "steer-btn")))
                        .role(Role::Button)
                        .aria_label("Steer")
                        .test_support()
                        .h(px(30.))
                        .pl(px(10.))
                        .pr(px(12.))
                        .rounded_full()
                        .bg(look.solid)
                        .hover(|s| s.opacity(0.9))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.on_solid)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh_s.focus(window, cx);
                            if let Some(text) = st_s.update(cx, |s, cx| s.take_draft(window, cx))
                                && let Some(cb) = &on_s
                            {
                                cb(&text, window, cx);
                            }
                        })
                        .child(icon_steer(look.on_solid))
                        .child("Steer"),
                )
                .into_any_element()
        } else if is_running {
            let on_stop_btn = self.on_stop.clone();
            let fh_stop = root_focus.clone();
            div()
                .id(ElementId::from((self.id.clone(), "stop-btn")))
                .role(Role::Button)
                .aria_label("Stop")
                .test_support()
                .size(px(30.))
                .rounded_full()
                .bg(look.solid)
                .hover(|s| s.opacity(0.9))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    fh_stop.focus(window, cx);
                    if let Some(cb) = &on_stop_btn {
                        cb(window, cx);
                    }
                })
                .child(div().size(px(10.)).rounded(px(2.)).bg(look.on_solid))
                .into_any_element()
        } else {
            let st_send = state.clone();
            let fh_send = root_focus.clone();
            let on_send_btn = self.on_send.clone();
            div()
                .id(ElementId::from((self.id.clone(), "send-btn")))
                .role(Role::Button)
                .aria_label("Send")
                .test_support()
                .size(px(30.))
                .rounded_full()
                .bg(if has_draft { look.solid } else { look.wash })
                .flex()
                .items_center()
                .justify_center()
                .when(has_draft, |d| {
                    d.cursor(CursorStyle::PointingHand)
                        .hover(|s| s.opacity(0.9))
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    if !has_draft {
                        return;
                    }
                    fh_send.focus(window, cx);
                    if let Some(text) = st_send.update(cx, |s, cx| s.take_draft(window, cx))
                        && let Some(cb) = &on_send_btn
                    {
                        cb(&text, window, cx);
                    }
                })
                .child(icon_arrow_up(if has_draft {
                    look.on_solid
                } else {
                    look.faint
                }))
                .into_any_element()
        };

        // Composer card (.ui-rcl__write)
        let st_in_key = state.clone();
        let on_send_k = self.on_send.clone();
        let on_steer_k = self.on_steer.clone();
        let on_queue_k = self.on_queue.clone();
        let on_stop_k = self.on_stop.clone();

        let write_card = div()
            .relative()
            .w_full()
            .pt(px(12.))
            .px(px(10.))
            .pb(px(10.))
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.shadow)
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .h(px(40.))
                    .px(px(4.))
                    .font_family(theme.font_family.clone())
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        let key = ev.keystroke.key.as_str();
                        let mods = &ev.keystroke.modifiers;
                        if key == "enter" {
                            if mods.shift {
                                return;
                            }
                            if mods.alt && !mods.control && !mods.platform {
                                if is_running
                                    && let Some(text) =
                                        st_in_key.update(cx, |s, cx| s.take_draft(window, cx))
                                    && let Some(cb) = &on_queue_k
                                {
                                    cb(&text, window, cx);
                                }
                                cx.stop_propagation();
                            } else if !mods.control && !mods.platform {
                                if let Some(text) =
                                    st_in_key.update(cx, |s, cx| s.take_draft(window, cx))
                                {
                                    if is_running {
                                        if let Some(cb) = &on_steer_k {
                                            cb(&text, window, cx);
                                        }
                                    } else if let Some(cb) = &on_send_k {
                                        cb(&text, window, cx);
                                    }
                                }
                                cx.stop_propagation();
                            }
                        } else if key == "escape" {
                            let closed_menu = st_in_key.update(cx, |s, cx| {
                                if s.perm_open {
                                    s.perm_open = false;
                                    cx.notify();
                                    true
                                } else {
                                    false
                                }
                            });
                            if !closed_menu
                                && is_running
                                && let Some(cb) = &on_stop_k
                            {
                                cb(window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
                    .child(Textarea::new(&input_entity)),
            )
            .child(
                div()
                    .w_full()
                    .mt(px(8.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(mode_toggle)
                            .child(perm_wrap)
                            .when_some(ctx_el, |d, c| d.child(c)),
                    )
                    .child(right_controls),
            );

        // Width probe for responsive narrow breakpoint
        let st_measure = state.clone();
        let measure_overlay = canvas(
            move |b: Bounds<Pixels>, _, cx| {
                let w = f32::from(b.size.width);
                if w > 0. {
                    let prev = st_measure.read(cx).measured_width;
                    if prev.map(|p| (p - w).abs() > 0.5).unwrap_or(true) {
                        let st = st_measure.clone();
                        cx.defer(move |cx| {
                            st.update(cx, |s, cx| {
                                s.measured_width = Some(w);
                                cx.notify();
                            });
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let st_root_key = state.clone();
        let on_stop_root = self.on_stop;
        let st_root_click = state;
        let fh_root_click = root_focus.clone();

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label("Run controls")
            .track_focus(&root_focus)
            .relative()
            .w_full()
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .flex()
            .flex_col()
            .gap(px(4.))
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .on_click(move |_, window, cx| {
                fh_root_click.focus(window, cx);
                st_root_click.update(cx, |s, cx| {
                    if s.perm_open {
                        s.perm_open = false;
                        cx.notify();
                    }
                });
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key.as_str() == "escape" {
                    let closed = st_root_key.update(cx, |s, cx| {
                        if s.perm_open {
                            s.perm_open = false;
                            cx.notify();
                            true
                        } else {
                            false
                        }
                    });
                    if !closed
                        && is_running
                        && let Some(cb) = &on_stop_root
                    {
                        cb(window, cx);
                    }
                    cx.stop_propagation();
                }
            });

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(measure_overlay))
            .child(log_card)
            .when_some(queue_el, |d, q| d.child(q))
            .child(write_card)
    }
}

fn pixel_mark_el(bits: [bool; 9], color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let cell = px(3.);
            let gap = px(1.5);
            let total = cell * 3. + gap * 2.;
            let ox = b.origin.x + (b.size.width - total) * 0.5;
            let oy = b.origin.y + (b.size.height - total) * 0.5;
            for row in 0..3 {
                for col in 0..3 {
                    if bits[row * 3 + col] {
                        let x = ox + (cell + gap) * col as f32;
                        let y = oy + (cell + gap) * row as f32;
                        let rect = Bounds::new(point(x, y), gpui_kit::size(cell, cell));
                        paint_rounded(rect, px(0.75), color, window);
                    }
                }
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

fn thinking_dot_el(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            paint_circle(b.center(), b.size.width * 0.5, color, window);
        },
    )
    .flex_none()
    .size(px(5.))
    .into_any_element()
}

fn context_ring_el(ratio: f32, track: Hsla, fill: Hsla) -> AnyElement {
    let clamped = ratio.clamp(0.0, 1.0);
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let c = b.center();
            let r = b.size.width * (6.0 / 16.0);
            let sw = b.size.width * (2.0 / 16.0);
            let radii = point(r, r);

            // Full track ring
            let mut bg = PathBuilder::stroke(sw);
            bg.move_to(point(c.x + r, c.y));
            bg.arc_to(radii, px(0.), false, true, point(c.x, c.y + r));
            bg.arc_to(radii, px(0.), false, true, point(c.x - r, c.y));
            bg.arc_to(radii, px(0.), false, true, point(c.x, c.y - r));
            bg.arc_to(radii, px(0.), false, true, point(c.x + r, c.y));
            if let Ok(path) = bg.build() {
                window.paint_path(path, track);
            }

            if clamped <= 0.001 {
                return;
            }

            let sweep = clamped * TAU;
            let segs = (sweep / FRAC_PI_2).ceil().max(1.0) as usize;
            let step = sweep / segs as f32;
            let pt = |theta: f32| {
                let (s, cs) = theta.sin_cos();
                point(c.x + r * cs, c.y + r * s)
            };
            let start = -FRAC_PI_2;
            let mut fg = PathBuilder::stroke(sw);
            fg.move_to(pt(start));
            for i in 1..=segs {
                fg.arc_to(radii, px(0.), false, true, pt(start + step * i as f32));
            }
            if let Ok(path) = fg.build() {
                window.paint_path(path, fill);
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn icon_steer(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.35 / 12.0);
            let r = b.size.width * (1.6 / 12.0);
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(2.5, 2.2));
            stem.line_to(p(2.5, 5.8));
            stem.arc_to(point(r, r), px(0.), false, false, p(4.1, 7.4));
            stem.line_to(p(9.5, 7.4));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(7.1, 5.1));
            head.line_to(p(9.5, 7.4));
            head.line_to(p(7.1, 9.7));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_queue(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 13., x, y);
            let sw = b.size.width * (1.35 / 13.0);
            for (y, end_x) in [(3.4, 10.5), (6.5, 10.5), (9.6, 7.8)] {
                let mut line = PathBuilder::stroke(sw);
                line.move_to(p(2.5, y));
                line.line_to(p(end_x, y));
                if let Ok(path) = line.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_play(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(3.2, 2.0));
            pb.line_to(p(9.8, 6.0));
            pb.line_to(p(3.2, 10.0));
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

fn icon_retry(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let c = b.center();
            let r = b.size.width * (4.2 / 13.0);
            let sw = b.size.width * (1.4 / 13.0);
            let radii = point(r, r);
            let pt = |theta: f32| {
                let (s, cs) = theta.sin_cos();
                point(c.x + r * cs, c.y + r * s)
            };
            let mut arc = PathBuilder::stroke(sw);
            arc.move_to(pt(-0.4));
            arc.arc_to(radii, px(0.), false, true, pt(1.2));
            arc.arc_to(radii, px(0.), false, true, pt(2.8));
            arc.arc_to(radii, px(0.), false, true, pt(4.3));
            if let Ok(path) = arc.build() {
                window.paint_path(path, color);
            }
            let p = |x: f32, y: f32| p_box(b, 13., x, y);
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(8.2, 2.0));
            head.line_to(p(10.6, 3.4));
            head.line_to(p(9.1, 5.7));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_x(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.45 / 12.0);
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

fn icon_arrow_up(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.7 / 14.0);
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(7.0, 11.2));
            stem.line_to(p(7.0, 3.2));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(3.7, 6.4));
            head.line_to(p(7.0, 3.1));
            head.line_to(p(10.3, 6.4));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_chevron_down(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.4 / 12.0));
            pb.move_to(p(3.2, 4.6));
            pb.line_to(p(6.0, 7.6));
            pb.line_to(p(8.8, 4.6));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_check(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 13., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.6 / 13.0));
            pb.move_to(p(2.6, 6.8));
            pb.line_to(p(5.2, 9.4));
            pb.line_to(p(10.4, 3.9));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_perm(perm: RunPermission, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.4 / 14.0);
            match perm {
                RunPermission::Ask => {
                    let mut shield = PathBuilder::stroke(sw);
                    shield.move_to(p(7.0, 1.8));
                    shield.line_to(p(11.6, 3.6));
                    shield.line_to(p(11.6, 7.1));
                    shield.cubic_bezier_to(p(7.0, 12.2), p(11.6, 9.8), p(9.5, 11.4));
                    shield.cubic_bezier_to(p(2.4, 7.1), p(4.5, 11.4), p(2.4, 9.8));
                    shield.line_to(p(2.4, 3.6));
                    shield.close();
                    if let Ok(path) = shield.build() {
                        window.paint_path(path, color);
                    }
                }
                RunPermission::Edits => {
                    let mut pen = PathBuilder::stroke(sw);
                    pen.move_to(p(9.6, 2.4));
                    pen.line_to(p(11.6, 4.4));
                    pen.line_to(p(5.2, 10.8));
                    pen.line_to(p(2.4, 11.6));
                    pen.line_to(p(3.2, 8.8));
                    pen.close();
                    if let Ok(path) = pen.build() {
                        window.paint_path(path, color);
                    }
                }
                RunPermission::Full => {
                    let mut bolt = PathBuilder::fill();
                    bolt.move_to(p(7.9, 1.6));
                    bolt.line_to(p(2.8, 7.8));
                    bolt.line_to(p(6.8, 7.8));
                    bolt.line_to(p(5.9, 12.4));
                    bolt.line_to(p(11.2, 6.2));
                    bolt.line_to(p(7.2, 6.2));
                    bolt.close();
                    if let Ok(path) = bolt.build() {
                        window.paint_path(path, color);
                    }
                }
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}
