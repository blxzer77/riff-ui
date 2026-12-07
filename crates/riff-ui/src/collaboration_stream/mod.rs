//! riff-uiux `CollaborationStream`: multi-agent collaboration message stream
//! with agent filter tabs, deterministic 3×3 pixel marks, consecutive grouping,
//! reply quotes, inline brand logos, expandable detail cards, attachment
//! preview dialog, and live composer with `@` mention picker and reply bar.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::base::Easing;
use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, Textarea, TextareaState,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, BorderStyle, Bounds, ContentMask, Context, Corners,
    CursorStyle, Edges, ElementId, Entity, FocusHandle, Focusable, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, Point, RenderOnce, Role, ShapedLine, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, TestSupportExt as _, TextRun,
    Window, canvas, deferred, div, font, img, linear_color_stop, linear_gradient, point, px, quad,
    size, svg,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
pub use style::StreamBrandLogo;
use style::{
    BUBBLE_MAX_W, DEFAULT_MAX_HEIGHT, Look, PIXEL_DELAYS_MS, PIXEL_PERIOD_MS, PULSE_PERIOD_MS,
    SWEEP_PERIOD_MS, agent_mark_color, brand_logo_image, pixel_mark,
};

pub type SendHandler = Rc<dyn Fn(&StreamDraft, &mut Window, &mut App) + 'static>;
pub type SelectHandler = Rc<dyn Fn(Option<&str>, &mut Window, &mut App) + 'static>;
pub type FocusAgentHandler = Rc<dyn Fn(Option<&str>, &mut Window, &mut App) + 'static>;

/// Icon used for agent avatars and detail item tiles.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum StreamIcon {
    Brand(StreamBrandLogo),
    Svg(SharedString),
}

/// One participating agent in [`CollaborationStream`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub avatar: Option<StreamIcon>,
}

impl StreamAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            avatar: None,
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn avatar(mut self, icon: StreamIcon) -> Self {
        self.avatar = Some(icon);
        self
    }
}

/// Message classification in [`CollaborationStream`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StreamMessageKind {
    Ask,
    Reply,
    Handoff,
    #[default]
    Share,
    Question,
    Spawn,
}

/// Type of an attachment chip on a [`StreamMessage`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamAttachmentKind {
    File,
    Folder,
    Table,
    Tool,
    Link,
}

/// Infers attachment kind from its label when `kind` is omitted.
pub fn infer_attachment_kind(label: &str) -> StreamAttachmentKind {
    if label.ends_with('/') {
        return StreamAttachmentKind::Folder;
    }
    let lower = label.to_ascii_lowercase();
    if lower.ends_with(".csv")
        || lower.ends_with(".tsv")
        || lower.ends_with(".xls")
        || lower.ends_with(".xlsx")
    {
        return StreamAttachmentKind::Table;
    }
    StreamAttachmentKind::File
}

/// Middle-ellipsizes a label to at most `max_chars` characters.
pub fn middle_truncate(label: &str, max_chars: usize) -> String {
    let chars: Vec<char> = label.chars().collect();
    if chars.len() <= max_chars || max_chars < 5 {
        return label.to_owned();
    }
    let head = (max_chars - 1).div_ceil(2);
    let tail = (max_chars - 1) / 2;
    let mut out = String::with_capacity(label.len());
    for &c in &chars[..head] {
        out.push(c);
    }
    out.push('\u{2026}');
    for &c in &chars[chars.len() - tail..] {
        out.push(c);
    }
    out
}

/// File, folder, table, tool, or link attachment attached to a [`StreamMessage`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamAttachment {
    pub label: SharedString,
    pub kind: Option<StreamAttachmentKind>,
    pub preview: Option<SharedString>,
    pub meta: Option<SharedString>,
}

impl StreamAttachment {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            kind: None,
            preview: None,
            meta: None,
        }
    }

    pub fn kind(mut self, kind: StreamAttachmentKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn preview(mut self, preview: impl Into<SharedString>) -> Self {
        let p = preview.into();
        self.preview = (!p.is_empty()).then_some(p);
        self
    }

    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        let m = meta.into();
        self.meta = (!m.is_empty()).then_some(m);
        self
    }

    pub fn resolved_kind(&self) -> StreamAttachmentKind {
        self.kind
            .unwrap_or_else(|| infer_attachment_kind(self.label.as_ref()))
    }

    pub fn display_label(&self) -> String {
        match self.resolved_kind() {
            StreamAttachmentKind::Link | StreamAttachmentKind::Tool => self.label.to_string(),
            _ => middle_truncate(self.label.as_ref(), 40),
        }
    }
}

/// Key/value metric inside a message's expandable details card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamFact {
    pub label: SharedString,
    pub value: SharedString,
}

impl StreamFact {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Sub-item row inside a message's expandable details card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamDetailItem {
    pub label: SharedString,
    pub detail: Option<SharedString>,
    pub icon: Option<StreamIcon>,
}

impl StreamDetailItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            detail: None,
            icon: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }

    pub fn icon(mut self, icon: StreamIcon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Expandable provenance/detail card attached to a [`StreamMessage`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StreamDetails {
    pub facts: Vec<StreamFact>,
    pub items: Vec<StreamDetailItem>,
}

impl StreamDetails {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn facts(mut self, facts: impl IntoIterator<Item = StreamFact>) -> Self {
        self.facts = facts.into_iter().collect();
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = StreamDetailItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }
}

/// One message entry in [`CollaborationStream`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamMessage {
    pub id: SharedString,
    pub from: SharedString,
    pub to: Vec<SharedString>,
    pub kind: StreamMessageKind,
    pub text: SharedString,
    pub at: Option<SharedString>,
    pub reply_to: Option<SharedString>,
    pub typing: bool,
    pub attachments: Vec<StreamAttachment>,
    pub details: Option<StreamDetails>,
}

impl StreamMessage {
    pub fn new(
        id: impl Into<SharedString>,
        from: impl Into<SharedString>,
        to: impl IntoIterator<Item = impl Into<SharedString>>,
        kind: StreamMessageKind,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: to.into_iter().map(Into::into).collect(),
            kind,
            text: text.into(),
            at: None,
            reply_to: None,
            typing: false,
            attachments: Vec::new(),
            details: None,
        }
    }

    pub fn at(mut self, at: impl Into<SharedString>) -> Self {
        let s = at.into();
        self.at = (!s.is_empty()).then_some(s);
        self
    }

    pub fn reply_to(mut self, msg_id: impl Into<SharedString>) -> Self {
        let s = msg_id.into();
        self.reply_to = (!s.is_empty()).then_some(s);
        self
    }

    pub fn typing(mut self, typing: bool) -> Self {
        self.typing = typing;
        self
    }

    pub fn attachments(mut self, attachments: impl IntoIterator<Item = StreamAttachment>) -> Self {
        self.attachments = attachments.into_iter().collect();
        self
    }

    pub fn details(mut self, details: StreamDetails) -> Self {
        self.details = Some(details);
        self
    }
}

/// Outgoing message payload emitted by [`CollaborationStream::on_send`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamDraft {
    pub text: SharedString,
    pub to: Vec<SharedString>,
    pub reply_to: Option<SharedString>,
}

/// Deterministic overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct CollaborationStreamPin {
    pub freeze: Option<Duration>,
    pub draft: Option<SharedString>,
    pub preview_attachment: Option<(SharedString, usize)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TextSegment {
    Text(String),
    Logo {
        name: String,
        brand: StreamBrandLogo,
    },
}

/// Splits `text` on word boundaries matching any entry in `logos`.
pub(crate) fn split_text_with_logos(
    text: &str,
    logos: &[(SharedString, StreamBrandLogo)],
) -> Vec<TextSegment> {
    if logos.is_empty() || text.is_empty() {
        return vec![TextSegment::Text(text.to_owned())];
    }
    let mut sorted: Vec<(&str, StreamBrandLogo)> =
        logos.iter().map(|(k, b)| (k.as_ref(), *b)).collect();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

    let mut out = Vec::new();
    let mut buf = String::new();
    let mut pos = 0usize;

    while pos < text.len() {
        let prev_is_alnum = text[..pos]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric);

        let mut matched: Option<(&str, StreamBrandLogo)> = None;
        if !prev_is_alnum {
            let rest = &text[pos..];
            for &(key, brand) in &sorted {
                if !key.is_empty() && rest.starts_with(key) {
                    let after_ok = rest[key.len()..]
                        .chars()
                        .next()
                        .is_none_or(|c| !c.is_alphanumeric());
                    if after_ok {
                        matched = Some((key, brand));
                        break;
                    }
                }
            }
        }

        if let Some((key, brand)) = matched {
            if !buf.is_empty() {
                out.push(TextSegment::Text(std::mem::take(&mut buf)));
            }
            out.push(TextSegment::Logo {
                name: key.to_owned(),
                brand,
            });
            pos += key.len();
        } else if let Some(ch) = text[pos..].chars().next() {
            buf.push(ch);
            pos += ch.len_utf8();
        } else {
            break;
        }
    }

    if !buf.is_empty() {
        out.push(TextSegment::Text(buf));
    }
    out
}

struct StreamState {
    selected: Option<SharedString>,
    focus_agent: Option<SharedString>,
    flash_msg: Option<SharedString>,
    preview_attachment: Option<(SharedString, usize)>,
    reply_to: Option<SharedString>,
    draft_to: Vec<SharedString>,
    mention_open: bool,
    draft: SharedString,
    input: Entity<TextareaState>,
    suppress_change: Rc<Cell<bool>>,
    last_placeholder: SharedString,
    started: Instant,
    focus_handle: FocusHandle,
    _sub: Subscription,
}

impl StreamState {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder: SharedString = "Message the agents \u{2013} @ to name one".into();
        let ph_init = placeholder.clone();
        let input = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx)
                .placeholder(ph_init)
                .soft_wrap(true)
                .auto_grow(1, 4);
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some(SharedString::from("Message the agents")))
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
                        if val.ends_with('@') {
                            this.mention_open = true;
                        }
                        this.draft = val;
                        cx.notify();
                    }
                }
            },
        );

        Self {
            selected: None,
            focus_agent: None,
            flash_msg: None,
            preview_attachment: None,
            reply_to: None,
            draft_to: Vec::new(),
            mention_open: false,
            draft: SharedString::default(),
            input,
            suppress_change,
            last_placeholder: placeholder,
            started: Instant::now(),
            focus_handle: cx.focus_handle().tab_stop(true),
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

    fn submit_draft(
        &mut self,
        controlled_draft: Option<&SharedString>,
        reply_author: Option<&SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<StreamDraft> {
        let current = controlled_draft.unwrap_or(&self.draft);
        let trimmed = current.trim().to_owned();
        if trimmed.is_empty() {
            return None;
        }
        let to = if !self.draft_to.is_empty() {
            self.draft_to.clone()
        } else if let Some(author) = reply_author {
            vec![author.clone()]
        } else {
            vec![SharedString::from("all")]
        };
        let reply_to = self.reply_to.clone();

        if controlled_draft.is_none() {
            self.draft = SharedString::default();
            self.set_input_value(SharedString::default(), window, cx);
        }
        self.reply_to = None;
        self.draft_to.clear();
        self.mention_open = false;
        cx.notify();

        Some(StreamDraft {
            text: trimmed.into(),
            to,
            reply_to,
        })
    }
}

impl Focusable for StreamState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Multi-agent collaboration stream matching riff-uiux `CollaborationStream`.
#[derive(IntoElement)]
pub struct CollaborationStream {
    id: ElementId,
    agents: Vec<StreamAgent>,
    messages: Vec<StreamMessage>,
    live: bool,
    max_height: Pixels,
    logos: Vec<(SharedString, StreamBrandLogo)>,
    selected: Option<Option<SharedString>>,
    focus_agent: Option<Option<SharedString>>,
    width: Option<Pixels>,
    on_send: Option<SendHandler>,
    on_select: Option<SelectHandler>,
    on_focus_agent: Option<FocusAgentHandler>,
    pin: Option<CollaborationStreamPin>,
}

impl CollaborationStream {
    pub fn new(
        id: impl Into<ElementId>,
        agents: impl IntoIterator<Item = StreamAgent>,
        messages: impl IntoIterator<Item = StreamMessage>,
    ) -> Self {
        Self {
            id: id.into(),
            agents: agents.into_iter().collect(),
            messages: messages.into_iter().collect(),
            live: false,
            max_height: DEFAULT_MAX_HEIGHT,
            logos: Vec::new(),
            selected: None,
            focus_agent: None,
            width: None,
            on_send: None,
            on_select: None,
            on_focus_agent: None,
            pin: None,
        }
    }

    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    pub fn max_height(mut self, height: Pixels) -> Self {
        self.max_height = height;
        self
    }

    pub fn logos(
        mut self,
        logos: impl IntoIterator<Item = (impl Into<SharedString>, StreamBrandLogo)>,
    ) -> Self {
        self.logos = logos.into_iter().map(|(k, b)| (k.into(), b)).collect();
        self
    }

    pub fn selected(mut self, selected: Option<SharedString>) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn focus_agent(mut self, focus_agent: Option<SharedString>) -> Self {
        self.focus_agent = Some(focus_agent);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_send(
        mut self,
        handler: impl Fn(&StreamDraft, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_send = Some(Rc::new(handler));
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn on_focus_agent(
        mut self,
        handler: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_focus_agent = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: CollaborationStreamPin) -> Self {
        self.pin = Some(pin);
        self
    }

    fn resolve_agent_name(&self, id: &str) -> SharedString {
        if id == "you" {
            return SharedString::from("You");
        }
        if id == "all" {
            return SharedString::from("Everyone");
        }
        self.agents
            .iter()
            .find(|a| a.id.as_ref() == id)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| SharedString::from(id.to_owned()))
    }

    fn resolve_agent_avatar(&self, id: &str) -> Option<&StreamIcon> {
        self.agents
            .iter()
            .find(|a| a.id.as_ref() == id)
            .and_then(|a| a.avatar.as_ref())
    }

    fn resolve_agent_color(&self, id: &str, look: &Look) -> Hsla {
        if id == "you" {
            return look.ink;
        }
        if let Some(idx) = self.agents.iter().position(|a| a.id.as_ref() == id) {
            agent_mark_color(idx)
        } else {
            look.pixel
        }
    }
}

impl RenderOnce for CollaborationStream {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_frozen = pin.freeze.is_some();

        let state_entity: Entity<StreamState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            StreamState::new,
        );

        let reply_to_now = state_entity.read(cx).reply_to.clone();
        let reply_orig = reply_to_now
            .as_ref()
            .and_then(|rid| self.messages.iter().find(|m| &m.id == rid));
        let reply_author_name = reply_orig.map(|m| self.resolve_agent_name(m.from.as_ref()));
        let effective_placeholder: SharedString = match &reply_author_name {
            Some(name) => format!("Answer {name}\u{2026}").into(),
            None => "Message the agents \u{2013} @ to name one".into(),
        };

        let controlled_draft = pin.draft.clone();
        state_entity.update(cx, |s, cx| {
            if let Some(d) = &controlled_draft
                && &s.draft != d
            {
                s.draft = d.clone();
                s.set_input_value(d.clone(), window, cx);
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
                    muted_foreground: look.muted,
                    caret: look.ink,
                    selection: look.focus.opacity(0.22),
                    ..Default::default()
                });
            });
        });

        let (
            state_selected,
            state_focus,
            flash_msg,
            preview_att,
            draft_to,
            mention_open,
            draft_value,
            input_entity,
            started,
            focus_handle,
        ) = {
            let snap = state_entity.read(cx);
            (
                snap.selected.clone(),
                snap.focus_agent.clone(),
                snap.flash_msg.clone(),
                pin.preview_attachment
                    .clone()
                    .or_else(|| snap.preview_attachment.clone()),
                snap.draft_to.clone(),
                snap.mention_open,
                controlled_draft
                    .clone()
                    .unwrap_or_else(|| snap.draft.clone()),
                snap.input.clone(),
                snap.started,
                snap.focus_handle.clone(),
            )
        };

        let active_selected = self.selected.clone().unwrap_or(state_selected);
        let active_focus = self.focus_agent.clone().unwrap_or(state_focus);
        let controlled_selected = self.selected.is_some();
        let controlled_focus = self.focus_agent.is_some();

        let has_typing = self.messages.iter().any(|m| m.typing);
        if (self.live || has_typing) && !is_frozen {
            window.request_animation_frame();
        }
        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.0);

        let pulse_alpha = if self.live && !is_frozen {
            let p = (anim_ms % PULSE_PERIOD_MS) / PULSE_PERIOD_MS;
            let half = if p < 0.5 { p * 2.0 } else { (1.0 - p) * 2.0 };
            1.0 - 0.55 * Easing::EaseInOut.sample(half)
        } else {
            1.0
        };
        let sweep_frac = if has_typing && !is_frozen {
            Some((anim_ms % SWEEP_PERIOD_MS) / SWEEP_PERIOD_MS)
        } else {
            None
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_medium = tnum_font.clone();
        tnum_medium.weight = FontWeight::MEDIUM;

        // Answered questions set: message IDs that have a reply from "you"
        let answered_ids: HashSet<&str> = self
            .messages
            .iter()
            .filter(|m| m.from.as_ref() == "you")
            .filter_map(|m| m.reply_to.as_deref())
            .collect();

        // Participating agent tabs (unique non-spawn `from` present in agents or "you")
        let mut seen_tabs = HashSet::new();
        let mut tab_agents: Vec<SharedString> = Vec::new();
        for m in &self.messages {
            if m.kind == StreamMessageKind::Spawn {
                continue;
            }
            let known = m.from.as_ref() == "you" || self.agents.iter().any(|a| a.id == m.from);
            if known && seen_tabs.insert(m.from.clone()) {
                tab_agents.push(m.from.clone());
            }
        }

        // --- 1. Top bar ---
        let mut tabs_row = div()
            .id(ElementId::from((self.id.clone(), "tabs")))
            .role(Role::TabList)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(2.))
            .p(px(2.));

        {
            let is_on = active_focus.is_none();
            let st_t = state_entity.clone();
            let fh_t = focus_handle.clone();
            let on_fa = self.on_focus_agent.clone();
            let ink = look.ink;
            tabs_row = tabs_row.child(
                div()
                    .id(ElementId::from((self.id.clone(), "tab-everyone")))
                    .role(Role::Tab)
                    .aria_label("Everyone")
                    .test_support()
                    .h(px(28.))
                    .px(px(8.))
                    .rounded(px(7.))
                    .when(is_on, |d| {
                        d.bg(look.card)
                            .shadow(look.shadow.clone())
                            .text_color(look.ink)
                    })
                    .when(!is_on, |d| {
                        d.text_color(look.muted).hover(move |s| s.text_color(ink))
                    })
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        fh_t.focus(window, cx);
                        if !controlled_focus {
                            st_t.update(cx, |s, cx| {
                                s.focus_agent = None;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_fa {
                            cb(None, window, cx);
                        }
                    })
                    .child("Everyone"),
            );
        }

        for aid in &tab_agents {
            let is_on = active_focus.as_ref() == Some(aid);
            let name = self.resolve_agent_name(aid.as_ref());
            let mark_col = self.resolve_agent_color(aid.as_ref(), &look);
            let avatar = self.resolve_agent_avatar(aid.as_ref());
            let busy = self.messages.iter().any(|m| m.typing && &m.from == aid);

            let st_t = state_entity.clone();
            let fh_t = focus_handle.clone();
            let on_fa = self.on_focus_agent.clone();
            let aid_c = aid.clone();
            let ink = look.ink;

            tabs_row = tabs_row.child(
                div()
                    .id(ElementId::from((self.id.clone(), format!("tab-{aid}"))))
                    .role(Role::Tab)
                    .aria_label(name.clone())
                    .test_support()
                    .h(px(28.))
                    .px(px(8.))
                    .rounded(px(7.))
                    .when(is_on, |d| {
                        d.bg(look.card)
                            .shadow(look.shadow.clone())
                            .text_color(look.ink)
                    })
                    .when(!is_on, |d| {
                        d.text_color(look.muted).hover(move |s| s.text_color(ink))
                    })
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        fh_t.focus(window, cx);
                        let next = if is_on { None } else { Some(aid_c.clone()) };
                        if !controlled_focus {
                            st_t.update(cx, |s, cx| {
                                s.focus_agent = next.clone();
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_fa {
                            cb(next.as_deref(), window, cx);
                        }
                    })
                    .child(render_agent_mark(
                        aid.as_ref(),
                        avatar,
                        px(14.),
                        mark_col,
                        busy && !is_frozen,
                        anim_ms,
                        look.dark,
                    ))
                    .child(name),
            );
        }

        let live_el = self.live.then(|| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.muted)
                .child(status_dot_el(px(6.), look.accent.opacity(pulse_alpha)))
                .child("Live")
        });

        let top_bar = div()
            .w_full()
            .pt(px(2.))
            .pr(px(12.))
            .pb(px(6.))
            .pl(px(2.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(tabs_row)
            .when_some(live_el, |d, el| d.child(el));

        // --- 2. Stream panel ---
        let stream_body: AnyElement = if self.messages.is_empty() {
            let empty_msg = if self.live {
                "Waiting for the first message\u{2026}"
            } else {
                "No messages in this run"
            };
            div()
                .w_full()
                .py(px(44.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .text_color(look.muted)
                .child(empty_msg)
                .into_any_element()
        } else {
            let mut rows = Vec::with_capacity(self.messages.len());

            for (idx, msg) in self.messages.iter().enumerate() {
                let prev = idx.checked_sub(1).and_then(|p| self.messages.get(p));

                let matches_focus = match &active_focus {
                    Some(ag) => {
                        &msg.from == ag
                            || msg.to.iter().any(|t| t == ag)
                            || (msg.to.iter().any(|t| t.as_ref() == "all") && &msg.from != ag)
                    }
                    None => true,
                };
                let is_selected = active_selected.as_ref() == Some(&msg.id);
                let is_dimmed = if active_selected.is_some() {
                    !is_selected
                } else if active_focus.is_some() {
                    !matches_focus
                } else {
                    false
                };

                if msg.kind == StreamMessageKind::Spawn {
                    let from_name = self.resolve_agent_name(msg.from.as_ref());
                    let to_names: String = msg
                        .to
                        .iter()
                        .map(|t| self.resolve_agent_name(t.as_ref()).to_string())
                        .collect::<Vec<_>>()
                        .join(", ");

                    rows.push(
                        div()
                            .w_full()
                            .h(px(30.))
                            .pl(px(34.))
                            .pr(px(8.))
                            .when(is_dimmed, |d| d.opacity(0.3))
                            .flex()
                            .items_center()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.faint)
                            .child(format!("{from_name} started "))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.muted)
                                    .child(to_names),
                            )
                            .into_any_element(),
                    );
                    continue;
                }

                let same = prev.is_some_and(|p| {
                    p.kind != StreamMessageKind::Spawn
                        && p.from == msg.from
                        && p.to == msg.to
                        && !p.typing
                });
                let is_you = msg.from.as_ref() == "you";
                let is_flashed = flash_msg.as_ref() == Some(&msg.id);
                let needs_you = msg.kind == StreamMessageKind::Question
                    && !msg.typing
                    && msg.to.iter().any(|t| t.as_ref() == "you")
                    && !answered_ids.contains(msg.id.as_ref());

                let from_name = self.resolve_agent_name(msg.from.as_ref());
                let from_col = self.resolve_agent_color(msg.from.as_ref(), &look);
                let from_avatar = self.resolve_agent_avatar(msg.from.as_ref());

                // Header (when !same)
                let header_el = (!same).then(|| {
                    let handoff_pill = (msg.kind == StreamMessageKind::Handoff).then(|| {
                        div()
                            .h(px(18.))
                            .px(px(6.))
                            .rounded(px(5.))
                            .bg(look.fill)
                            .flex()
                            .items_center()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.text)
                            .child("Handoff")
                    });

                    let wait_pill = needs_you.then(|| {
                        div()
                            .h(px(18.))
                            .px(px(6.))
                            .rounded(px(5.))
                            .bg(look.wait_bg)
                            .flex()
                            .items_center()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.wait_fg)
                            .child("Needs you")
                    });

                    let reply_btn = (needs_you && self.on_send.is_some()).then(|| {
                        let st_r = state_entity.clone();
                        let fh_r = focus_handle.clone();
                        let mid_r = msg.id.clone();
                        let hover_bg = look.bubble_hover;
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("reply-{}", msg.id),
                            )))
                            .role(Role::Button)
                            .aria_label(format!("Reply to {from_name}"))
                            .test_support()
                            .h(px(20.))
                            .px(px(7.))
                            .rounded(px(6.))
                            .bg(look.card)
                            .shadow(look.shadow.clone())
                            .hover(move |s| s.bg(hover_bg))
                            .flex()
                            .items_center()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                fh_r.focus(window, cx);
                                st_r.update(cx, |s, cx| {
                                    s.reply_to = Some(mid_r.clone());
                                    cx.notify();
                                });
                            })
                            .child("Reply")
                    });

                    let at_el = msg.at.as_ref().map(|at| {
                        div()
                            .ml_auto()
                            .pl(px(8.))
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.faint)
                            .whitespace_nowrap()
                            .child(at.clone())
                    });

                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(from_name.clone()),
                        )
                        .when_some(handoff_pill, |d, p| d.child(p))
                        .when_some(wait_pill, |d, p| d.child(p))
                        .when_some(reply_btn, |d, b| d.child(b))
                        .when_some(at_el, |d, t| d.child(t))
                });

                // Quote or recipient pill
                let reply_target = msg
                    .reply_to
                    .as_ref()
                    .filter(|rid| prev.map(|p| &p.id) != Some(*rid))
                    .and_then(|rid| self.messages.iter().find(|m| &m.id == rid));

                let quote_el: Option<AnyElement> = if let Some(orig) = reply_target {
                    let orig_name = self.resolve_agent_name(orig.from.as_ref());
                    let orig_col = self.resolve_agent_color(orig.from.as_ref(), &look);
                    let orig_av = self.resolve_agent_avatar(orig.from.as_ref());
                    let st_q = state_entity.clone();
                    let fh_q = focus_handle.clone();
                    let orig_id = orig.id.clone();

                    Some(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("quote-{}", msg.id),
                            )))
                            .role(Role::Button)
                            .aria_label(format!("Jump to message from {orig_name}"))
                            .test_support()
                            .w_full()
                            .pt(px(5.))
                            .pr(px(10.))
                            .pb(px(6.))
                            .pl(px(8.))
                            .rounded(px(8.))
                            .bg(look.well)
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                fh_q.focus(window, cx);
                                st_q.update(cx, |s, cx| {
                                    s.flash_msg = Some(orig_id.clone());
                                    cx.notify();
                                });
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(look.muted)
                                            .child("to"),
                                    )
                                    .child(render_agent_mark(
                                        orig.from.as_ref(),
                                        orig_av,
                                        px(12.),
                                        orig_col,
                                        false,
                                        anim_ms,
                                        look.dark,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(orig_name),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(look.muted)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(orig.text.clone()),
                            )
                            .into_any_element(),
                    )
                } else if !same && !msg.to.is_empty() {
                    Some(render_recipient_chip(&self, &msg.to, anim_ms, &look))
                } else {
                    None
                };

                // Body text
                let body_text_el: AnyElement = if msg.typing {
                    shimmer_writing_el(
                        theme.font_family.clone(),
                        look.muted,
                        look.shine,
                        sweep_frac,
                        window,
                    )
                } else {
                    render_message_text(&msg.text, &self.logos, &look)
                };

                // Attachments
                let files_el = (!msg.attachments.is_empty()).then(|| {
                    let mut row = div().flex().flex_wrap().items_center().gap(px(6.));
                    for (att_idx, att) in msg.attachments.iter().enumerate() {
                        let st_p = state_entity.clone();
                        let fh_p = focus_handle.clone();
                        let mid_p = msg.id.clone();
                        let kind = att.resolved_kind();
                        let hover_bg = look.bubble_hover;

                        row = row.child(
                            div()
                                .id(ElementId::from((
                                    self.id.clone(),
                                    format!("att-{}-{att_idx}", msg.id),
                                )))
                                .role(Role::Button)
                                .aria_label(format!("Preview {}", att.label))
                                .test_support()
                                .h(px(24.))
                                .pl(px(7.))
                                .pr(px(8.))
                                .rounded(px(7.))
                                .bg(look.card)
                                .shadow(look.shadow.clone())
                                .hover(move |s| s.bg(hover_bg))
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(move |_, window, cx| {
                                    fh_p.focus(window, cx);
                                    st_p.update(cx, |s, cx| {
                                        s.preview_attachment = Some((mid_p.clone(), att_idx));
                                        cx.notify();
                                    });
                                })
                                .child(render_attachment_icon(kind, px(12.), look.muted))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .line_height(px(16.))
                                        .text_color(look.ink)
                                        .whitespace_nowrap()
                                        .child(att.display_label()),
                                ),
                        );
                    }
                    row
                });

                // Bubble click selects message
                let st_sel = state_entity.clone();
                let fh_sel = focus_handle.clone();
                let on_sel = self.on_select.clone();
                let mid_sel = msg.id.clone();
                let bubble_hover_bg = if is_you { look.you } else { look.bubble_hover };

                let bubble = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("msg-{}", msg.id),
                    )))
                    .role(Role::Button)
                    .aria_label(format!("Message from {from_name}"))
                    .test_support()
                    .max_w(BUBBLE_MAX_W)
                    .pt(px(10.))
                    .px(px(12.))
                    .pb(px(11.))
                    .rounded(px(12.))
                    .bg(if is_you { look.you } else { look.bubble })
                    .when(is_you, |d| d.border_1().border_color(look.you_line))
                    .when(is_flashed, |d| d.border_1().border_color(look.accent))
                    .hover(move |s| s.bg(bubble_hover_bg))
                    .flex()
                    .flex_col()
                    .gap(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        fh_sel.focus(window, cx);
                        let next = if is_selected {
                            None
                        } else {
                            Some(mid_sel.clone())
                        };
                        if !controlled_selected {
                            st_sel.update(cx, |s, cx| {
                                s.selected = next.clone();
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_sel {
                            cb(next.as_deref(), window, cx);
                        }
                    })
                    .when_some(header_el, |d, h| d.child(h))
                    .when_some(quote_el, |d, q| d.child(q))
                    .child(body_text_el)
                    .when_some(files_el, |d, f| d.child(f));

                let msg_row = if is_you {
                    div()
                        .w_full()
                        .px(px(8.))
                        .py(px(4.))
                        .when(same, |d| d.mt(px(-2.)))
                        .when(is_dimmed, |d| d.opacity(0.3))
                        .flex()
                        .justify_end()
                        .child(bubble)
                } else {
                    div()
                        .w_full()
                        .px(px(8.))
                        .py(px(4.))
                        .when(same, |d| d.mt(px(-2.)))
                        .when(is_dimmed, |d| d.opacity(0.3))
                        .flex()
                        .items_start()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex_none()
                                .w(px(16.))
                                .h(px(38.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(!same, |d| {
                                    d.child(render_agent_mark(
                                        msg.from.as_ref(),
                                        from_avatar,
                                        px(16.),
                                        from_col,
                                        msg.typing && !is_frozen,
                                        anim_ms,
                                        look.dark,
                                    ))
                                }),
                        )
                        .child(div().flex_1().min_w_0().child(bubble))
                };

                rows.push(msg_row.into_any_element());

                if is_selected && let Some(details) = &msg.details {
                    rows.push(render_details_card(details, &look, &tnum_medium));
                }
            }

            let fade_solid = look.card;
            let fade_clear = Hsla {
                a: 0.0,
                ..fade_solid
            };
            let fade_solid_bot = fade_solid;
            let fade_clear_bot = fade_clear;

            let mut scroller = div()
                .id(ElementId::from((self.id.clone(), "scroll")))
                .w_full()
                .overflow_y_scroll()
                .px(px(12.))
                .py(px(12.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .children(rows);

            if self.on_send.is_some() {
                scroller = scroller.h(self.max_height);
            } else {
                scroller = scroller.max_h(self.max_height);
            }

            div()
                .relative()
                .w_full()
                .child(scroller)
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(24.))
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |b: Bounds<Pixels>, (), window, _| {
                                    window.paint_quad(quad(
                                        b,
                                        Corners::default(),
                                        linear_gradient(
                                            180.,
                                            linear_color_stop(fade_solid, 0.),
                                            linear_color_stop(fade_clear, 1.),
                                        ),
                                        Edges::all(px(0.)),
                                        Hsla::transparent_black(),
                                        BorderStyle::Solid,
                                    ));
                                },
                            )
                            .size_full(),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(px(24.))
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |b: Bounds<Pixels>, (), window, _| {
                                    window.paint_quad(quad(
                                        b,
                                        Corners::default(),
                                        linear_gradient(
                                            180.,
                                            linear_color_stop(fade_clear_bot, 0.),
                                            linear_color_stop(fade_solid_bot, 1.),
                                        ),
                                        Edges::all(px(0.)),
                                        Hsla::transparent_black(),
                                        BorderStyle::Solid,
                                    ));
                                },
                            )
                            .size_full(),
                        ),
                )
                .into_any_element()
        };

        let panel = div()
            .w_full()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.shadow.clone())
            .overflow_hidden()
            .child(stream_body);

        // --- 3. Optional Composer ---
        let composer_el = self.on_send.as_ref().map(|on_send| {
            render_composer(
                &self,
                on_send,
                &state_entity,
                &input_entity,
                &focus_handle,
                controlled_draft.as_ref(),
                &draft_value,
                &draft_to,
                reply_orig,
                mention_open,
                anim_ms,
                &look,
                &theme,
            )
        });

        // --- 4. Attachment Preview Dialog ---
        let preview_modal = preview_att.and_then(|(mid, att_idx)| {
            let msg = self.messages.iter().find(|m| m.id == mid)?;
            let att = msg.attachments.get(att_idx)?;
            Some(render_preview_modal(
                &self,
                msg,
                att,
                &state_entity,
                &focus_handle,
                anim_ms,
                &look,
                &theme,
                &tnum_font,
            ))
        });

        let st_key = state_entity;
        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label("Collaboration stream")
            .test_support()
            .track_focus(&focus_handle)
            .relative()
            .w_full()
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(look.ink)
            .flex()
            .flex_col()
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    st_key.update(cx, |s, cx| {
                        if s.preview_attachment.is_some() {
                            s.preview_attachment = None;
                            cx.notify();
                            cx.stop_propagation();
                        } else if s.mention_open {
                            s.mention_open = false;
                            cx.notify();
                            cx.stop_propagation();
                        } else if s.reply_to.is_some() {
                            s.reply_to = None;
                            cx.notify();
                            cx.stop_propagation();
                        } else if s.selected.is_some() {
                            s.selected = None;
                            cx.notify();
                            cx.stop_propagation();
                        }
                    });
                }
            });

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(top_bar)
            .child(panel)
            .when_some(composer_el, |d, c| d.child(c))
            .when_some(preview_modal, |d, m| d.child(m))
            .into_any_element()
    }
}

fn render_recipient_chip(
    this: &CollaborationStream,
    to: &[SharedString],
    anim_ms: f32,
    look: &Look,
) -> AnyElement {
    let mut chip = div()
        .self_start()
        .py(px(4.))
        .pl(px(8.))
        .pr(px(10.))
        .rounded(px(8.))
        .bg(look.well)
        .flex()
        .items_center()
        .gap(px(5.))
        .child(div().text_size(px(11.5)).text_color(look.muted).child("to"));

    if to.iter().any(|t| t.as_ref() == "all") {
        chip = chip.child(
            div()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .child("Everyone"),
        );
    } else {
        let show_n = if to.len() > 3 { 2 } else { to.len() };
        let extra = to.len().saturating_sub(show_n);
        for tid in &to[..show_n] {
            let name = this.resolve_agent_name(tid.as_ref());
            let col = this.resolve_agent_color(tid.as_ref(), look);
            let av = this.resolve_agent_avatar(tid.as_ref());
            chip = chip
                .child(render_agent_mark(
                    tid.as_ref(),
                    av,
                    px(12.),
                    col,
                    false,
                    anim_ms,
                    look.dark,
                ))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(name),
                );
        }
        if extra > 0 {
            chip = chip.child(
                div()
                    .text_size(px(11.5))
                    .text_color(look.muted)
                    .child(format!("+{extra}")),
            );
        }
    }

    chip.into_any_element()
}

fn render_message_text(
    text: &SharedString,
    logos: &[(SharedString, StreamBrandLogo)],
    look: &Look,
) -> AnyElement {
    let segs = split_text_with_logos(text.as_ref(), logos);
    let has_logo = segs.iter().any(|s| matches!(s, TextSegment::Logo { .. }));
    if !has_logo {
        return div()
            .w_full()
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(look.text)
            .child(text.clone())
            .into_any_element();
    }

    let mut wrap = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(4.))
        .gap_y(px(2.))
        .text_size(px(13.5))
        .line_height(px(20.))
        .text_color(look.text);

    for seg in segs {
        match seg {
            TextSegment::Text(t) => {
                for word in t.split_whitespace() {
                    wrap = wrap.child(div().child(word.to_owned()));
                }
            }
            TextSegment::Logo { name, brand } => {
                wrap = wrap.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            div()
                                .flex_none()
                                .size(px(16.))
                                .rounded(px(4.))
                                .bg(if look.dark {
                                    look.card
                                } else {
                                    crate::paint::hex(0xffffff)
                                })
                                .shadow(look.shadow.clone())
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(img(brand_logo_image(brand, look.dark)).size(px(10.))),
                        )
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(name),
                        ),
                );
            }
        }
    }

    wrap.into_any_element()
}

fn render_details_card(
    details: &StreamDetails,
    look: &Look,
    tnum_medium: &gpui_kit::Font,
) -> AnyElement {
    let facts_el = (!details.facts.is_empty()).then(|| {
        let mut row = div()
            .w_full()
            .flex()
            .flex_wrap()
            .gap_x(px(20.))
            .gap_y(px(6.));
        for fact in &details.facts {
            row = row.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .line_height(px(13.))
                            .text_color(look.muted)
                            .child(fact.label.to_uppercase()),
                    )
                    .child(
                        div()
                            .font(tnum_medium.clone())
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .text_color(look.ink)
                            .child(fact.value.clone()),
                    ),
            );
        }
        row
    });

    let has_facts = !details.facts.is_empty();
    let items_el = (!details.items.is_empty()).then(|| {
        let mut list = div()
            .w_full()
            .when(has_facts, |d| {
                d.pt(px(8.)).border_t_1().border_color(look.line)
            })
            .flex()
            .flex_col()
            .gap(px(2.));
        for item in &details.items {
            let icon_inner: AnyElement = match &item.icon {
                Some(StreamIcon::Brand(brand)) => img(brand_logo_image(*brand, look.dark))
                    .size(px(12.))
                    .into_any_element(),
                Some(StreamIcon::Svg(path)) => svg()
                    .path(path.clone())
                    .size(px(12.))
                    .text_color(look.ink)
                    .into_any_element(),
                None => status_dot_el(px(6.), look.pixel),
            };

            list = list.child(
                div()
                    .w_full()
                    .h(px(26.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(20.))
                            .rounded(px(5.))
                            .bg(look.well)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon_inner),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .text_color(look.ink)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(item.label.clone()),
                    )
                    .when_some(item.detail.clone(), |d, det| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .whitespace_nowrap()
                                .child(det),
                        )
                    }),
            );
        }
        list
    });

    div()
        .ml(px(34.))
        .mt(px(4.))
        .mb(px(4.))
        .max_w(BUBBLE_MAX_W)
        .pt(px(10.))
        .px(px(12.))
        .pb(px(12.))
        .rounded(px(12.))
        .bg(look.card)
        .shadow(look.pop.clone())
        .flex()
        .flex_col()
        .gap(px(10.))
        .when_some(facts_el, |d, f| d.child(f))
        .when_some(items_el, |d, it| d.child(it))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_composer(
    this: &CollaborationStream,
    on_send: &SendHandler,
    state_entity: &Entity<StreamState>,
    input_entity: &Entity<TextareaState>,
    focus_handle: &FocusHandle,
    controlled_draft: Option<&SharedString>,
    draft_value: &SharedString,
    draft_to: &[SharedString],
    reply_orig: Option<&StreamMessage>,
    mention_open: bool,
    anim_ms: f32,
    look: &Look,
    theme: &RiffTheme,
) -> AnyElement {
    let can_send = !draft_value.trim().is_empty();
    let reply_author_id = reply_orig.map(|m| m.from.clone());

    let reply_bar = reply_orig.map(|orig| {
        let orig_name = this.resolve_agent_name(orig.from.as_ref());
        let st_cancel = state_entity.clone();
        let fh_cancel = focus_handle.clone();
        let hover_bg = look.fill;

        div()
            .w_full()
            .py(px(5.))
            .pl(px(8.))
            .pr(px(6.))
            .rounded(px(8.))
            .bg(look.well)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(format!("Replying to {orig_name}")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .text_color(look.muted)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(orig.text.clone()),
                    ),
            )
            .child(
                div()
                    .id(ElementId::from((this.id.clone(), "cancel-reply")))
                    .role(Role::Button)
                    .aria_label("Cancel reply")
                    .test_support()
                    .flex_none()
                    .size(px(20.))
                    .rounded(px(5.))
                    .hover(move |s| s.bg(hover_bg))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        fh_cancel.focus(window, cx);
                        st_cancel.update(cx, |s, cx| {
                            s.reply_to = None;
                            cx.notify();
                        });
                    })
                    .child(icon_x(look.muted)),
            )
    });

    // Mention popup list
    let mention_menu = (mention_open && !this.agents.is_empty()).then(|| {
        let mut list = div()
            .id(ElementId::from((this.id.clone(), "mention-menu")))
            .role(Role::List)
            .aria_label("Mention an agent")
            .test_support()
            .w_full()
            .max_w(px(300.))
            .p(px(4.))
            .rounded(px(12.))
            .bg(look.card)
            .shadow(look.pop.clone())
            .flex()
            .flex_col()
            .gap(px(2.));

        for ag in &this.agents {
            let col = this.resolve_agent_color(ag.id.as_ref(), look);
            let st_m = state_entity.clone();
            let fh_m = focus_handle.clone();
            let aid_m = ag.id.clone();
            let row_hover = look.well;

            list = list.child(
                div()
                    .id(ElementId::from((
                        this.id.clone(),
                        format!("mention-{}", ag.id),
                    )))
                    .role(Role::ListItem)
                    .aria_label(format!("Mention {}", ag.name))
                    .test_support()
                    .w_full()
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(px(8.))
                    .hover(move |s| s.bg(row_hover))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        fh_m.focus(window, cx);
                        st_m.update(cx, |s, cx| {
                            if !s.draft_to.contains(&aid_m) {
                                s.draft_to.push(aid_m.clone());
                            }
                            if s.draft.ends_with('@') {
                                let trimmed: SharedString =
                                    s.draft.trim_end_matches('@').to_owned().into();
                                s.draft = trimmed.clone();
                                s.set_input_value(trimmed, window, cx);
                            }
                            s.mention_open = false;
                            cx.notify();
                        });
                    })
                    .child(render_agent_mark(
                        ag.id.as_ref(),
                        ag.avatar.as_ref(),
                        px(14.),
                        col,
                        false,
                        anim_ms,
                        look.dark,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(ag.name.clone()),
                    )
                    .when_some(ag.model.clone(), |d, model| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(model),
                        )
                    }),
            );
        }

        deferred(
            div()
                .absolute()
                .bottom_full()
                .left_0()
                .mb(px(6.))
                .occlude()
                .child(list),
        )
        .with_priority(10)
    });

    // Recipient indicator
    let target_ids: Vec<SharedString> = if !draft_to.is_empty() {
        draft_to.to_vec()
    } else if let Some(author) = &reply_author_id {
        vec![author.clone()]
    } else {
        Vec::new()
    };

    let mut recipient_row = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(12.))
        .text_color(look.muted);

    if target_ids.is_empty() {
        recipient_row = recipient_row.child("to everyone");
    } else {
        recipient_row = recipient_row.child("to");
        for tid in &target_ids {
            let name = this.resolve_agent_name(tid.as_ref());
            let col = this.resolve_agent_color(tid.as_ref(), look);
            let av = this.resolve_agent_avatar(tid.as_ref());
            recipient_row = recipient_row
                .child(render_agent_mark(
                    tid.as_ref(),
                    av,
                    px(12.),
                    col,
                    false,
                    anim_ms,
                    look.dark,
                ))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(name),
                );
        }
    }

    let st_key = state_entity.clone();
    let cb_key = on_send.clone();
    let ctrl_key = controlled_draft.cloned();
    let ra_key = reply_author_id.clone();

    let st_send = state_entity.clone();
    let fh_send = focus_handle.clone();
    let cb_send = on_send.clone();
    let ctrl_send = controlled_draft.cloned();
    let ra_send = reply_author_id;

    let st_at = state_entity.clone();
    let fh_at = focus_handle.clone();
    let at_hover = look.bubble_hover;

    div()
        .relative()
        .w_full()
        .pt(px(4.))
        .when_some(mention_menu, |d, m| d.child(m))
        .child(
            div()
                .w_full()
                .pt(px(12.))
                .px(px(10.))
                .pb(px(10.))
                .rounded(px(16.))
                .bg(look.card)
                .shadow(look.shadow.clone())
                .flex()
                .flex_col()
                .gap(px(8.))
                .when_some(reply_bar, |d, bar| d.child(bar))
                .child(
                    div()
                        .w_full()
                        .min_h(px(40.))
                        .px(px(2.))
                        .font_family(theme.font_family.clone())
                        .text_size(px(13.5))
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            if ev.keystroke.key == "enter"
                                && !ev.keystroke.modifiers.shift
                                && let Some(draft) = st_key.update(cx, |s, cx| {
                                    s.submit_draft(ctrl_key.as_ref(), ra_key.as_ref(), window, cx)
                                })
                            {
                                cb_key(&draft, window, cx);
                                cx.stop_propagation();
                            }
                        })
                        .child(Textarea::new(input_entity)),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .id(ElementId::from((this.id.clone(), "mention-btn")))
                                .role(Role::Button)
                                .aria_label("Mention agent")
                                .test_support()
                                .flex_none()
                                .size(px(28.))
                                .rounded_full()
                                .bg(look.fill)
                                .hover(move |s| s.bg(at_hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(move |_, window, cx| {
                                    fh_at.focus(window, cx);
                                    st_at.update(cx, |s, cx| {
                                        s.mention_open = !s.mention_open;
                                        cx.notify();
                                    });
                                })
                                .child("@"),
                        )
                        .child(recipient_row)
                        .child(
                            div()
                                .id(ElementId::from((this.id.clone(), "send-btn")))
                                .role(Role::Button)
                                .aria_label("Send message")
                                .test_support()
                                .flex_none()
                                .size(px(28.))
                                .rounded_full()
                                .bg(if can_send { look.solid } else { look.fill })
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(can_send, |d| d.cursor(CursorStyle::PointingHand))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(move |_, window, cx| {
                                    fh_send.focus(window, cx);
                                    if !can_send {
                                        return;
                                    }
                                    if let Some(draft) = st_send.update(cx, |s, cx| {
                                        s.submit_draft(
                                            ctrl_send.as_ref(),
                                            ra_send.as_ref(),
                                            window,
                                            cx,
                                        )
                                    }) {
                                        cb_send(&draft, window, cx);
                                    }
                                })
                                .child(icon_arrow_up(if can_send {
                                    look.on_solid
                                } else {
                                    look.faint
                                })),
                        ),
                ),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_preview_modal(
    this: &CollaborationStream,
    msg: &StreamMessage,
    att: &StreamAttachment,
    state_entity: &Entity<StreamState>,
    focus_handle: &FocusHandle,
    anim_ms: f32,
    look: &Look,
    theme: &RiffTheme,
    tnum_font: &gpui_kit::Font,
) -> AnyElement {
    let kind = att.resolved_kind();
    let sender_name = this.resolve_agent_name(msg.from.as_ref());
    let sender_col = this.resolve_agent_color(msg.from.as_ref(), look);
    let sender_av = this.resolve_agent_avatar(msg.from.as_ref());

    let mut sub_parts = vec![sender_name.to_string()];
    if let Some(at) = &msg.at {
        sub_parts.push(at.to_string());
    }
    if let Some(meta) = &att.meta {
        sub_parts.push(meta.to_string());
    }
    let sub_text = sub_parts.join(" \u{00b7} ");

    let st_close = state_entity.clone();
    let fh_close = focus_handle.clone();
    let st_scrim = state_entity.clone();
    let close_hover = look.well;

    let body_el = render_preview_body(att, kind, look, theme, tnum_font);

    div()
        .id(ElementId::from((this.id.clone(), "preview-scrim")))
        .absolute()
        .inset_0()
        .occlude()
        .bg(look.scrim)
        .p(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            st_scrim.update(cx, |s, cx| {
                s.preview_attachment = None;
                cx.notify();
            });
        })
        .child(
            div()
                .id(ElementId::from((this.id.clone(), "preview-dialog")))
                .role(Role::Dialog)
                .aria_label(att.label.clone())
                .test_support()
                .w_full()
                .max_w(px(560.))
                .max_h(px(440.))
                .rounded(px(14.))
                .bg(look.card)
                .shadow(look.pop.clone())
                .overflow_hidden()
                .flex()
                .flex_col()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .w_full()
                        .px(px(14.))
                        .py(px(12.))
                        .border_b_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex_none()
                                .size(px(28.))
                                .rounded(px(7.))
                                .bg(look.well)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(render_attachment_icon(kind, px(14.), look.ink)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .line_height(px(18.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(att.label.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .child(render_agent_mark(
                                            msg.from.as_ref(),
                                            sender_av,
                                            px(12.),
                                            sender_col,
                                            false,
                                            anim_ms,
                                            look.dark,
                                        ))
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .line_height(px(16.))
                                                .text_color(look.muted)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .child(sub_text),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id(ElementId::from((this.id.clone(), "preview-close")))
                                .role(Role::Button)
                                .aria_label("Close preview")
                                .test_support()
                                .flex_none()
                                .size(px(26.))
                                .rounded(px(7.))
                                .hover(move |s| s.bg(close_hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(move |_, window, cx| {
                                    fh_close.focus(window, cx);
                                    st_close.update(cx, |s, cx| {
                                        s.preview_attachment = None;
                                        cx.notify();
                                    });
                                })
                                .child(icon_x(look.muted)),
                        ),
                )
                .child(
                    div()
                        .id(ElementId::from((this.id.clone(), "preview-body")))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(px(14.))
                        .child(body_el),
                ),
        )
        .into_any_element()
}

fn render_preview_body(
    att: &StreamAttachment,
    kind: StreamAttachmentKind,
    look: &Look,
    theme: &RiffTheme,
    tnum_font: &gpui_kit::Font,
) -> AnyElement {
    let Some(content) = att.preview.as_deref().filter(|s| !s.trim().is_empty()) else {
        return div()
            .py(px(20.))
            .text_size(px(12.5))
            .text_color(look.muted)
            .child("No preview available")
            .into_any_element();
    };

    if kind == StreamAttachmentKind::Table {
        let lines: Vec<&str> = content.lines().filter(|l| !l.trim().is_empty()).collect();
        let delim = if lines.first().is_some_and(|l| l.contains('\t')) {
            '\t'
        } else {
            ','
        };
        let mut tbl = div()
            .w_full()
            .rounded(px(8.))
            .border_1()
            .border_color(look.line)
            .overflow_hidden()
            .flex()
            .flex_col();

        for (r_idx, line) in lines.iter().enumerate() {
            let cells: Vec<&str> = line.split(delim).map(str::trim).collect();
            let is_head = r_idx == 0;
            let mut row = div()
                .w_full()
                .px(px(10.))
                .py(px(6.))
                .when(is_head, |d| d.bg(look.well))
                .when(!is_head, |d| d.border_t_1().border_color(look.line))
                .flex()
                .items_center()
                .gap(px(8.));

            for cell in cells {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font(tnum_font.clone())
                        .text_size(if is_head { px(11.5) } else { px(12.) })
                        .when(is_head, |d| d.font_weight(FontWeight::MEDIUM))
                        .text_color(if is_head { look.muted } else { look.ink })
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(cell.to_owned()),
                );
            }
            tbl = tbl.child(row);
        }
        return tbl.into_any_element();
    }

    if kind == StreamAttachmentKind::Folder {
        let mut tree = div().w_full().flex().flex_col().gap(px(4.));
        for line in content.lines() {
            let indent = line.chars().take_while(|c| *c == ' ').count();
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let is_dir = trimmed.ends_with('/');
            tree = tree.child(
                div()
                    .w_full()
                    .pl(px((indent as f32) * 6.0))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(render_attachment_icon(
                        if is_dir {
                            StreamAttachmentKind::Folder
                        } else {
                            StreamAttachmentKind::File
                        },
                        px(12.),
                        look.muted,
                    ))
                    .child(
                        div()
                            .font_family(theme.font_mono.clone())
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(look.ink)
                            .child(trimmed.to_owned()),
                    ),
            );
        }
        return tree.into_any_element();
    }

    let lower = att.label.to_ascii_lowercase();
    let is_md = lower.ends_with(".md")
        || lower.ends_with(".markdown")
        || content.trim_start().starts_with("# ");
    if is_md {
        let mut doc = div().w_full().flex().flex_col().gap(px(6.));
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(h) = trimmed.strip_prefix("### ") {
                doc = doc.child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .child(h.to_owned()),
                );
            } else if let Some(h) = trimmed.strip_prefix("## ") {
                doc = doc.child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .child(h.to_owned()),
                );
            } else if let Some(h) = trimmed.strip_prefix("# ") {
                doc = doc.child(
                    div()
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .child(h.to_owned()),
                );
            } else if let Some(b) = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
            {
                doc = doc.child(
                    div()
                        .pl(px(6.))
                        .flex()
                        .items_start()
                        .gap(px(6.))
                        .child(div().mt(px(7.)).child(status_dot_el(px(4.), look.muted)))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(13.))
                                .line_height(px(19.))
                                .text_color(look.text)
                                .child(b.to_owned()),
                        ),
                );
            } else {
                doc = doc.child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(19.))
                        .text_color(look.text)
                        .child(trimmed.to_owned()),
                );
            }
        }
        return doc.into_any_element();
    }

    let is_code = kind == StreamAttachmentKind::Tool
        || [
            ".rs", ".ts", ".tsx", ".js", ".jsx", ".py", ".json", ".sql", ".css", ".sh", ".toml",
            ".yaml", ".yml",
        ]
        .iter()
        .any(|ext| lower.ends_with(ext));

    if is_code {
        return div()
            .w_full()
            .p(px(10.))
            .rounded(px(8.))
            .bg(look.bubble)
            .font_family(theme.font_mono.clone())
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(look.ink)
            .child(content.to_owned())
            .into_any_element();
    }

    div()
        .w_full()
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(look.text)
        .child(content.to_owned())
        .into_any_element()
}

fn render_agent_mark(
    id: &str,
    avatar: Option<&StreamIcon>,
    sz: Pixels,
    color: Hsla,
    busy: bool,
    anim_ms: f32,
    dark: bool,
) -> AnyElement {
    if let Some(av) = avatar {
        return match av {
            StreamIcon::Brand(brand) => img(brand_logo_image(*brand, dark))
                .size(sz)
                .into_any_element(),
            StreamIcon::Svg(path) => svg()
                .path(path.clone())
                .size(sz)
                .text_color(color)
                .into_any_element(),
        };
    }

    let grid = pixel_mark(id);
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let scale = f32::from(b.size.width) / 16.0;
            let sq = 3.0 * scale;
            let gap = 1.5 * scale;
            let rad = 0.75 * scale;
            let total = 3.0 * sq + 2.0 * gap;
            let ox = f32::from(b.origin.x) + (f32::from(b.size.width) - total) * 0.5;
            let oy = f32::from(b.origin.y) + (f32::from(b.size.height) - total) * 0.5;

            for (i, &on) in grid.iter().enumerate() {
                if !on {
                    continue;
                }
                let r = i / 3;
                let c = i % 3;
                let alpha_scale = if busy {
                    let phase = ((anim_ms - PIXEL_DELAYS_MS[i] + PIXEL_PERIOD_MS)
                        % PIXEL_PERIOD_MS)
                        / PIXEL_PERIOD_MS;
                    let half = if phase < 0.5 {
                        phase * 2.0
                    } else {
                        (1.0 - phase) * 2.0
                    };
                    0.35 + 0.65 * Easing::EaseInOut.sample(half)
                } else {
                    1.0
                };
                let x = ox + (c as f32) * (sq + gap);
                let y = oy + (r as f32) * (sq + gap);
                window.paint_quad(quad(
                    Bounds::new(point(px(x), px(y)), size(px(sq), px(sq))),
                    Corners::all(px(rad)),
                    color.opacity(alpha_scale),
                    Edges::all(px(0.)),
                    Hsla::transparent_black(),
                    BorderStyle::Solid,
                ));
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn shimmer_writing_el(
    font_family: SharedString,
    color: Hsla,
    shine: Hsla,
    sweep_frac: Option<f32>,
    window: &mut Window,
) -> AnyElement {
    let text: SharedString = "Writing\u{2026}".into();
    let Some(u) = sweep_frac else {
        return div()
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(color)
            .child(text)
            .into_any_element();
    };

    let f = font(font_family);
    let font_size = px(13.5);
    let line_height = px(20.);
    let run = TextRun {
        len: text.len(),
        font: f,
        color,
        ..Default::default()
    };
    let line: Arc<ShapedLine> = Arc::new(window.text_system().shape_line(
        text,
        font_size,
        &[run],
        None,
    ));

    div()
        .w_full()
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

                    paint_glyphs(color, window);

                    let w = line.width.min(bounds.size.width);
                    let center = bounds.left() + w * (-0.4 + 1.8 * u);
                    let half_w = w * 0.36;
                    const LAYERS: usize = 8;
                    for layer in 0..LAYERS {
                        let reached = |k: usize| shine.a * k as f32 / LAYERS as f32;
                        let alpha =
                            1.0 - (1.0 - reached(layer + 1)) / (1.0 - reached(layer)).max(1e-6);
                        let col = Hsla { a: alpha, ..shine };
                        let hw = half_w * (1.0 - layer as f32 / LAYERS as f32);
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

fn status_dot_el(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            paint_circle(b.center(), b.size.width * 0.5, color, window);
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn render_attachment_icon(kind: StreamAttachmentKind, sz: Pixels, color: Hsla) -> AnyElement {
    match kind {
        StreamAttachmentKind::File => icon_file(sz, color),
        StreamAttachmentKind::Folder => icon_folder(sz, color),
        StreamAttachmentKind::Table => icon_table(sz, color),
        StreamAttachmentKind::Tool => icon_tool(sz, color),
        StreamAttachmentKind::Link => icon_link(sz, color),
    }
}

fn icon_file(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.25 / 12.0);
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(3.0, 2.0));
            pb.line_to(p(7.3, 2.0));
            pb.line_to(p(9.5, 4.2));
            pb.line_to(p(9.5, 10.2));
            pb.line_to(p(3.0, 10.2));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_folder(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.25 / 12.0);
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(1.8, 3.0));
            pb.line_to(p(5.0, 3.0));
            pb.line_to(p(6.1, 4.3));
            pb.line_to(p(10.2, 4.3));
            pb.line_to(p(10.2, 9.6));
            pb.line_to(p(1.8, 9.6));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_table(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.2 / 12.0);
            let mut box_p = PathBuilder::stroke(sw);
            box_p.move_to(p(2.0, 2.4));
            box_p.line_to(p(10.0, 2.4));
            box_p.line_to(p(10.0, 9.6));
            box_p.line_to(p(2.0, 9.6));
            box_p.close();
            if let Ok(path) = box_p.build() {
                window.paint_path(path, color);
            }
            let mut h1 = PathBuilder::stroke(sw);
            h1.move_to(p(2.0, 5.2));
            h1.line_to(p(10.0, 5.2));
            if let Ok(path) = h1.build() {
                window.paint_path(path, color);
            }
            let mut v1 = PathBuilder::stroke(sw);
            v1.move_to(p(5.3, 2.4));
            v1.line_to(p(5.3, 9.6));
            if let Ok(path) = v1.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_tool(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.3 / 12.0);
            let mut chev = PathBuilder::stroke(sw);
            chev.move_to(p(2.4, 3.6));
            chev.line_to(p(5.2, 6.0));
            chev.line_to(p(2.4, 8.4));
            if let Ok(path) = chev.build() {
                window.paint_path(path, color);
            }
            let mut bar = PathBuilder::stroke(sw);
            bar.move_to(p(6.4, 8.4));
            bar.line_to(p(9.8, 8.4));
            if let Ok(path) = bar.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_link(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.25 / 12.0);
            let mut mid = PathBuilder::stroke(sw);
            mid.move_to(p(4.7, 7.3));
            mid.line_to(p(7.3, 4.7));
            if let Ok(path) = mid.build() {
                window.paint_path(path, color);
            }
            let mut a = PathBuilder::stroke(sw);
            a.move_to(p(6.2, 8.3));
            a.line_to(p(4.6, 9.8));
            a.line_to(p(2.2, 7.4));
            a.line_to(p(3.7, 5.8));
            if let Ok(path) = a.build() {
                window.paint_path(path, color);
            }
            let mut c = PathBuilder::stroke(sw);
            c.move_to(p(5.8, 3.7));
            c.line_to(p(7.4, 2.2));
            c.line_to(p(9.8, 4.6));
            c.line_to(p(8.3, 6.2));
            if let Ok(path) = c.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_x(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.5 / 12.0);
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
            stem.move_to(p(7.0, 11.0));
            stem.line_to(p(7.0, 3.4));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(3.8, 6.5));
            head.line_to(p(7.0, 3.2));
            head.line_to(p(10.2, 6.5));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}
