//! riff-uiux `MessageActions` and `MessageText`: compact action bar under an AI
//! message — Copy (with checkmark confirmation), Regenerate (with spinner and
//! inline version switcher `‹ 2 / 3 ›`), Thumbs up / down (with expandable
//! feedback panel and optional "Other" input), and Read aloud (with 4-bar
//! animated equalizer).

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::Easing;
use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ClipboardItem, Context, CursorStyle, Edges,
    ElementId, Entity, Focusable as _, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, canvas,
    div, font, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{format_grouped, mix, tabular_figures};
use crate::theme::RiffTheme;
use crate::tooltip::Tooltip;
use style::{
    BTN_SIZE, CHIP_HEIGHT, CLOSE_SIZE, ICON_SIZE, INPUT_HEIGHT, Look, PANEL_MAX_WIDTH,
    STEP_ICON_SIZE, STEP_WIDTH,
};

const DEFAULT_ACTIONS: &[MessageActionKey] = &[
    MessageActionKey::Copy,
    MessageActionKey::Regenerate,
    MessageActionKey::Feedback,
    MessageActionKey::Speak,
];
const DEFAULT_REASONS: &[&str] = &[
    "Not accurate",
    "Too long",
    "Didn't follow instructions",
    "Other",
];
const COPY_FLASH_MS: u64 = 1600;
const SENT_CLOSE_MS: u64 = 1500;

/// Which action button slots appear in [`MessageActions`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MessageActionKey {
    Copy,
    Regenerate,
    Feedback,
    Speak,
}

/// User vote direction for [`MessageActions`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackKind {
    Up,
    Down,
}

pub type VersionChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;
pub type CopyHandler = Rc<dyn Fn(Option<&str>, &mut Window, &mut App) + 'static>;
pub type RegenerateHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
pub type FeedbackHandler =
    Rc<dyn Fn(Option<FeedbackKind>, Option<&str>, &mut Window, &mut App) + 'static>;
pub type SpeakHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;

/// Visual/state pin overrides for stories and deterministic tests.
#[derive(Clone, Debug, Default)]
pub struct MessageActionsPin {
    pub copied: Option<bool>,
    pub vote: Option<FeedbackKind>,
    pub panel_open: Option<bool>,
    pub selected_reason: Option<SharedString>,
    pub other_text: Option<SharedString>,
    pub sent: Option<bool>,
    pub hovered_bar: bool,
    pub freeze: Option<Duration>,
}

/// Companion wrapper matching riff-uiux's `MessageText` for rendering the active
/// version of an AI message above [`MessageActions`].
#[derive(IntoElement)]
pub struct MessageText {
    id: ElementId,
    _version: SharedString,
    content: AnyElement,
}

impl MessageText {
    pub fn new(
        id: impl Into<ElementId>,
        version: impl Into<SharedString>,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            _version: version.into(),
            content: content.into_any_element(),
        }
    }
}

impl RenderOnce for MessageText {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        div()
            .id(self.id)
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .font_family(theme.font_family.clone())
            .child(self.content)
    }
}

struct State {
    inner_version: usize,
    seen_count: usize,
    copied: bool,
    vote: Option<FeedbackKind>,
    panel: bool,
    reason: Option<SharedString>,
    other_input: Entity<InputState>,
    other_text: SharedString,
    sent: bool,
    inner_speaking: bool,
    bar_hovered: bool,
    started: Instant,
    spin_until: Option<Instant>,
    suppress_change: Rc<Cell<bool>>,
    pinned_other_applied: Option<SharedString>,
    _copy_task: Option<Task<()>>,
    _sent_task: Option<Task<()>>,
    _speak_task: Option<Task<()>>,
    _sub: Subscription,
}

impl State {
    fn new(
        initial_version: usize,
        count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let other_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Tell us more (optional)");
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("What went wrong, in your words".into()))
                    .with_value_exposed(true),
            );
            s
        });
        let suppress_change = Rc::new(Cell::new(false));
        let suppress = suppress_change.clone();
        let sub = cx.subscribe_in(
            &other_input,
            window,
            move |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    if suppress.get() {
                        return;
                    }
                    this.other_text = this.other_input.read(cx).value();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.submit_feedback_internal(cx);
                }
                InputEvent::Focus | InputEvent::Blur => {
                    cx.notify();
                }
            },
        );

        Self {
            inner_version: initial_version,
            seen_count: count,
            copied: false,
            vote: None,
            panel: false,
            reason: None,
            other_input,
            other_text: SharedString::default(),
            sent: false,
            inner_speaking: false,
            bar_hovered: false,
            started: Instant::now(),
            spin_until: None,
            suppress_change,
            pinned_other_applied: None,
            _copy_task: None,
            _sent_task: None,
            _speak_task: None,
            _sub: sub,
        }
    }

    fn set_other_input(
        &mut self,
        value: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.other_input.read(cx).value() == value {
            return;
        }
        self.suppress_change.set(true);
        self.other_input.update(cx, |s, cx| {
            s.set_value(value, window, cx);
        });
        self.suppress_change.set(false);
    }

    fn trigger_copy(&mut self, cx: &mut Context<Self>) {
        self.copied = true;
        cx.notify();
        self._copy_task = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(COPY_FLASH_MS))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.copied = false;
                cx.notify();
            });
        }));
    }

    fn trigger_spin(&mut self, cx: &mut Context<Self>) {
        self.spin_until = Some(Instant::now() + Duration::from_millis(640));
        cx.notify();
    }

    fn submit_feedback_internal(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let reason = self.reason.clone()?;
        if self.sent {
            return None;
        }
        let payload = if reason.as_ref() == "Other" {
            let trimmed = self.other_text.trim();
            if trimmed.is_empty() {
                "Other".to_owned()
            } else {
                trimmed.to_owned()
            }
        } else {
            reason.to_string()
        };
        self.sent = true;
        cx.notify();
        self._sent_task = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(SENT_CLOSE_MS))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.panel = false;
                cx.notify();
            });
        }));
        Some(payload)
    }

    fn start_uncontrolled_speak(&mut self, duration_ms: u64, cx: &mut Context<Self>) {
        self.inner_speaking = true;
        cx.notify();
        self._speak_task = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(duration_ms))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.inner_speaking = false;
                cx.notify();
            });
        }));
    }

    fn stop_uncontrolled_speak(&mut self, cx: &mut Context<Self>) {
        self._speak_task = None;
        self.inner_speaking = false;
        cx.notify();
    }
}

/// Quiet action bar under an AI message with Copy, Regenerate + version switcher,
/// Thumbs up/down + expandable feedback panel, and Read aloud equalizer.
#[derive(IntoElement)]
pub struct MessageActions {
    id: ElementId,
    text: Option<SharedString>,
    actions: Vec<MessageActionKey>,
    versions: usize,
    version: Option<usize>,
    default_version: Option<usize>,
    regenerating: bool,
    reasons: Vec<SharedString>,
    speaking: Option<bool>,
    speak_duration_ms: Option<u64>,
    quiet: bool,
    label: SharedString,
    width: Option<Pixels>,
    on_version_change: Option<VersionChangeHandler>,
    on_copy: Option<CopyHandler>,
    on_regenerate: Option<RegenerateHandler>,
    on_feedback: Option<FeedbackHandler>,
    on_speak: Option<SpeakHandler>,
    pin: Option<MessageActionsPin>,
}

impl MessageActions {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            text: None,
            actions: DEFAULT_ACTIONS.to_vec(),
            versions: 1,
            version: None,
            default_version: None,
            regenerating: false,
            reasons: DEFAULT_REASONS.iter().map(|&r| r.into()).collect(),
            speaking: None,
            speak_duration_ms: None,
            quiet: true,
            label: "Message actions".into(),
            width: None,
            on_version_change: None,
            on_copy: None,
            on_regenerate: None,
            on_feedback: None,
            on_speak: None,
            pin: None,
        }
    }

    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = MessageActionKey>) -> Self {
        let mut seen = Vec::new();
        for key in actions {
            if !seen.contains(&key) {
                seen.push(key);
            }
        }
        self.actions = seen;
        self
    }

    pub fn versions(mut self, count: usize) -> Self {
        self.versions = count.max(1);
        self
    }

    pub fn version(mut self, index: usize) -> Self {
        self.version = Some(index);
        self
    }

    pub fn default_version(mut self, index: usize) -> Self {
        self.default_version = Some(index);
        self
    }

    pub fn regenerating(mut self, regenerating: bool) -> Self {
        self.regenerating = regenerating;
        self
    }

    pub fn reasons(mut self, reasons: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.reasons = reasons.into_iter().map(Into::into).collect();
        self
    }

    pub fn speaking(mut self, speaking: bool) -> Self {
        self.speaking = Some(speaking);
        self
    }

    pub fn speak_duration_ms(mut self, ms: u64) -> Self {
        self.speak_duration_ms = Some(ms);
        self
    }

    pub fn quiet(mut self, quiet: bool) -> Self {
        self.quiet = quiet;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_version_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_version_change = Some(Rc::new(f));
        self
    }

    pub fn on_copy(mut self, f: impl Fn(Option<&str>, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    pub fn on_regenerate(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_regenerate = Some(Rc::new(f));
        self
    }

    pub fn on_feedback(
        mut self,
        f: impl Fn(Option<FeedbackKind>, Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_feedback = Some(Rc::new(f));
        self
    }

    pub fn on_speak(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_speak = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: MessageActionsPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for MessageActions {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();
        let count = self.versions.max(1);
        let initial_ver = self
            .default_version
            .unwrap_or(count.saturating_sub(1))
            .min(count.saturating_sub(1));

        let state: Entity<State> = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let mut s = State::new(initial_ver, count, window, cx);
            if let Some(p) = &pin {
                if let Some(c) = p.copied {
                    s.copied = c;
                }
                if let Some(v) = p.vote {
                    s.vote = Some(v);
                }
                if let Some(open) = p.panel_open {
                    s.panel = open;
                }
                if let Some(r) = &p.selected_reason {
                    s.reason = Some(r.clone());
                }
                if let Some(sent) = p.sent {
                    s.sent = sent;
                }
            }
            s
        });

        let (
            inner_version,
            copied,
            vote,
            panel_open,
            selected_reason,
            sent,
            inner_speaking,
            bar_hovered,
            started,
            spin_until,
            other_input,
        ) = state.update(cx, |s, cx| {
            if s.seen_count != count {
                if count > s.seen_count {
                    s.inner_version = count - 1;
                    s.vote = None;
                    s.panel = false;
                }
                s.seen_count = count;
            }
            if let Some(other) = pin.as_ref().and_then(|p| p.other_text.clone())
                && s.pinned_other_applied.as_ref() != Some(&other)
            {
                s.other_text = other.clone();
                s.set_other_input(other.clone(), window, cx);
                s.pinned_other_applied = Some(other);
            }
            (
                s.inner_version,
                s.copied,
                s.vote,
                s.panel,
                s.reason.clone(),
                s.sent,
                s.inner_speaking,
                s.bar_hovered,
                s.started,
                s.spin_until,
                s.other_input.clone(),
            )
        });

        let index = self
            .version
            .unwrap_or(inner_version)
            .min(count.saturating_sub(1));
        let playing = self.speaking.unwrap_or(inner_speaking);
        let active = copied || panel_open || playing || self.regenerating;
        let is_hovered = bar_hovered || pin.as_ref().is_some_and(|p| p.hovered_bar);
        let other_focused = other_input.read(cx).focus_handle(cx).is_focused(window);
        let bar_opacity = if self.quiet && !active && !is_hovered && !other_focused {
            0.6
        } else {
            1.0
        };

        let anim_ms = pin
            .as_ref()
            .and_then(|p| p.freeze)
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        let is_spinning_once = spin_until.is_some_and(|until| Instant::now() < until);
        if (playing || self.regenerating || is_spinning_once)
            && pin.as_ref().and_then(|p| p.freeze).is_none()
        {
            window.request_animation_frame();
        }

        let speak_duration_ms = self
            .speak_duration_ms
            .filter(|&d| d > 0)
            .unwrap_or_else(|| {
                let words = self
                    .text
                    .as_ref()
                    .map(|t| t.split_whitespace().count() as u64)
                    .unwrap_or(0);
                (words * 380).max(2600)
            });

        let mut bar_items: Vec<AnyElement> = Vec::new();
        for key in &self.actions {
            match key {
                MessageActionKey::Copy => {
                    let btn_id = ElementId::Name(format!("{}-copy", self.id).into());
                    let state_c = state.clone();
                    let text_c = self.text.clone();
                    let on_copy = self.on_copy.clone();
                    let glyph = if copied {
                        glyph_check(ICON_SIZE, look.ok, 2.0)
                    } else {
                        glyph_copy(look.muted)
                    };
                    let tip_text = if copied { "Copied" } else { "Copy" };
                    let mut btn = action_btn(
                        btn_id.clone(),
                        if copied { look.ok } else { look.muted },
                        None,
                        &look,
                        glyph,
                        move |window, cx| {
                            if let Some(t) = &text_c {
                                cx.write_to_clipboard(ClipboardItem::new_string(t.to_string()));
                            }
                            if let Some(cb) = &on_copy {
                                cb(text_c.as_deref(), window, cx);
                            }
                            state_c.update(cx, |s, cx| s.trigger_copy(cx));
                        },
                    );
                    if copied {
                        btn = div()
                            .relative()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(btn)
                            .child(
                                div()
                                    .absolute()
                                    .bottom(px(36.))
                                    .px(px(7.))
                                    .py(px(3.))
                                    .rounded(px(6.))
                                    .bg(look.tip_bg)
                                    .text_size(px(11.5))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.tip_text)
                                    .whitespace_nowrap()
                                    .child("Copied"),
                            )
                            .into_any_element();
                        bar_items.push(btn);
                    } else {
                        bar_items.push(wrap_tip(&self.id, "copy", tip_text, btn));
                    }
                }
                MessageActionKey::Regenerate => {
                    let btn_id = ElementId::Name(format!("{}-regen", self.id).into());
                    let state_r = state.clone();
                    let on_regen = self.on_regenerate.clone();
                    let rot_rad = if self.regenerating {
                        ((anim_ms % 900.) / 900.) * TAU
                    } else if let Some(until) = spin_until {
                        let rem = until
                            .saturating_duration_since(Instant::now())
                            .as_secs_f32();
                        let t = (1.0 - rem / 0.64).clamp(0., 1.);
                        Easing::cubic_bezier(0.32, 0.72, 0.24, 1.)
                            .expect("valid ease")
                            .sample(t)
                            * TAU
                    } else {
                        0.
                    };
                    let color = if self.regenerating {
                        look.ink
                    } else {
                        look.muted
                    };
                    let btn = action_btn(
                        btn_id,
                        color,
                        None,
                        &look,
                        glyph_redo(color, rot_rad),
                        move |window, cx| {
                            state_r.update(cx, |s, cx| s.trigger_spin(cx));
                            if let Some(cb) = &on_regen {
                                cb(window, cx);
                            }
                        },
                    );
                    let tip = if self.regenerating {
                        "Writing…"
                    } else {
                        "Regenerate"
                    };
                    let mut group = div()
                        .flex()
                        .items_center()
                        .flex_none()
                        .child(wrap_tip(&self.id, "regen", tip, btn));

                    if count >= 2 {
                        let prev_disabled = index == 0;
                        let next_disabled = index + 1 >= count;
                        let controlled = self.version.is_some();

                        let state_prev = state.clone();
                        let on_ver_prev = self.on_version_change.clone();
                        let prev_btn = step_btn(
                            ElementId::Name(format!("{}-prev", self.id).into()),
                            true,
                            prev_disabled,
                            &look,
                            move |window, cx| {
                                let target = index.saturating_sub(1);
                                if target == index {
                                    return;
                                }
                                if !controlled {
                                    state_prev.update(cx, |s, cx| {
                                        s.inner_version = target;
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &on_ver_prev {
                                    cb(target, window, cx);
                                }
                            },
                        );

                        let state_next = state.clone();
                        let on_ver_next = self.on_version_change.clone();
                        let next_btn = step_btn(
                            ElementId::Name(format!("{}-next", self.id).into()),
                            false,
                            next_disabled,
                            &look,
                            move |window, cx| {
                                let target = (index + 1).min(count - 1);
                                if target == index {
                                    return;
                                }
                                if !controlled {
                                    state_next.update(cx, |s, cx| {
                                        s.inner_version = target;
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &on_ver_next {
                                    cb(target, window, cx);
                                }
                            },
                        );

                        let mut tnum_font = font(theme.font_family.clone());
                        tnum_font.features = tabular_figures();
                        let counter = div()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .px(px(1.))
                            .font(tnum_font)
                            .text_size(px(12.))
                            .line_height(px(20.))
                            .text_color(look.muted)
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(format_grouped((index + 1) as u64)),
                            )
                            .child("/")
                            .child(format_grouped(count as u64));

                        group = group.child(
                            div()
                                .flex()
                                .items_center()
                                .pr(px(2.))
                                .child(prev_btn)
                                .child(counter)
                                .child(next_btn),
                        );
                    }

                    bar_items.push(group.into_any_element());
                }
                MessageActionKey::Feedback => {
                    let up_pressed = vote == Some(FeedbackKind::Up);
                    let down_pressed = vote == Some(FeedbackKind::Down);

                    let state_up = state.clone();
                    let on_fb_up = self.on_feedback.clone();
                    let up_color = if up_pressed { look.ink } else { look.muted };
                    let up_btn = action_btn(
                        ElementId::Name(format!("{}-up", self.id).into()),
                        up_color,
                        None,
                        &look,
                        glyph_thumb(up_color, up_pressed, false),
                        move |window, cx| {
                            let next = state_up.update(cx, |s, cx| {
                                if s.vote == Some(FeedbackKind::Up) {
                                    s.vote = None;
                                    cx.notify();
                                    None
                                } else {
                                    s.vote = Some(FeedbackKind::Up);
                                    s.panel = false;
                                    cx.notify();
                                    Some(FeedbackKind::Up)
                                }
                            });
                            if let Some(cb) = &on_fb_up {
                                cb(next, None, window, cx);
                            }
                        },
                    );
                    bar_items.push(wrap_tip(
                        &self.id,
                        "up",
                        if up_pressed {
                            "Thanks!"
                        } else {
                            "Good response"
                        },
                        up_btn,
                    ));

                    let state_down = state.clone();
                    let on_fb_down = self.on_feedback.clone();
                    let down_color = if down_pressed { look.ink } else { look.muted };
                    let down_btn = action_btn(
                        ElementId::Name(format!("{}-down", self.id).into()),
                        down_color,
                        None,
                        &look,
                        glyph_thumb(down_color, down_pressed, true),
                        move |window, cx| {
                            let next = state_down.update(cx, |s, cx| {
                                if s.vote == Some(FeedbackKind::Down) {
                                    s.vote = None;
                                    s.panel = false;
                                    cx.notify();
                                    None
                                } else {
                                    s.vote = Some(FeedbackKind::Down);
                                    s.panel = true;
                                    s.sent = false;
                                    s.reason = None;
                                    s.other_text = SharedString::default();
                                    s.set_other_input(SharedString::default(), window, cx);
                                    cx.notify();
                                    Some(FeedbackKind::Down)
                                }
                            });
                            if let Some(cb) = &on_fb_down {
                                cb(next, None, window, cx);
                            }
                        },
                    );
                    bar_items.push(wrap_tip(&self.id, "down", "Bad response", down_btn));
                }
                MessageActionKey::Speak => {
                    let state_sp = state.clone();
                    let on_speak = self.on_speak.clone();
                    let controlled_speak = self.speaking.is_some();
                    let sp_color = if playing { look.accent } else { look.muted };
                    let sp_bg = playing.then_some(look.accent_bg);
                    let icon = if playing {
                        equalizer_el(look.accent, anim_ms)
                    } else {
                        glyph_speaker(look.muted)
                    };
                    let sp_btn = action_btn(
                        ElementId::Name(format!("{}-speak", self.id).into()),
                        sp_color,
                        sp_bg,
                        &look,
                        icon,
                        move |window, cx| {
                            let next = !playing;
                            if !controlled_speak {
                                state_sp.update(cx, |s, cx| {
                                    if next {
                                        s.start_uncontrolled_speak(speak_duration_ms, cx);
                                    } else {
                                        s.stop_uncontrolled_speak(cx);
                                    }
                                });
                            }
                            if let Some(cb) = &on_speak {
                                cb(next, window, cx);
                            }
                        },
                    );
                    bar_items.push(wrap_tip(
                        &self.id,
                        "speak",
                        if playing { "Stop" } else { "Read aloud" },
                        sp_btn,
                    ));
                }
            }
        }

        let bar = div()
            .w_full()
            .min_h(BTN_SIZE)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(2.))
            .opacity(bar_opacity)
            .children(bar_items);

        let show_feedback_panel = self.actions.contains(&MessageActionKey::Feedback) && panel_open;
        let feedback_panel = show_feedback_panel.then(|| {
            let state_close = state.clone();
            let state_esc = state.clone();
            let close_btn = div()
                .id(ElementId::Name(format!("{}-close", self.id).into()))
                .role(Role::Button)
                .flex_none()
                .size(CLOSE_SIZE)
                .mr(px(-4.))
                .rounded(look.step_radius)
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .text_color(look.muted)
                .hover({
                    let hover = look.hover;
                    let ink = look.ink;
                    move |s| s.bg(hover).text_color(ink)
                })
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.prevent_default();
                })
                .on_click(move |_, _, cx| {
                    state_close.update(cx, |s, cx| {
                        s.panel = false;
                        cx.notify();
                    });
                })
                .child(glyph_close(look.muted));

            let mut chip_els: Vec<AnyElement> = self
                .reasons
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let is_selected = selected_reason.as_ref() == Some(r);
                    let chip_id = ElementId::Name(format!("{}-reason-{i}", self.id).into());
                    let state_chip = state.clone();
                    let reason_val = r.clone();
                    let (bg, fg) = if is_selected {
                        (look.accent_bg, look.accent)
                    } else {
                        (look.well, look.text)
                    };
                    let mut chip = div()
                        .id(chip_id)
                        .role(Role::Button)
                        .h(CHIP_HEIGHT)
                        .px(px(9.))
                        .rounded(look.btn_radius)
                        .bg(bg)
                        .text_size(px(12.))
                        .line_height(px(20.))
                        .text_color(fg)
                        .flex()
                        .items_center()
                        .max_w_full()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(r.clone());

                    if sent {
                        if !is_selected {
                            chip = chip.opacity(0.45);
                        }
                    } else {
                        let line = look.line;
                        let ink = look.ink;
                        chip = chip
                            .cursor(CursorStyle::PointingHand)
                            .when(!is_selected, |d| {
                                d.hover(move |s| s.bg(line).text_color(ink))
                            })
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                window.prevent_default();
                            })
                            .on_click(move |_, _, cx| {
                                state_chip.update(cx, |s, cx| {
                                    if s.reason.as_ref() == Some(&reason_val) {
                                        s.reason = None;
                                    } else {
                                        s.reason = Some(reason_val.clone());
                                    }
                                    cx.notify();
                                });
                            });
                    }
                    chip.into_any_element()
                })
                .collect();

            // Send button
            let send_disabled = selected_reason.is_none();
            let state_send = state.clone();
            let on_fb_send = self.on_feedback.clone();
            let mut send_btn = div()
                .id(ElementId::Name(format!("{}-send", self.id).into()))
                .role(Role::Button)
                .min_w(px(58.))
                .h(CHIP_HEIGHT)
                .ml_auto()
                .px(px(11.))
                .rounded(look.btn_radius)
                .flex()
                .items_center()
                .justify_center()
                .gap(px(4.))
                .text_size(px(12.))
                .line_height(px(20.))
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap();

            if sent {
                send_btn = send_btn
                    .bg(look.ok_bg)
                    .text_color(look.ok)
                    .child(glyph_check(px(13.), look.ok, 2.2))
                    .child("Thanks!");
            } else {
                send_btn = send_btn
                    .bg(look.primary)
                    .text_color(look.on_primary)
                    .child("Send");
                if send_disabled {
                    send_btn = send_btn.opacity(0.32);
                } else {
                    send_btn = send_btn
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, window, _| {
                            window.prevent_default();
                        })
                        .on_click(move |_, window, cx| {
                            let payload =
                                state_send.update(cx, |s, cx| s.submit_feedback_internal(cx));
                            if let (Some(reason), Some(cb)) = (payload, &on_fb_send) {
                                cb(Some(FeedbackKind::Down), Some(&reason), window, cx);
                            }
                        });
                }
            }
            chip_els.push(send_btn.into_any_element());

            let show_other_input = !sent
                && selected_reason
                    .as_ref()
                    .is_some_and(|r| r.as_ref() == "Other")
                && self.reasons.iter().any(|r| r.as_ref() == "Other");

            let other_field = show_other_input.then(|| {
                let focus_ring_color = mix(Hsla::transparent_black(), look.ink, 0.14);
                let editor_style = InputEditorStyle {
                    foreground: look.ink,
                    muted_foreground: look.placeholder,
                    caret: look.ink,
                    selection: look.focus.opacity(0.22),
                    ..Default::default()
                };
                other_input.update(cx, |inp, _| {
                    inp.set_editor_style(editor_style);
                    inp.set_editor_paddings(Edges {
                        top: px(5.),
                        right: px(10.),
                        bottom: px(5.),
                        left: px(10.),
                    });
                });

                div()
                    .w_full()
                    .h(INPUT_HEIGHT)
                    .mt(px(8.))
                    .rounded(look.input_radius)
                    .bg(look.well)
                    .font_family(theme.font_family.clone())
                    .text_size(px(12.5))
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .when(other_focused, |d| {
                        d.border_1().border_color(focus_ring_color)
                    })
                    .child(Input::new(&other_input))
            });

            div()
                .w_full()
                .max_w(PANEL_MAX_WIDTH)
                .mt(px(6.))
                .pt(px(12.))
                .px(px(14.))
                .pb(px(14.))
                .rounded(look.panel_radius)
                .bg(look.card)
                .shadow(look.panel_shadow.clone())
                .flex()
                .flex_col()
                .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                    if ev.keystroke.key == "escape" {
                        cx.stop_propagation();
                        state_esc.update(cx, |s, cx| {
                            s.panel = false;
                            cx.notify();
                        });
                    }
                })
                .child(
                    div()
                        .w_full()
                        .min_h(CLOSE_SIZE)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .line_height(px(20.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child("What went wrong?"),
                        )
                        .child(close_btn),
                )
                .child(
                    div()
                        .w_full()
                        .mt(px(6.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .children(chip_els),
                )
                .when_some(other_field, |d, f| d.child(f))
        });

        let state_hover = state.clone();
        let mut root = div()
            .id(self.id.clone())
            .min_w_0()
            .flex()
            .flex_col()
            .font_family(theme.font_family.clone())
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.text)
            .on_hover(move |hovered, _, cx| {
                state_hover.update(cx, |s, cx| {
                    if s.bar_hovered != *hovered {
                        s.bar_hovered = *hovered;
                        cx.notify();
                    }
                });
            });

        if let Some(w) = self.width {
            root = root.w(w);
        } else {
            root = root.w_full();
        }

        let _ = self.label;
        root.child(bar).when_some(feedback_panel, |d, p| d.child(p))
    }
}

fn wrap_tip(root_id: &ElementId, suffix: &str, text: &str, child: AnyElement) -> AnyElement {
    let tip_id = ElementId::Name(format!("{root_id}-tip-{suffix}").into());
    Tooltip::new(tip_id)
        .content(text.to_owned())
        .delay(Duration::from_millis(380))
        .child(child)
        .into_any_element()
}

fn action_btn(
    id: ElementId,
    fg: Hsla,
    bg: Option<Hsla>,
    look: &Look,
    icon: AnyElement,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover_bg = look.hover;
    let ink = look.ink;
    let mut btn = div()
        .id(id)
        .role(Role::Button)
        .flex_none()
        .size(BTN_SIZE)
        .rounded(look.btn_radius)
        .flex()
        .items_center()
        .justify_center()
        .cursor(CursorStyle::PointingHand)
        .text_color(fg)
        .when_some(bg, |d, c| d.bg(c))
        .when(bg.is_none(), |d| {
            d.hover(move |s| s.bg(hover_bg).text_color(ink))
        })
        .on_mouse_down(MouseButton::Left, |_, window, _| {
            window.prevent_default();
        })
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(icon);
    if bg.is_some() {
        btn = btn.hover(move |s| s.bg(hover_bg));
    }
    btn.into_any_element()
}

fn step_btn(
    id: ElementId,
    is_prev: bool,
    disabled: bool,
    look: &Look,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let mut btn = div()
        .id(id)
        .role(Role::Button)
        .flex_none()
        .w(STEP_WIDTH)
        .h(BTN_SIZE)
        .rounded(look.step_radius)
        .flex()
        .items_center()
        .justify_center()
        .text_color(look.muted)
        .child(glyph_step_chevron(is_prev, look.muted));

    if disabled {
        btn = btn.opacity(0.4);
    } else {
        let hover_bg = look.hover;
        let ink = look.ink;
        btn = btn
            .cursor(CursorStyle::PointingHand)
            .hover(move |s| s.bg(hover_bg).text_color(ink))
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .on_click(move |_, window, cx| on_click(window, cx));
    }
    btn.into_any_element()
}

fn glyph_copy(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let r = point(px(1.5 * s), px(1.5 * s));
            let sw = px(1.7 * s);

            // Front rounded rect: (9, 8) .. (20, 20), r=1.5
            let mut pb1 = PathBuilder::stroke(sw);
            pb1.move_to(p(9., 9.5));
            pb1.arc_to(r, px(0.), false, true, p(10.5, 8.));
            pb1.line_to(p(18.5, 8.));
            pb1.arc_to(r, px(0.), false, true, p(20., 9.5));
            pb1.line_to(p(20., 18.5));
            pb1.arc_to(r, px(0.), false, true, p(18.5, 20.));
            pb1.line_to(p(10.5, 20.));
            pb1.arc_to(r, px(0.), false, true, p(9., 18.5));
            pb1.close();
            if let Ok(path) = pb1.build() {
                window.paint_path(path, color);
            }

            // Back open frame: M15 8 V5.5 A1.5 1.5 0 0 0 13.5 4 h-8 A1.5 1.5 0 0 0 4 5.5 v9 A1.5 1.5 0 0 0 5.5 16 H9
            let mut pb2 = PathBuilder::stroke(sw);
            pb2.move_to(p(15., 8.));
            pb2.line_to(p(15., 5.5));
            pb2.arc_to(r, px(0.), false, false, p(13.5, 4.));
            pb2.line_to(p(5.5, 4.));
            pb2.arc_to(r, px(0.), false, false, p(4., 5.5));
            pb2.line_to(p(4., 14.5));
            pb2.arc_to(r, px(0.), false, false, p(5.5, 16.));
            pb2.line_to(p(9., 16.));
            if let Ok(path) = pb2.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(ICON_SIZE)
    .into_any_element()
}

fn glyph_check(size: Pixels, color: Hsla, stroke_w: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(stroke_w * s));
            pb.move_to(p(5.5, 12.5));
            pb.line_to(p(9.7, 16.7));
            pb.line_to(p(18.5, 7.8));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(size)
    .into_any_element()
}

fn glyph_redo(color: Hsla, rot_rad: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let (sr, cr) = rot_rad.sin_cos();
            let p = |x: f32, y: f32| -> Point<Pixels> {
                let dx = x - 12.;
                let dy = y - 12.;
                let rx = 12. + dx * cr - dy * sr;
                let ry = 12. + dx * sr + dy * cr;
                bounds.origin + point(px(rx * s), px(ry * s))
            };
            let sw = px(1.7 * s);

            // M19.5 12 a7.5 7.5 0 1 1 -2.2 -5.3 L19.5 9
            let mut pb1 = PathBuilder::stroke(sw);
            let r = point(px(7.5 * s), px(7.5 * s));
            pb1.move_to(p(19.5, 12.));
            pb1.arc_to(r, px(0.), true, true, p(17.3, 6.7));
            pb1.line_to(p(19.5, 9.));
            if let Ok(path) = pb1.build() {
                window.paint_path(path, color);
            }

            // M19.5 4.5 V9 H15
            let mut pb2 = PathBuilder::stroke(sw);
            pb2.move_to(p(19.5, 4.5));
            pb2.line_to(p(19.5, 9.));
            pb2.line_to(p(15., 9.));
            if let Ok(path) = pb2.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(ICON_SIZE)
    .into_any_element()
}

fn glyph_thumb(color: Hsla, filled: bool, down: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p = |x: f32, y: f32| -> Point<Pixels> {
                let (rx, ry) = if down { (24. - x, 24. - y) } else { (x, y) };
                bounds.origin + point(px(rx * s), px(ry * s))
            };

            let build_outline = |pb: &mut PathBuilder| {
                // M7.5 10.5 l3.3 -6 a1.8 1.8 0 0 1 3.3 1.2 l-.6 3.8 H18 a2 2 0 0 1 2 2.3 l-1.2 6.4 a2 2 0 0 1 -2 1.8 H5 a1 1 0 0 1 -1 -1 v-7.5 a1 1 0 0 1 1 -1 z
                pb.move_to(p(7.5, 10.5));
                pb.line_to(p(10.8, 4.5));
                pb.arc_to(
                    point(px(1.8 * s), px(1.8 * s)),
                    px(0.),
                    false,
                    true,
                    p(14.1, 5.7),
                );
                pb.line_to(p(13.5, 9.5));
                pb.line_to(p(18., 9.5));
                pb.arc_to(
                    point(px(2. * s), px(2. * s)),
                    px(0.),
                    false,
                    true,
                    p(20., 11.8),
                );
                pb.line_to(p(18.8, 18.2));
                pb.arc_to(
                    point(px(2. * s), px(2. * s)),
                    px(0.),
                    false,
                    true,
                    p(16.8, 20.),
                );
                pb.line_to(p(5., 20.));
                pb.arc_to(
                    point(px(1. * s), px(1. * s)),
                    px(0.),
                    false,
                    true,
                    p(4., 19.),
                );
                pb.line_to(p(4., 11.5));
                pb.arc_to(
                    point(px(1. * s), px(1. * s)),
                    px(0.),
                    false,
                    true,
                    p(5., 10.5),
                );
                pb.close();
            };

            if filled {
                let mut pb_fill = PathBuilder::fill();
                build_outline(&mut pb_fill);
                if let Ok(path) = pb_fill.build() {
                    window.paint_path(path, color);
                }
            }

            let sw = px(1.7 * s);
            let mut pb_stroke = PathBuilder::stroke(sw);
            build_outline(&mut pb_stroke);
            if let Ok(path) = pb_stroke.build() {
                window.paint_path(path, color);
            }

            // Cuff divider: M7.5 10.5 v9
            let mut pb_div = PathBuilder::stroke(sw);
            pb_div.move_to(p(7.5, 10.5));
            pb_div.line_to(p(7.5, 19.5));
            if let Ok(path) = pb_div.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(ICON_SIZE)
    .into_any_element()
}

fn glyph_speaker(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let sw = px(1.7 * s);

            // Cone: M11 5.5 L6.8 9 H4 v6 h2.8 l4.2 3.5 z
            let mut pb1 = PathBuilder::stroke(sw);
            pb1.move_to(p(11., 5.5));
            pb1.line_to(p(6.8, 9.));
            pb1.line_to(p(4., 9.));
            pb1.line_to(p(4., 15.));
            pb1.line_to(p(6.8, 15.));
            pb1.line_to(p(11., 18.5));
            pb1.close();
            if let Ok(path) = pb1.build() {
                window.paint_path(path, color);
            }

            // Inner wave: M15.2 9.2 a4 4 0 0 1 0 5.6
            let mut pb2 = PathBuilder::stroke(sw);
            pb2.move_to(p(15.2, 9.2));
            pb2.arc_to(
                point(px(4. * s), px(4. * s)),
                px(0.),
                false,
                true,
                p(15.2, 14.8),
            );
            if let Ok(path) = pb2.build() {
                window.paint_path(path, color);
            }

            // Outer wave: M17.9 6.6 a7.8 7.8 0 0 1 0 10.8
            let mut pb3 = PathBuilder::stroke(sw);
            pb3.move_to(p(17.9, 6.6));
            pb3.arc_to(
                point(px(7.8 * s), px(7.8 * s)),
                px(0.),
                false,
                true,
                p(17.9, 17.4),
            );
            if let Ok(path) = pb3.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(ICON_SIZE)
    .into_any_element()
}

fn glyph_step_chevron(is_prev: bool, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.7 * s));
            if is_prev {
                pb.move_to(p(14.5, 7.));
                pb.line_to(p(9.5, 12.));
                pb.line_to(p(14.5, 17.));
            } else {
                pb.move_to(p(9.5, 7.));
                pb.line_to(p(14.5, 12.));
                pb.line_to(p(9.5, 17.));
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(STEP_ICON_SIZE)
    .into_any_element()
}

fn glyph_close(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.7 * s));
            pb.move_to(p(7.5, 7.5));
            pb.line_to(p(16.5, 16.5));
            pb.move_to(p(16.5, 7.5));
            pb.line_to(p(7.5, 16.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(STEP_ICON_SIZE)
    .into_any_element()
}

fn equalizer_el(color: Hsla, anim_ms: f32) -> AnyElement {
    let specs: [(f32, f32); 4] = [(900., 0.), (760., -300.), (1000., -520.), (820., -140.)];
    let bars: Vec<AnyElement> = specs
        .into_iter()
        .map(|(dur, delay)| {
            let phase = ((anim_ms - delay) / dur).rem_euclid(1.0);
            let half = if phase < 0.5 {
                phase * 2.0
            } else {
                (1.0 - phase) * 2.0
            };
            let eased = Easing::EaseInOut.sample(half);
            let scale_y = 0.3 + 0.7 * eased;
            div()
                .w(px(2.))
                .h(px(12. * scale_y))
                .rounded(px(1.))
                .bg(color)
                .into_any_element()
        })
        .collect();

    div()
        .size(ICON_SIZE)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(2.))
        .children(bars)
        .into_any_element()
}
