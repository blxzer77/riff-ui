//! riff-uiux `CommentThread` and `AssistantMark`: a focused comment conversation
//! with replies, expandable assistant action status + tree-branched details,
//! shimmering assistant thinking indicator, and inline reply composer.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ContentMask, Context, Corners, CursorStyle, Edges,
    ElementId, Entity, FontWeight, HighlightStyle, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, PathBuilder, Pixels, Point, RenderImage, RenderOnce, Role,
    ShapedLine, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText,
    Subscription, Task, TextRun, Window, canvas, div, font, img, linear_color_stop,
    linear_gradient, point, prelude::FluentBuilder as _, px,
};
use image::Frame;
use smallvec::SmallVec;

use crate::comments_panel::format_relative_time;
use crate::paint::{format_grouped, rgba, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    AVATAR_SIZE, CHECK_BADGE_SIZE, HEAD_MIN_HEIGHT, ICON_BTN_SIZE, INPUT_HEIGHT, Look, MAX_WIDTH,
    SCROLL_MAX_HEIGHT, SEND_SIZE, STATUS_BTN_HEIGHT,
};

const SHINE_PERIOD_MS: f32 = 1600.;

/// Avatar appearance for a [`ThreadAuthor`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadAvatar {
    /// Blue-to-violet gradient mark matching `AssistantMark` in `comment-thread.tsx`.
    AssistantMark,
    /// Image URI or asset path.
    Image(SharedString),
}

/// Author of a message in [`CommentThread`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadAuthor {
    pub name: SharedString,
    pub avatar: Option<ThreadAvatar>,
    pub assistant: bool,
}

impl ThreadAuthor {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            avatar: None,
            assistant: false,
        }
    }

    pub fn assistant_default(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            avatar: Some(ThreadAvatar::AssistantMark),
            assistant: true,
        }
    }

    pub fn avatar_image(mut self, src: impl Into<SharedString>) -> Self {
        self.avatar = Some(ThreadAvatar::Image(src.into()));
        self
    }

    pub fn avatar_mark(mut self) -> Self {
        self.avatar = Some(ThreadAvatar::AssistantMark);
        self
    }

    pub fn is_assistant(mut self, assistant: bool) -> Self {
        self.assistant = assistant;
        self
    }

    fn initials(&self) -> String {
        self.name
            .split_whitespace()
            .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
            .take(2)
            .flat_map(char::to_uppercase)
            .collect()
    }
}

/// One message in [`CommentThread`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadMessage {
    pub id: SharedString,
    pub author: ThreadAuthor,
    pub created_at_ms: i64,
    pub text: SharedString,
    /// Optional assistant status summary row that folds open to show `details`.
    pub status: Option<SharedString>,
    pub details: Vec<SharedString>,
}

impl ThreadMessage {
    pub fn new(
        id: impl Into<SharedString>,
        author: ThreadAuthor,
        created_at_ms: i64,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            author,
            created_at_ms,
            text: text.into(),
            status: None,
            details: Vec::new(),
        }
    }

    pub fn status(mut self, status: impl Into<SharedString>) -> Self {
        self.status = Some(status.into());
        self
    }

    pub fn details(mut self, details: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.details = details.into_iter().map(Into::into).collect();
        self
    }
}

/// Standalone blue-to-violet gradient mark exported alongside [`CommentThread`].
#[derive(IntoElement)]
pub struct AssistantMark {
    size: Pixels,
}

impl Default for AssistantMark {
    fn default() -> Self {
        Self::new()
    }
}

impl AssistantMark {
    pub fn new() -> Self {
        Self { size: AVATAR_SIZE }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for AssistantMark {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        assistant_mark_el(self.size)
    }
}

pub type ReplyHandler = Rc<dyn Fn(&str, &mut Window, &mut App) -> Option<ThreadMessage> + 'static>;
pub type CloseHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Visual/state pin overrides for stories and deterministic tests.
#[derive(Clone, Debug, Default)]
pub struct CommentThreadPin {
    pub open_ids: Vec<SharedString>,
    pub thinking: Option<bool>,
    pub draft: Option<SharedString>,
    pub now_ms: Option<i64>,
    pub freeze: Option<Duration>,
}

fn is_edit_prefix(text: &str) -> bool {
    let t = text.trim();
    if t.len() < 5 {
        return false;
    }
    let Some((cmd, rest)) = t.split_at_checked(5) else {
        return false;
    };
    cmd.eq_ignore_ascii_case("/edit")
        && (rest.is_empty() || !rest.chars().next().is_some_and(char::is_alphanumeric))
}

fn strip_edit_word(text: &str) -> &str {
    let t = text.trim();
    if let Some((cmd, rest)) = t.split_at_checked(5)
        && cmd.eq_ignore_ascii_case("/edit")
    {
        return rest.trim_start();
    }
    t
}

fn epoch_now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

struct State {
    messages: Vec<ThreadMessage>,
    open_ids: BTreeSet<SharedString>,
    input: Entity<InputState>,
    draft: SharedString,
    thinking: bool,
    now_ms: i64,
    started: Instant,
    suppress_change: Rc<Cell<bool>>,
    pinned_draft_applied: Option<SharedString>,
    current_user: ThreadAuthor,
    on_reply: Option<ReplyHandler>,
    _clock_task: Option<Task<()>>,
    _sub: Subscription,
}

impl State {
    fn new(
        initial: Vec<ThreadMessage>,
        current_user: ThreadAuthor,
        placeholder: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder(placeholder);
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("Reply".into()))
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
                    this.draft = this.input.read(cx).value();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.send(window, cx);
                }
                InputEvent::Focus | InputEvent::Blur => {
                    cx.notify();
                }
            },
        );

        let clock = cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                let alive = weak
                    .update(cx, |this, cx| {
                        this.now_ms = epoch_now_ms();
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        });

        Self {
            messages: initial,
            open_ids: BTreeSet::new(),
            input,
            draft: SharedString::default(),
            thinking: false,
            now_ms: epoch_now_ms(),
            started: Instant::now(),
            suppress_change,
            pinned_draft_applied: None,
            current_user,
            on_reply: None,
            _clock_task: Some(clock),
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

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let trimmed = self.draft.trim().to_owned();
        if trimmed.is_empty() || self.thinking {
            return;
        }
        let now = epoch_now_ms();
        self.draft = SharedString::default();
        self.set_input_value(SharedString::default(), window, cx);
        self.now_ms = now;
        self.messages.push(ThreadMessage::new(
            format!("m-{now}"),
            self.current_user.clone(),
            now,
            trimmed.clone(),
        ));
        if let Some(cb) = self.on_reply.clone()
            && let Some(mut reply) = cb(&trimmed, window, cx)
        {
            reply.created_at_ms = epoch_now_ms();
            self.messages.push(reply);
        }
        cx.notify();
    }

    fn toggle_details(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if !self.open_ids.remove(id) {
            self.open_ids.insert(id.clone());
        }
        cx.notify();
    }
}

/// Focused comment conversation with expandable assistant action details,
/// shimmering thinking status, and reply composer.
#[derive(IntoElement)]
pub struct CommentThread {
    id: ElementId,
    title: SharedString,
    messages: Vec<ThreadMessage>,
    current_user: ThreadAuthor,
    assistant: Option<ThreadAuthor>,
    width: Option<Pixels>,
    on_reply: Option<ReplyHandler>,
    on_close: Option<CloseHandler>,
    pin: Option<CommentThreadPin>,
}

impl CommentThread {
    pub fn new(
        id: impl Into<ElementId>,
        messages: impl IntoIterator<Item = ThreadMessage>,
        current_user: ThreadAuthor,
    ) -> Self {
        Self {
            id: id.into(),
            title: "Comment".into(),
            messages: messages.into_iter().collect(),
            current_user,
            assistant: None,
            width: None,
            on_reply: None,
            on_close: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn assistant(mut self, assistant: ThreadAuthor) -> Self {
        self.assistant = Some(assistant);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_reply(
        mut self,
        f: impl Fn(&str, &mut Window, &mut App) -> Option<ThreadMessage> + 'static,
    ) -> Self {
        self.on_reply = Some(Rc::new(f));
        self
    }

    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: CommentThreadPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for CommentThread {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();

        let placeholder: SharedString = match &self.assistant {
            Some(a) => format!("Reply, or ask @{}…", a.name).into(),
            None => "Add comment…".into(),
        };

        let state: Entity<State> = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let mut s = State::new(
                self.messages.clone(),
                self.current_user.clone(),
                placeholder.clone(),
                window,
                cx,
            );
            if let Some(p) = &pin {
                for oid in &p.open_ids {
                    s.open_ids.insert(oid.clone());
                }
                if let Some(th) = p.thinking {
                    s.thinking = th;
                }
            }
            s
        });

        let user_clone = self.current_user.clone();
        let on_reply_cb = self.on_reply.clone();
        let (messages, open_ids, input_entity, draft, thinking, now_ms, started) =
            state.update(cx, |s, cx| {
                s.current_user = user_clone;
                s.on_reply = on_reply_cb;
                if let Some(pinned_draft) = pin.as_ref().and_then(|p| p.draft.clone())
                    && s.pinned_draft_applied.as_ref() != Some(&pinned_draft)
                {
                    s.draft = pinned_draft.clone();
                    s.set_input_value(pinned_draft.clone(), window, cx);
                    s.pinned_draft_applied = Some(pinned_draft);
                }
                let editor_style = InputEditorStyle {
                    foreground: look.ink,
                    muted_foreground: look.subtle,
                    caret: look.ink,
                    selection: look.focus.opacity(0.22),
                    ..Default::default()
                };
                s.input.update(cx, |inp, cx| {
                    inp.set_placeholder(placeholder.clone(), window, cx);
                    inp.set_editor_style(editor_style);
                    inp.set_editor_paddings(Edges {
                        top: px(6.),
                        right: px(0.),
                        bottom: px(6.),
                        left: px(0.),
                    });
                });
                (
                    s.messages.clone(),
                    s.open_ids.clone(),
                    s.input.clone(),
                    s.draft.clone(),
                    pin.as_ref().and_then(|p| p.thinking).unwrap_or(s.thinking),
                    pin.as_ref().and_then(|p| p.now_ms).unwrap_or(s.now_ms),
                    s.started,
                )
            });

        let anim_ms = pin
            .as_ref()
            .and_then(|p| p.freeze)
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);
        if thinking && pin.as_ref().and_then(|p| p.freeze).is_none() {
            window.request_animation_frame();
        }

        // Header
        let count_text = format!(
            "{} {}",
            format_grouped(messages.len() as u64),
            if messages.len() == 1 {
                "message"
            } else {
                "messages"
            }
        );

        let close_btn = self.on_close.clone().map(|on_close| {
            let hover = look.hover;
            let ink = look.ink;
            div()
                .id(ElementId::Name(format!("{}-close", self.id).into()))
                .role(Role::Button)
                .flex_none()
                .size(ICON_BTN_SIZE)
                .rounded(look.icon_radius)
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .text_color(look.muted)
                .hover(move |s| s.bg(hover).text_color(ink))
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.prevent_default();
                })
                .on_click(move |_, window, cx| on_close(window, cx))
                .child(glyph_x(look.muted))
        });

        let header = div()
            .w_full()
            .min_h(HEAD_MIN_HEIGHT)
            .py(px(6.))
            .pr(px(10.))
            .pl(px(18.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .min_w_0()
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .mr_auto()
                    .whitespace_nowrap()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(count_text),
            )
            .when_some(close_btn, |d, b| d.child(b));

        // Message list
        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let mut msg_els: Vec<AnyElement> = Vec::with_capacity(messages.len() + 1);
        for msg in &messages {
            let is_open = open_ids.contains(&msg.id);
            let is_cmd = is_edit_prefix(msg.text.as_ref());

            let meta = div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(9.))
                .min_w_0()
                .child(thread_avatar_el(&msg.author, &look))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(msg.author.name.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .ml_auto()
                        .whitespace_nowrap()
                        .font(tnum_font.clone())
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child(format_relative_time(msg.created_at_ms, now_ms)),
                );

            let text_el = (!msg.text.is_empty()).then(|| {
                let body = if is_cmd {
                    format!("/Edit {}", strip_edit_word(msg.text.as_ref()))
                } else {
                    msg.text.to_string()
                };
                let highlights = if is_cmd {
                    vec![(
                        0..5,
                        HighlightStyle {
                            color: Some(look.muted),
                            ..Default::default()
                        },
                    )]
                } else {
                    Vec::new()
                };
                div()
                    .mt(px(8.))
                    .w_full()
                    .text_size(px(14.))
                    .line_height(px(21.))
                    .text_color(look.text)
                    .child(StyledText::new(body).with_highlights(highlights))
            });

            let status_el = msg.status.as_ref().map(|status_label| {
                let has_details = !msg.details.is_empty();
                let mid = msg.id.clone();
                let state_tog = state.clone();
                let row_hover = look.row_hover;

                let mut btn = div()
                    .id(ElementId::Name(
                        format!("{}-status-{}", self.id, msg.id).into(),
                    ))
                    .role(Role::Button)
                    .ml(px(-4.))
                    .h(STATUS_BTN_HEIGHT)
                    .pl(px(8.))
                    .pr(px(6.))
                    .rounded(look.icon_radius)
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .max_w_full()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child(
                        div()
                            .flex_none()
                            .size(CHECK_BADGE_SIZE)
                            .rounded_full()
                            .bg(look.ok)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(glyph_small_check(gpui_kit::white())),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(status_label.clone()),
                    )
                    .when(has_details, |d| d.child(glyph_chevron(is_open, look.muted)));

                if has_details {
                    btn = btn
                        .cursor(CursorStyle::PointingHand)
                        .hover(move |s| s.bg(row_hover))
                        .on_mouse_down(MouseButton::Left, |_, window, _| {
                            window.prevent_default();
                        })
                        .on_click(move |_, _, cx| {
                            state_tog.update(cx, |s, cx| s.toggle_details(&mid, cx));
                        });
                }

                let details_el = (has_details && is_open).then(|| {
                    let dot_color = look.dot;
                    let items: Vec<AnyElement> = msg
                        .details
                        .iter()
                        .enumerate()
                        .map(|(i, detail)| {
                            let is_first = i == 0;
                            div()
                                .relative()
                                .mt(if is_first { px(5.) } else { px(6.) })
                                .text_size(px(13.))
                                .line_height(px(19.))
                                .text_color(look.muted)
                                .child(tree_branch_el(is_first, dot_color))
                                .child(detail.clone())
                                .into_any_element()
                        })
                        .collect();

                    div().pl(px(28.)).flex().flex_col().children(items)
                });

                div()
                    .mt(px(8.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(btn)
                    .when_some(details_el, |d, det| d.child(det))
            });

            msg_els.push(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(meta)
                    .when_some(text_el, |d, t| d.child(t))
                    .when_some(status_el, |d, s| d.child(s))
                    .into_any_element(),
            );
        }

        if thinking && let Some(assistant) = &self.assistant {
            let sweep_frac = (anim_ms % SHINE_PERIOD_MS) / SHINE_PERIOD_MS;
            msg_els.push(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(9.))
                            .child(thread_avatar_el(assistant, &look))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .line_height(px(20.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(assistant.name.clone()),
                            ),
                    )
                    .child(div().mt(px(8.)).child(thinking_shimmer_el(
                        theme.font_family.clone(),
                        look.subtle,
                        rgba(255, 255, 255, 0.9),
                        sweep_frac,
                        window,
                    )))
                    .into_any_element(),
            );
        }

        let card = div()
            .w_full()
            .overflow_hidden()
            .bg(look.card)
            .border_1()
            .border_color(look.border)
            .rounded(look.card_radius)
            .shadow(look.card_shadow.clone())
            .child(
                div()
                    .id(ElementId::Name(format!("{}-scroll", self.id).into()))
                    .w_full()
                    .max_h(SCROLL_MAX_HEIGHT)
                    .overflow_y_scroll()
                    .pt(px(16.))
                    .px(px(18.))
                    .pb(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .children(msg_els),
            );

        // Composer
        let can_send = !draft.trim().is_empty() && !thinking;
        let state_send = state.clone();
        let mut send_btn = div()
            .id(ElementId::Name(format!("{}-send", self.id).into()))
            .role(Role::Button)
            .flex_none()
            .size(SEND_SIZE)
            .rounded_full()
            .bg(linear_gradient(
                180.,
                linear_color_stop(look.send_top, 0.),
                linear_color_stop(look.send_bot, 1.),
            ))
            .shadow(look.send_shadow.clone())
            .flex()
            .items_center()
            .justify_center()
            .child(glyph_up_arrow(look.send_fg));

        if can_send {
            send_btn = send_btn
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.prevent_default();
                })
                .on_click(move |_, window, cx| {
                    state_send.update(cx, |s, cx| s.send(window, cx));
                });
        } else {
            send_btn = send_btn.opacity(0.3);
        }

        let composer = div()
            .w_full()
            .py(px(9.))
            .pr(px(9.))
            .pl(px(18.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex_none()
                    .flex_1()
                    .min_w_0()
                    .h(INPUT_HEIGHT)
                    .font_family(theme.font_family.clone())
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child(Input::new(&input_entity)),
            )
            .child(send_btn);

        let mut root = div()
            .id(self.id.clone())
            .p(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family.clone())
            .text_color(look.ink)
            .flex()
            .flex_col();

        if let Some(w) = self.width {
            root = root.w(w).max_w(MAX_WIDTH);
        } else {
            root = root.w_full().max_w(MAX_WIDTH);
        }

        root.child(header).child(card).child(composer)
    }
}

fn assistant_mark_image() -> Arc<RenderImage> {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    IMG.get_or_init(|| {
        const N: usize = 48;
        let mut bgra = vec![0u8; N * N * 4];
        let c0 = [91.0f32, 157.0, 255.0]; // #5b9dff
        let c1 = [47.0f32, 107.0, 255.0]; // #2f6bff
        let c2 = [139.0f32, 92.0, 246.0]; // #8b5cf6
        let center = (N as f32) * 0.5;
        let radius = center;

        for y in 0..N {
            for x in 0..N {
                let fx = x as f32 + 0.5;
                let fy = y as f32 + 0.5;
                let dist = ((fx - center).powi(2) + (fy - center).powi(2)).sqrt();
                let cov = (radius - dist + 0.5).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                // Linear gradient from (3,3) to (21,21) in 24x24 -> normalized [0.125, 0.875]
                let nx = fx / N as f32;
                let ny = fy / N as f32;
                let t = (((nx - 0.125) + (ny - 0.125)) / 1.5).clamp(0.0, 1.0);
                let rgb = if t <= 0.5 {
                    let u = t * 2.0;
                    [
                        c0[0] + (c1[0] - c0[0]) * u,
                        c0[1] + (c1[1] - c0[1]) * u,
                        c0[2] + (c1[2] - c0[2]) * u,
                    ]
                } else {
                    let u = (t - 0.5) * 2.0;
                    [
                        c1[0] + (c2[0] - c1[0]) * u,
                        c1[1] + (c2[1] - c1[1]) * u,
                        c1[2] + (c2[2] - c1[2]) * u,
                    ]
                };
                let p = (y * N + x) * 4;
                bgra[p] = rgb[2].round() as u8;
                bgra[p + 1] = rgb[1].round() as u8;
                bgra[p + 2] = rgb[0].round() as u8;
                bgra[p + 3] = (cov * 255.0).round() as u8;
            }
        }
        let img =
            image::RgbaImage::from_raw(N as u32, N as u32, bgra).expect("exact BGRA mark buffer");
        Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
    })
    .clone()
}

fn assistant_mark_el(size: Pixels) -> AnyElement {
    let img = assistant_mark_image();
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let _ = window.paint_image(
                bounds,
                bounds,
                Corners::all(bounds.size.width * 0.5),
                img.clone(),
                0,
                false,
            );
        },
    )
    .flex_none()
    .size(size)
    .into_any_element()
}

fn thread_avatar_el(author: &ThreadAuthor, look: &Look) -> AnyElement {
    match &author.avatar {
        Some(ThreadAvatar::AssistantMark) => assistant_mark_el(AVATAR_SIZE),
        Some(ThreadAvatar::Image(src)) => div()
            .flex_none()
            .size(AVATAR_SIZE)
            .rounded_full()
            .border_1()
            .border_color(look.avatar_ring)
            .child(img(src.clone()).size(AVATAR_SIZE).rounded(px(999.)))
            .into_any_element(),
        None => div()
            .flex_none()
            .size(AVATAR_SIZE)
            .rounded_full()
            .bg(look.initials_bg)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(9.))
            .line_height(px(9.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(look.accent_text)
            .child(author.initials())
            .into_any_element(),
    }
}

fn tree_branch_el(is_first: bool, color: Hsla) -> AnyElement {
    let top_y = if is_first { px(-5.) } else { px(-3.) };
    let h = if is_first { px(15.) } else { px(13.) };
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let l = bounds.left() + px(0.625);
            let t = bounds.top();
            let b = bounds.bottom() - px(0.625);
            let r = bounds.right();
            let cr = px(4.375);
            let mut pb = PathBuilder::stroke(px(1.25));
            pb.move_to(point(l, t));
            pb.line_to(point(l, b - cr));
            pb.arc_to(point(cr, cr), px(0.), false, false, point(l + cr, b));
            pb.line_to(point(r, b));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .left(px(-16.625))
    .top(top_y)
    .w(px(10.5))
    .h(h)
    .into_any_element()
}

fn glyph_x(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            pb.move_to(p(4., 4.));
            pb.line_to(p(12., 12.));
            pb.move_to(p(12., 4.));
            pb.line_to(p(4., 12.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(16.))
    .into_any_element()
}

fn glyph_small_check(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            pb.move_to(p(4., 8.3));
            pb.line_to(p(6.6, 10.9));
            pb.line_to(p(12., 5.4));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(12.))
    .into_any_element()
}

fn glyph_chevron(open: bool, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let p = |x: f32, y: f32| -> Point<Pixels> {
                let (rx, ry) = if open { (16. - x, 16. - y) } else { (x, y) };
                bounds.origin + point(px(rx * s), px(ry * s))
            };
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            pb.move_to(p(4.5, 6.25));
            pb.line_to(p(8., 9.75));
            pb.line_to(p(11.5, 6.25));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn glyph_up_arrow(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            pb.move_to(p(8., 13.));
            pb.line_to(p(8., 3.));
            pb.move_to(p(3.5, 7.5));
            pb.line_to(p(8., 3.));
            pb.line_to(p(12.5, 7.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(14.))
    .into_any_element()
}

fn thinking_shimmer_el(
    font_family: SharedString,
    base_color: Hsla,
    shine: Hsla,
    sweep_frac: f32,
    window: &mut Window,
) -> AnyElement {
    let text: SharedString = "Thinking…".into();
    let font_size = px(14.);
    let line_height = px(20.);
    let run = TextRun {
        len: text.len(),
        font: font(font_family),
        color: base_color,
        ..Default::default()
    };
    let line: Arc<ShapedLine> = Arc::new(window.text_system().shape_line(
        text,
        font_size,
        &[run],
        None,
    ));
    let total_w = line.width.max(px(0.));

    div()
        .flex_none()
        .w(total_w)
        .h(line_height)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let ascent = line.ascent.round();
                    let descent = line.descent.round();
                    let box_h = ascent + descent;
                    let baseline = bounds.top() + (bounds.size.height - box_h) * 0.5 + ascent;
                    let sf = window.scale_factor();
                    let snapped = px((f32::from(baseline) * sf + 0.5).floor() / sf);
                    let origin = point(bounds.left(), snapped);

                    let paint_glyphs = |col: Hsla, win: &mut Window| {
                        for run in &line.runs {
                            for glyph in &run.glyphs {
                                if !glyph.is_emoji {
                                    let _ = win.paint_glyph(
                                        origin + glyph.position,
                                        run.font_id,
                                        glyph.id,
                                        font_size,
                                        col,
                                    );
                                }
                            }
                        }
                    };

                    paint_glyphs(base_color, window);

                    let w = bounds.size.width;
                    let center = bounds.left() + w * (-0.5 + 2.0 * sweep_frac);
                    let half_w = w * 0.45;
                    const LAYERS: usize = 12;
                    for layer in 0..LAYERS {
                        let reached = |k: usize| shine.a * k as f32 / LAYERS as f32;
                        let alpha =
                            1. - (1. - reached(layer + 1)) / (1. - reached(layer)).max(1e-6);
                        let col = Hsla { a: alpha, ..shine };
                        let hw = half_w * (1. - layer as f32 / LAYERS as f32);
                        let left = (center - hw).max(bounds.left());
                        let right = (center + hw).min(bounds.right());
                        if right <= left {
                            continue;
                        }
                        let band = Bounds::from_corners(
                            point(left, bounds.top()),
                            point(right, bounds.bottom()),
                        );
                        window.with_content_mask(Some(ContentMask { bounds: band }), |win| {
                            paint_glyphs(col, win);
                        });
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
