//! riff-uiux `WritingAssistant`: AI chat card with a soft ambient three-blob
//! gradient glow, suggestion chips, word-by-word streaming replies, and
//! simulated voice dictation.

mod glow;
mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::base::Easing;
use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, Textarea, TextareaState,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Corners, CursorStyle, Edges, ElementId,
    Entity, Focusable as _, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::paint::{paint_circle, tracked_text_el};
use crate::theme::RiffTheme;
use glow::build_glow_image;
use style::{
    BODY_HEIGHT, CHIP_HEIGHT, FIELD_MIN_HEIGHT, FIELD_RADIUS, Look, MAX_WIDTH, MIC_SIZE,
    NEW_BTN_SIZE, SEND_SIZE, TEXT_AREA_FONT_SIZE, TEXT_AREA_LINE_HEIGHT,
};

const DEFAULT_SUGGESTIONS: &[&str] = &[
    "Polish my email",
    "Make it shorter",
    "Fix the tone",
    "Draft a reply",
];
const DEFAULT_DICTATION: &str = "Write a friendly reminder that the report is due on Friday";

pub type ResponderFn = Rc<dyn Fn(&str) -> String + 'static>;

/// Speech mode matching `speech?: "auto" | "simulate"` in `writing-assistant.tsx`.
/// In desktop GPUI both modes use the built-in simulated dictation timeline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WritingSpeechMode {
    #[default]
    Auto,
    Simulate,
}

/// Speaker role of one chat bubble inside [`WritingAssistant`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WritingRole {
    User,
    Assistant,
}

/// A message rendered in [`WritingAssistant`]'s conversation thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WritingMessage {
    pub role: WritingRole,
    pub text: SharedString,
}

impl WritingMessage {
    pub fn user(text: impl Into<SharedString>) -> Self {
        Self {
            role: WritingRole::User,
            text: text.into(),
        }
    }

    pub fn assistant(text: impl Into<SharedString>) -> Self {
        Self {
            role: WritingRole::Assistant,
            text: text.into(),
        }
    }
}

/// Default built-in sample writer matching `writing-assistant.tsx`.
pub fn default_respond(message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("remind") {
        "Hi team, just a friendly nudge: the report is due this Friday. If anything is holding you up, let me know today and we'll sort it out together. Thanks!".to_owned()
    } else if lower.contains("shorter") || lower.contains("short") {
        "Here's a tighter version: “Thanks for the quick turnaround – the new draft reads much better. Let's ship it Friday.”".to_owned()
    } else if lower.contains("tone") {
        "I softened the opening and swapped the direct ask for a question, so it sounds friendly but still clear about the deadline.".to_owned()
    } else if lower.contains("reply") {
        "Hi Sam, thanks for the update! Thursday works for me – I'll bring the revised numbers so we can decide on the spot.".to_owned()
    } else if lower.contains("email") || lower.contains("polish") {
        "I fixed two typos, split the long second paragraph and moved your main ask to the first line, so it's the first thing they read.".to_owned()
    } else {
        "Got it. Here's a first draft – tell me if it should sound more formal, shorter or more playful, and I'll adjust it.".to_owned()
    }
}

fn split_words_preserve(text: &str) -> Vec<&str> {
    let mut chunks = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i > start {
            chunks.push(&text[start..i]);
        }
    }
    chunks
}

/// Visual/state pin overrides for stories and deterministic tests.
#[derive(Clone, Debug, Default)]
pub struct WritingAssistantPin {
    pub messages: Option<Vec<WritingMessage>>,
    pub draft: Option<SharedString>,
    pub listening: Option<bool>,
    pub dictation_text: Option<SharedString>,
    pub typing: Option<bool>,
    pub freeze: Option<Duration>,
}

struct StoredMessage {
    id: u64,
    role: WritingRole,
    text: SharedString,
}

struct StreamProgress {
    id: u64,
    words: usize,
}

struct GlowCache {
    dark: bool,
    has_chat: bool,
    bucket_ms: u64,
    image: Arc<RenderImage>,
}

struct State {
    input: Entity<TextareaState>,
    messages: Vec<StoredMessage>,
    next_id: u64,
    draft: SharedString,
    transcript: SharedString,
    listening: bool,
    busy: bool,
    streaming: Option<StreamProgress>,
    started: Instant,
    suppress_change: Rc<Cell<bool>>,
    responder: ResponderFn,
    dictation: SharedString,
    pinned_draft_applied: Option<SharedString>,
    glow_cache: Option<GlowCache>,
    _reply_task: Option<Task<()>>,
    _dictation_task: Option<Task<()>>,
    _sub: Subscription,
}

impl State {
    fn new(placeholder: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx)
                .auto_grow(1, 4)
                .placeholder(placeholder);
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("Message".into()))
                    .with_value_exposed(true),
            );
            s
        });
        let suppress_change = Rc::new(Cell::new(false));
        let suppress = suppress_change.clone();
        let sub = cx.subscribe_in(
            &input,
            window,
            move |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    if suppress.get() {
                        return;
                    }
                    if !this.listening {
                        this.draft = this.input.read(cx).value();
                        cx.notify();
                    }
                }
                InputEvent::PressEnter {
                    secondary: false, ..
                } => {
                    if !this.listening {
                        let text = this.draft.clone();
                        this.send_text(text.as_ref(), Some(window), cx);
                    }
                }
                InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {
                    cx.notify();
                }
            },
        );

        Self {
            input,
            messages: Vec::new(),
            next_id: 1,
            draft: SharedString::default(),
            transcript: SharedString::default(),
            listening: false,
            busy: false,
            streaming: None,
            started: Instant::now(),
            suppress_change,
            responder: Rc::new(default_respond),
            dictation: DEFAULT_DICTATION.into(),
            pinned_draft_applied: None,
            glow_cache: None,
            _reply_task: None,
            _dictation_task: None,
            _sub: sub,
        }
    }

    fn set_input_value(
        &mut self,
        value: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.input.read(cx).value() == value {
            return;
        }
        self.suppress_change.set(true);
        self.input.update(cx, |s, cx| {
            s.set_value(value, window, cx);
        });
        self.suppress_change.set(false);
    }

    fn send_text(&mut self, raw: &str, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let trimmed = raw.trim().to_owned();
        if trimmed.is_empty() || self.busy {
            return;
        }
        self.draft = SharedString::default();
        self.transcript = SharedString::default();
        if let Some(win) = window {
            self.set_input_value(SharedString::default(), win, cx);
        }

        let user_id = self.next_id;
        self.next_id += 1;
        self.messages.push(StoredMessage {
            id: user_id,
            role: WritingRole::User,
            text: trimmed.clone().into(),
        });
        self.busy = true;
        self.streaming = None;
        cx.notify();

        let reply = (self.responder)(&trimmed);
        let reply_id = self.next_id;
        self.next_id += 1;

        self._reply_task = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(700))
                .await;
            let trimmed_reply = reply.trim().to_owned();
            if trimmed_reply.is_empty() {
                let _ = weak.update(cx, |this, cx| {
                    this.busy = false;
                    cx.notify();
                });
                return;
            }
            let word_count = split_words_preserve(&reply).len();
            let inserted = weak
                .update(cx, |this, cx| {
                    this.messages.push(StoredMessage {
                        id: reply_id,
                        role: WritingRole::Assistant,
                        text: reply.into(),
                    });
                    if word_count < 2 {
                        this.streaming = None;
                        this.busy = false;
                        cx.notify();
                        return false;
                    }
                    this.streaming = Some(StreamProgress {
                        id: reply_id,
                        words: 1,
                    });
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !inserted {
                return;
            }
            for step in 2..=word_count {
                cx.background_executor()
                    .timer(Duration::from_millis(38))
                    .await;
                let alive = weak
                    .update(cx, |this, cx| {
                        this.streaming = Some(StreamProgress {
                            id: reply_id,
                            words: step,
                        });
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    return;
                }
            }
            let _ = weak.update(cx, |this, cx| {
                this.streaming = None;
                this.busy = false;
                cx.notify();
            });
        }));
    }

    fn start_dictation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.listening {
            return;
        }
        self.listening = true;
        self.draft = SharedString::default();
        self.transcript = SharedString::default();
        self.set_input_value(SharedString::default(), window, cx);
        cx.notify();

        let words: Vec<String> = self
            .dictation
            .split_whitespace()
            .map(ToOwned::to_owned)
            .collect();
        let full = self.dictation.clone();
        self._dictation_task = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(260))
                .await;
            for idx in 0..words.len() {
                if idx > 0 {
                    cx.background_executor()
                        .timer(Duration::from_millis(170))
                        .await;
                }
                let partial: SharedString = words[..=idx].join(" ").into();
                let keep_going = weak
                    .update(cx, |this, cx| {
                        if !this.listening {
                            return false;
                        }
                        this.transcript = partial;
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    return;
                }
            }
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            let _ = weak.update(cx, |this, cx| {
                if !this.listening {
                    return;
                }
                this.listening = false;
                this.transcript = SharedString::default();
                this.draft = full.clone();
                cx.notify();
            });
            cx.background_executor()
                .timer(Duration::from_millis(450))
                .await;
            let _ = weak.update(cx, |this, cx| {
                let text = this.draft.clone();
                this.send_text(text.as_ref(), None, cx);
            });
        }));
    }

    fn stop_dictation(&mut self, cx: &mut Context<Self>) {
        if !self.listening {
            return;
        }
        self._dictation_task = None;
        self.listening = false;
        let spoken = self.transcript.clone();
        self.transcript = SharedString::default();
        if !spoken.trim().is_empty() {
            self.draft = spoken;
        }
        cx.notify();
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._reply_task = None;
        self._dictation_task = None;
        self.messages.clear();
        self.draft = SharedString::default();
        self.transcript = SharedString::default();
        self.listening = false;
        self.busy = false;
        self.streaming = None;
        self.set_input_value(SharedString::default(), window, cx);
        cx.notify();
    }
}

/// AI writing chat card with soft animated glow, welcome suggestions,
/// streaming responses, and simulated voice dictation.
#[derive(IntoElement)]
pub struct WritingAssistant {
    id: ElementId,
    name: SharedString,
    tagline: SharedString,
    greeting: SharedString,
    suggestions: Vec<SharedString>,
    placeholder: SharedString,
    responder: Option<ResponderFn>,
    speech: WritingSpeechMode,
    dictation: SharedString,
    width: Option<Pixels>,
    pin: Option<WritingAssistantPin>,
}

impl WritingAssistant {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            name: "Quill".into(),
            tagline: "Your writing companion.".into(),
            greeting: "What should we write?".into(),
            suggestions: DEFAULT_SUGGESTIONS.iter().map(|&s| s.into()).collect(),
            placeholder: "Ask anything…".into(),
            responder: None,
            speech: WritingSpeechMode::Auto,
            dictation: DEFAULT_DICTATION.into(),
            width: None,
            pin: None,
        }
    }

    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }

    pub fn tagline(mut self, tagline: impl Into<SharedString>) -> Self {
        self.tagline = tagline.into();
        self
    }

    pub fn greeting(mut self, greeting: impl Into<SharedString>) -> Self {
        self.greeting = greeting.into();
        self
    }

    pub fn suggestions(
        mut self,
        suggestions: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.suggestions = suggestions.into_iter().map(Into::into).collect();
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn respond(mut self, f: impl Fn(&str) -> String + 'static) -> Self {
        self.responder = Some(Rc::new(f));
        self
    }

    pub fn speech(mut self, speech: WritingSpeechMode) -> Self {
        self.speech = speech;
        self
    }

    pub fn dictation(mut self, dictation: impl Into<SharedString>) -> Self {
        self.dictation = dictation.into();
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: WritingAssistantPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for WritingAssistant {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let dark = theme.mode.is_dark();
        let pin = self.pin.clone();
        let placeholder = self.placeholder.clone();
        let responder = self
            .responder
            .clone()
            .unwrap_or_else(|| Rc::new(default_respond));
        let dictation = self.dictation.clone();
        let _speech = self.speech;

        let state: Entity<State> = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            State::new(placeholder.clone(), window, cx)
        });

        let (
            input_entity,
            messages,
            draft,
            listening,
            busy,
            show_typing,
            started,
            display_input_text,
        ) = state.update(cx, |s, cx| {
            s.responder = responder;
            s.dictation = dictation;

            let is_listening = pin
                .as_ref()
                .and_then(|p| p.listening)
                .unwrap_or(s.listening);
            let effective_draft = pin
                .as_ref()
                .and_then(|p| p.draft.clone())
                .unwrap_or_else(|| s.draft.clone());
            let effective_dict = pin
                .as_ref()
                .and_then(|p| p.dictation_text.clone())
                .unwrap_or_else(|| s.transcript.clone());

            let display_text = if is_listening {
                effective_dict
            } else {
                effective_draft.clone()
            };

            // Keep InputState synced with dictated/pinned value & placeholder/read_only
            let target_placeholder: SharedString = if is_listening {
                "Listening…".into()
            } else {
                placeholder.clone()
            };
            let editor_style = InputEditorStyle {
                foreground: if is_listening { look.text } else { look.ink },
                muted_foreground: look.muted,
                caret: look.ink,
                selection: theme.focus.opacity(0.22),
                ..Default::default()
            };
            s.input.update(cx, |inp, cx| {
                inp.set_placeholder(target_placeholder, window, cx);
                inp.set_readonly(is_listening, cx);
                inp.set_editor_style(editor_style);
                inp.set_editor_paddings(Edges {
                    top: px(9.5),
                    right: px(0.),
                    bottom: px(9.5),
                    left: px(0.),
                });
            });

            if pin.as_ref().and_then(|p| p.draft.as_ref()).is_some()
                || pin
                    .as_ref()
                    .and_then(|p| p.dictation_text.as_ref())
                    .is_some()
                || is_listening
            {
                if s.pinned_draft_applied.as_ref() != Some(&display_text)
                    || s.input.read(cx).value() != display_text
                {
                    s.set_input_value(display_text.clone(), window, cx);
                    s.pinned_draft_applied = Some(display_text.clone());
                }
            } else if s.draft.is_empty() && !s.input.read(cx).value().is_empty() {
                s.set_input_value(SharedString::default(), window, cx);
            }

            let msgs: Vec<WritingMessage> =
                if let Some(pinned_msgs) = pin.as_ref().and_then(|p| p.messages.clone()) {
                    pinned_msgs
                } else {
                    s.messages
                        .iter()
                        .map(|m| {
                            let text = match &s.streaming {
                                Some(st) if st.id == m.id => {
                                    let parts = split_words_preserve(m.text.as_ref());
                                    SharedString::from(parts[..st.words.min(parts.len())].concat())
                                }
                                _ => m.text.clone(),
                            };
                            WritingMessage { role: m.role, text }
                        })
                        .collect()
                };

            let typing = pin.as_ref().and_then(|p| p.typing).unwrap_or_else(|| {
                s.busy
                    && s.streaming.is_none()
                    && s.messages
                        .last()
                        .is_some_and(|m| m.role == WritingRole::User)
            });

            (
                s.input.clone(),
                msgs,
                effective_draft,
                is_listening,
                s.busy,
                typing,
                s.started,
                display_text,
            )
        });

        let has_chat = !messages.is_empty();
        let is_focused = input_entity.read(cx).focus_handle(cx).is_focused(window);

        let anim_ms = pin
            .as_ref()
            .and_then(|p| p.freeze)
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        if pin.as_ref().and_then(|p| p.freeze).is_none() {
            window.request_animation_frame();
        }

        // Quantize glow frames to ~33ms (~30fps) so animated glow is silky and cheap.
        let bucket_ms = if pin.as_ref().and_then(|p| p.freeze).is_some() {
            anim_ms.round() as u64
        } else {
            ((anim_ms / 33.0).floor() as u64) * 33
        };
        let glow_opacity = if has_chat {
            look.glow_opacity * 0.6
        } else {
            look.glow_opacity
        };
        let (glow_img, stale_img) = state.update(cx, |s, _| {
            if let Some(cache) = &s.glow_cache
                && cache.dark == dark
                && cache.has_chat == has_chat
                && cache.bucket_ms == bucket_ms
            {
                return (cache.image.clone(), None);
            }
            let img = build_glow_image(
                look.pink,
                look.violet,
                look.blue,
                glow_opacity,
                bucket_ms as f32,
            );
            let old = s.glow_cache.replace(GlowCache {
                dark,
                has_chat,
                bucket_ms,
                image: img.clone(),
            });
            (img, old.map(|c| c.image))
        });
        if let Some(old) = stale_img {
            let _ = window.drop_image(old);
        }

        // Header
        let name_el = tracked_text_el(
            self.name.clone(),
            theme.font_family.clone(),
            px(20.),
            px(24.),
            FontWeight::MEDIUM,
            px(20. * -0.02),
            look.ink,
            window,
        );
        let tagline_el = div()
            .mt(px(3.))
            .text_size(px(13.))
            .line_height(px(16.))
            .text_color(look.muted)
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(self.tagline.clone());

        let new_btn_id = ElementId::Name(format!("{}-new", self.id).into());
        let state_new = state.clone();
        let mut new_btn = div()
            .id(new_btn_id)
            .role(Role::Button)
            .flex_none()
            .size(NEW_BTN_SIZE)
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(look.chip)
            .text_color(look.text)
            .child(plus_glyph(look.text));

        if has_chat {
            let chip_hover = look.chip_hover;
            new_btn = new_btn
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| s.bg(chip_hover))
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.prevent_default();
                })
                .on_click(move |_, window, cx| {
                    state_new.update(cx, |s, cx| s.reset(window, cx));
                });
        } else {
            new_btn = new_btn.opacity(0.);
        }

        let header = div()
            .w_full()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .pt(px(18.))
            .px(px(18.))
            .pb(px(16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(name_el)
                    .child(tagline_el),
            )
            .child(new_btn);

        // Panel upper content: chat messages or welcome block
        let main_area: AnyElement = if has_chat {
            let mut bubbles: Vec<AnyElement> = Vec::with_capacity(messages.len() + 1);
            for msg in &messages {
                let bubble = match msg.role {
                    WritingRole::User => div()
                        .self_end()
                        .max_w(relative(0.86))
                        .px(px(13.))
                        .py(px(9.))
                        .rounded_tl(px(18.))
                        .rounded_tr(px(18.))
                        .rounded_br(px(6.))
                        .rounded_bl(px(18.))
                        .bg(look.user_bg)
                        .text_size(px(13.5))
                        .line_height(px(19.575))
                        .text_color(look.ink)
                        .child(msg.text.clone())
                        .into_any_element(),
                    WritingRole::Assistant => div()
                        .self_start()
                        .max_w(relative(0.86))
                        .px(px(13.))
                        .py(px(9.))
                        .rounded_tl(px(18.))
                        .rounded_tr(px(18.))
                        .rounded_br(px(18.))
                        .rounded_bl(px(6.))
                        .bg(look.assistant_bg)
                        .border_1()
                        .border_color(look.line)
                        .text_size(px(13.5))
                        .line_height(px(19.575))
                        .text_color(look.ink)
                        .child(msg.text.clone())
                        .into_any_element(),
                };
                bubbles.push(bubble);
            }

            if show_typing {
                bubbles.push(typing_bubble_el(&look, anim_ms));
            }

            div()
                .id(ElementId::Name(format!("{}-messages", self.id).into()))
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(8.))
                .pb(px(14.))
                .children(bubbles)
                .into_any_element()
        } else {
            let greeting_el = tracked_text_el(
                self.greeting.clone(),
                theme.font_family.clone(),
                px(24.),
                px(27.6),
                FontWeight::MEDIUM,
                px(24. * -0.025),
                look.ink,
                window,
            );

            let chips: Vec<AnyElement> = self
                .suggestions
                .iter()
                .enumerate()
                .map(|(i, label)| {
                    let chip_id = ElementId::Name(format!("{}-chip-{i}", self.id).into());
                    let state_chip = state.clone();
                    let prompt = label.clone();
                    let chip_hover = look.chip_hover;
                    div()
                        .id(chip_id)
                        .role(Role::Button)
                        .h(CHIP_HEIGHT)
                        .px(px(13.))
                        .rounded_full()
                        .bg(look.chip)
                        .flex()
                        .items_center()
                        .max_w_full()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .text_color(look.text)
                        .hover(move |s| s.bg(chip_hover))
                        .on_mouse_down(MouseButton::Left, |_, window, _| {
                            window.prevent_default();
                        })
                        .on_click(move |_, window, cx| {
                            state_chip.update(cx, |s, cx| {
                                s.send_text(prompt.as_ref(), Some(window), cx);
                            });
                        })
                        .child(label.clone())
                        .into_any_element()
                })
                .collect();

            div()
                .w_full()
                .px(px(4.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(greeting_el)
                .when(!chips.is_empty(), |d| {
                    d.child(div().flex().flex_wrap().gap(px(6.)).children(chips))
                })
                .into_any_element()
        };

        // Composer input pill + Mic button
        let show_send = !draft.is_empty() && !listening;
        let _ = display_input_text;
        let input_el = div()
            .flex_1()
            .min_w_0()
            .font_family(theme.font_family.clone())
            .text_size(TEXT_AREA_FONT_SIZE)
            .line_height(TEXT_AREA_LINE_HEIGHT)
            .text_color(if listening { look.text } else { look.ink })
            .child(Textarea::new(&input_entity));

        let send_btn = show_send.then(|| {
            let send_id = ElementId::Name(format!("{}-send", self.id).into());
            let state_send = state.clone();
            let mut btn = div()
                .id(send_id)
                .role(Role::Button)
                .flex_none()
                .size(SEND_SIZE)
                .rounded_full()
                .bg(look.primary)
                .flex()
                .items_center()
                .justify_center()
                .child(send_arrow_glyph(look.on_primary));
            if busy {
                btn = btn.opacity(0.5);
            } else {
                btn = btn
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.prevent_default();
                    })
                    .on_click(move |_, window, cx| {
                        state_send.update(cx, |s, cx| {
                            let text = s.draft.clone();
                            s.send_text(text.as_ref(), Some(window), cx);
                        });
                    });
            }
            btn.into_any_element()
        });

        let field = div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h(FIELD_MIN_HEIGHT)
            .pl(px(20.))
            .pr(px(7.))
            .py(px(7.))
            .rounded(FIELD_RADIUS)
            .bg(look.field)
            .shadow(if is_focused {
                look.field_focus_shadow.clone()
            } else {
                look.field_shadow.clone()
            })
            .flex()
            .items_end()
            .gap(px(8.))
            .child(input_el)
            .when_some(send_btn, |d, b| d.child(b));

        let mic_id = ElementId::Name(format!("{}-mic", self.id).into());
        let state_mic = state.clone();
        let mic_disabled = busy && !listening;
        let mut mic = div()
            .id(mic_id)
            .role(Role::Button)
            .relative()
            .flex_none()
            .size(MIC_SIZE)
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(if listening { look.primary } else { look.field })
            .shadow(if listening {
                look.mic_listening_shadow.clone()
            } else {
                look.mic_shadow.clone()
            });

        if listening {
            mic = mic
                .child(pulse_ring_el(look.ink, anim_ms))
                .child(wave_bars_el(look.on_primary, anim_ms));
        } else {
            mic = mic.child(mic_glyph(look.ink));
        }

        if mic_disabled {
            mic = mic.opacity(0.6);
        } else {
            mic = mic
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.prevent_default();
                })
                .on_click(move |_, window, cx| {
                    state_mic.update(cx, |s, cx| {
                        if s.listening {
                            s.stop_dictation(cx);
                        } else {
                            s.start_dictation(window, cx);
                        }
                    });
                });
        }

        let bottom_row = div()
            .w_full()
            .flex()
            .items_end()
            .gap(px(8.))
            .child(field)
            .child(mic);

        let panel_radius = look.panel_radius;
        let glow_layer = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let _ = window.paint_image(
                    bounds,
                    bounds,
                    Corners::all(panel_radius),
                    glow_img.clone(),
                    0,
                    false,
                );
            },
        )
        .absolute()
        .inset_0();

        let panel = div()
            .relative()
            .w_full()
            .overflow_hidden()
            .rounded(look.panel_radius)
            .bg(look.panel)
            .child(glow_layer)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(BODY_HEIGHT)
                    .pt(px(18.))
                    .px(px(14.))
                    .pb(px(14.))
                    .flex()
                    .flex_col()
                    .justify_end()
                    .gap(px(18.))
                    .child(main_area)
                    .child(bottom_row),
            )
            // Inset 1px hairline border matching `box-shadow: inset 0 0 0 1px var(--ui-wa-line)`
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(look.panel_radius)
                    .border_1()
                    .border_color(look.line),
            );

        let mut root = div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .p(px(8.))
            .border_1()
            .border_color(look.line)
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow)
            .font_family(theme.font_family.clone())
            .text_color(look.ink);

        if let Some(w) = self.width {
            root = root.w(w).max_w(MAX_WIDTH);
        } else {
            root = root.w_full().max_w(MAX_WIDTH);
        }

        root.child(header).child(panel)
    }
}

fn plus_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.8 * s));
            pb.move_to(p(12., 5.5));
            pb.line_to(p(12., 18.5));
            pb.move_to(p(5.5, 12.));
            pb.line_to(p(18.5, 12.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(16.))
    .into_any_element()
}

fn send_arrow_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(2.2 * s));
            pb.move_to(p(12., 18.5));
            pb.line_to(p(12., 5.5));
            pb.move_to(p(6.5, 11.));
            pb.line_to(p(12., 5.5));
            pb.line_to(p(17.5, 11.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(17.))
    .into_any_element()
}

fn mic_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let sw = px(1.7 * s);

            // Capsule: M12 3.5 a3 3 0 0 1 3 3 v5 a3 3 0 0 1 -6 0 v-5 a3 3 0 0 1 3 -3 Z
            let mut pb1 = PathBuilder::stroke(sw);
            let r3 = point(px(3. * s), px(3. * s));
            pb1.move_to(p(12., 3.5));
            pb1.arc_to(r3, px(0.), false, true, p(15., 6.5));
            pb1.line_to(p(15., 11.5));
            pb1.arc_to(r3, px(0.), false, true, p(12., 14.5));
            pb1.arc_to(r3, px(0.), false, true, p(9., 11.5));
            pb1.line_to(p(9., 6.5));
            pb1.arc_to(r3, px(0.), false, true, p(12., 3.5));
            pb1.close();
            if let Ok(path) = pb1.build() {
                window.paint_path(path, color);
            }

            // Cradle arc: M6 11.5 a6 6 0 0 0 12 0
            let mut pb2 = PathBuilder::stroke(sw);
            let r6 = point(px(6. * s), px(6. * s));
            pb2.move_to(p(6., 11.5));
            pb2.arc_to(r6, px(0.), false, false, p(18., 11.5));
            if let Ok(path) = pb2.build() {
                window.paint_path(path, color);
            }

            // Stem: M12 17.5 v3
            let mut pb3 = PathBuilder::stroke(sw);
            pb3.move_to(p(12., 17.5));
            pb3.line_to(p(12., 20.5));
            if let Ok(path) = pb3.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(22.))
    .into_any_element()
}

fn pulse_ring_el(ink: Hsla, anim_ms: f32) -> AnyElement {
    let phase = (anim_ms / 1600.).rem_euclid(1.0);
    let eased = Easing::EaseOut.sample(phase);
    let spread = 12. * eased;
    let alpha = 0.16 * (1. - eased);

    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            if alpha <= 0.002 {
                return;
            }
            let r_outer = bounds.size.width * 0.5 + px(spread);
            let r_inner = bounds.size.width * 0.5;
            let mut pb = PathBuilder::fill();
            let outer =
                Bounds::centered_at(bounds.center(), gpui_kit::size(r_outer * 2., r_outer * 2.));
            let inner =
                Bounds::centered_at(bounds.center(), gpui_kit::size(r_inner * 2., r_inner * 2.));
            let add_circ = |b: &mut PathBuilder, rect: Bounds<Pixels>, r: Pixels| {
                let c = rect.center();
                let rad = point(r, r);
                b.move_to(point(c.x + r, c.y));
                b.arc_to(rad, px(0.), true, true, point(c.x - r, c.y));
                b.arc_to(rad, px(0.), true, true, point(c.x + r, c.y));
                b.close();
            };
            add_circ(&mut pb, outer, r_outer);
            add_circ(&mut pb, inner, r_inner);
            if let Ok(path) = pb.build() {
                window.paint_path(path, ink.opacity(alpha));
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

fn wave_bars_el(color: Hsla, anim_ms: f32) -> AnyElement {
    let delays = [0.0f32, -350.0, -700.0];
    let bars: Vec<AnyElement> = delays
        .into_iter()
        .map(|delay| {
            let phase = ((anim_ms - delay) / 1100.).rem_euclid(1.0);
            let half = if phase < 0.5 {
                phase * 2.0
            } else {
                (1.0 - phase) * 2.0
            };
            let eased = Easing::EaseInOut.sample(half);
            let scale_y = 0.35 + 0.65 * eased;
            div()
                .w(px(3.))
                .h(px(16. * scale_y))
                .rounded(px(2.))
                .bg(color)
                .into_any_element()
        })
        .collect();

    div()
        .flex()
        .items_center()
        .gap(px(3.))
        .h(px(16.))
        .children(bars)
        .into_any_element()
}

fn typing_bubble_el(look: &Look, anim_ms: f32) -> AnyElement {
    let delays = [0.0f32, 150.0, 300.0];
    let muted = look.muted;
    let dots: Vec<AnyElement> = delays
        .into_iter()
        .map(|delay| {
            let phase = ((anim_ms - delay) / 1000.).rem_euclid(1.0);
            let half = if phase < 0.5 {
                phase * 2.0
            } else {
                (1.0 - phase) * 2.0
            };
            let eased = Easing::EaseInOut.sample(half);
            let alpha = 0.3 + 0.7 * eased;
            let dy = -2.0 * eased;
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window, _| {
                    let center = bounds.center() + point(px(0.), px(dy));
                    paint_circle(center, px(3.), muted.opacity(alpha), window);
                },
            )
            .size(px(6.))
            .into_any_element()
        })
        .collect();

    div()
        .self_start()
        .px(px(14.))
        .py(px(13.))
        .rounded_tl(px(18.))
        .rounded_tr(px(18.))
        .rounded_br(px(18.))
        .rounded_bl(px(6.))
        .bg(look.assistant_bg)
        .border_1()
        .border_color(look.line)
        .flex()
        .items_center()
        .gap(px(4.))
        .children(dots)
        .into_any_element()
}
