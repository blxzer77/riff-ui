//! riff-uiux `AIAnswer`: streamed answer with source cards, inline citation chips
//! that preview their source, copy, regenerate, feedback with reasons, and related
//! follow-ups.

mod mascot;
mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Context, CursorStyle, ElementId, Entity, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder,
    Pixels, Point, RenderOnce, Role, ShapedLine, SharedString, StatefulInteractiveElement as _,
    Styled as _, Task, TestSupportExt as _, TextRun, Window, anchored, canvas, deferred, div, font,
    img, point, prelude::FluentBuilder as _, px,
};

use crate::theme::RiffTheme;

pub use mascot::SourceBrand;
use mascot::{MascotMode, brand_favicon_el, mascot_el};
use style::{
    ACTION_SIZE, CITE_HEIGHT, COMPACT_STATUS_BREAKPOINT, FAVICON_SIZE, FOOT_HEIGHT, GLYPH_SIZE,
    Look, MAX_WIDTH, NARROW_BREAKPOINT, STOP_HEIGHT,
};

const READ_BASE_MS: u64 = 700;
const READ_PER_SOURCE_MS: u64 = 90;
const WIDE_SOURCE_LIMIT: usize = 3;
const NARROW_SOURCE_LIMIT: usize = 2;
const SHIMMER_PERIOD_MS: f32 = 1600.;
const DEFAULT_SPEED_WPS: f32 = 38.;
const COPY_RESET_MS: u64 = 1800;

pub const DEFAULT_FEEDBACK_REASONS: [&str; 4] =
    ["Not accurate", "Wrong source", "Too long", "Out of date"];

/// Icon displayed in a source card's 16×16 favicon slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerSourceIcon {
    Brand(SourceBrand),
    Image(SharedString),
}

/// One source cited by [`AiAnswer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerSource {
    pub name: SharedString,
    pub title: SharedString,
    pub href: Option<SharedString>,
    pub icon: Option<AnswerSourceIcon>,
    pub snippet: Option<SharedString>,
}

impl AnswerSource {
    pub fn new(name: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            title: title.into(),
            href: None,
            icon: None,
            snippet: None,
        }
    }

    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    pub fn brand(mut self, brand: SourceBrand) -> Self {
        self.icon = Some(AnswerSourceIcon::Brand(brand));
        self
    }

    pub fn image_icon(mut self, src: impl Into<SharedString>) -> Self {
        self.icon = Some(AnswerSourceIcon::Image(src.into()));
        self
    }

    pub fn snippet(mut self, snippet: impl Into<SharedString>) -> Self {
        self.snippet = Some(snippet.into());
        self
    }

    pub(crate) fn display_domain(&self) -> String {
        if let Some(href) = &self.href {
            let stripped = href
                .strip_prefix("https://")
                .or_else(|| href.strip_prefix("http://"))
                .unwrap_or(href.as_ref());
            let stripped = stripped.strip_prefix("www.").unwrap_or(stripped);
            stripped
                .split('/')
                .next()
                .unwrap_or(self.name.as_ref())
                .to_owned()
        } else {
            self.name.to_string()
        }
    }
}

/// User feedback vote on [`AiAnswer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerFeedback {
    Up,
    Down,
}

/// Lifecycle phase of [`AiAnswer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiAnswerPhase {
    Reading,
    Writing,
    Done,
    Stopped,
}

/// Deterministic state overrides for stories and visual regression tests.
#[derive(Clone, Debug, Default)]
pub struct AiAnswerPin {
    pub phase: Option<AiAnswerPhase>,
    pub shown_tokens: Option<usize>,
    pub elapsed_secs: Option<f32>,
    pub copied: Option<bool>,
    pub feedback: Option<AnswerFeedback>,
    pub reason: Option<SharedString>,
    pub hover_sources: Vec<usize>,
    pub open_cite_ids: Vec<usize>,
    pub freeze: Option<Duration>,
}

pub type FollowUpHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type VoidHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
pub type FeedbackHandler =
    Rc<dyn Fn(AnswerFeedback, Option<&str>, &mut Window, &mut App) + 'static>;
pub type CopyHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Parsed token inside a paragraph or list item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Word { text: String, bold: bool },
    Cite { ids: Vec<usize> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Token {
    pub idx: usize,
    pub kind: TokenKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    Paragraph(Vec<Token>),
    List(Vec<Vec<Token>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ParsedAnswer {
    pub blocks: Vec<Block>,
    pub total: usize,
}

/// Parses blank-line paragraphs, `- ` / `* ` lists, `**bold**`, and `[1]` / `[1,3]` citations
/// identically to `i(answer, sources.length)` in `ai-answer.tsx`.
pub(crate) fn parse_answer(answer: &str, source_count: usize) -> ParsedAnswer {
    let mut counter = 0usize;
    let mut blocks = Vec::new();

    for raw_block in split_blank_lines(answer) {
        let lines: Vec<&str> = raw_block.lines().filter(|l| !l.trim().is_empty()).collect();
        if lines.is_empty() {
            continue;
        }
        let all_list = lines.iter().all(|l| strip_list_prefix(l).is_some());
        if all_list {
            let items = lines
                .into_iter()
                .map(|l| {
                    tokenize_inline(
                        strip_list_prefix(l).unwrap_or(l),
                        source_count,
                        &mut counter,
                    )
                })
                .collect();
            blocks.push(Block::List(items));
        } else {
            let joined = lines.join(" ");
            blocks.push(Block::Paragraph(tokenize_inline(
                &joined,
                source_count,
                &mut counter,
            )));
        }
    }

    ParsedAnswer {
        blocks,
        total: counter,
    }
}

fn split_blank_lines(s: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut cur = Vec::new();
    for line in s.split('\n') {
        if line.trim().is_empty() {
            if !cur.is_empty() {
                blocks.push(cur.join("\n"));
                cur.clear();
            }
        } else {
            cur.push(line);
        }
    }
    if !cur.is_empty() {
        blocks.push(cur.join("\n"));
    }
    blocks
}

fn strip_list_prefix(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix("- ") {
        Some(rest)
    } else {
        trimmed.strip_prefix("* ")
    }
}

fn tokenize_inline(input: &str, source_count: usize, counter: &mut usize) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let bytes = input.as_bytes();
    let mut pos = 0usize;

    while pos < bytes.len() {
        // Check for **bold**
        if bytes[pos..].starts_with(b"**")
            && let Some(end_rel) = find_bold_close(&input[pos + 2..])
        {
            let inner = &input[pos + 2..pos + 2 + end_rel];
            push_words(&mut out, inner, true, counter);
            pos += 2 + end_rel + 2;
            continue;
        }

        // Check for [1] or [1, 3]
        if bytes[pos] == b'['
            && let Some((ids, end_abs)) = parse_cite_bracket(input, pos, source_count)
        {
            if !ids.is_empty() {
                if let Some(Token {
                    kind: TokenKind::Cite { ids: prev },
                    ..
                }) = out.last_mut()
                {
                    for id in ids {
                        if !prev.contains(&id) {
                            prev.push(id);
                        }
                    }
                } else {
                    let idx = *counter;
                    *counter += 1;
                    out.push(Token {
                        idx,
                        kind: TokenKind::Cite { ids },
                    });
                }
            }
            pos = end_abs;
            continue;
        }

        // Plain segment until next potential `**` or `[`
        let start = pos;
        pos += next_char_len(input, pos);
        while pos < bytes.len() {
            if bytes[pos..].starts_with(b"**") && find_bold_close(&input[pos + 2..]).is_some() {
                break;
            }
            if bytes[pos] == b'[' && parse_cite_bracket(input, pos, source_count).is_some() {
                break;
            }
            pos += next_char_len(input, pos);
        }
        push_words(&mut out, &input[start..pos], false, counter);
    }

    out
}

fn next_char_len(s: &str, byte_idx: usize) -> usize {
    s[byte_idx..].chars().next().map_or(1, char::len_utf8)
}

fn find_bold_close(rest: &str) -> Option<usize> {
    // Match `**[^*]+**`
    let idx = rest.find("**")?;
    if idx == 0 || rest[..idx].contains('*') {
        return None;
    }
    Some(idx)
}

fn parse_cite_bracket(
    input: &str,
    start: usize,
    source_count: usize,
) -> Option<(Vec<usize>, usize)> {
    let rest = &input[start + 1..];
    let close = rest.find(']')?;
    let inner = &rest[..close];
    if inner.is_empty() {
        return None;
    }
    let mut ids = Vec::new();
    for part in inner.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n: usize = trimmed.parse().ok()?;
        if n >= 1 && n <= source_count {
            ids.push(n - 1);
        }
    }
    Some((ids, start + 1 + close + 1))
}

fn push_words(out: &mut Vec<Token>, slice: &str, bold: bool, counter: &mut usize) {
    // Equivalent to JS `slice.match(/\S+\s*|\s+/g)`
    let mut chars = slice.char_indices().peekable();
    while let Some(&(start, ch)) = chars.peek() {
        if ch.is_whitespace() {
            let mut end = slice.len();
            while let Some(&(i, c)) = chars.peek() {
                if !c.is_whitespace() {
                    end = i;
                    break;
                }
                chars.next();
            }
            let ws = &slice[start..end];
            if let Some(Token {
                kind: TokenKind::Word { text, .. },
                ..
            }) = out.last_mut()
            {
                text.push_str(ws);
            }
        } else {
            let mut end = slice.len();
            while let Some(&(_, c)) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                chars.next();
            }
            while let Some(&(i, c)) = chars.peek() {
                if !c.is_whitespace() {
                    end = i;
                    break;
                }
                chars.next();
            }
            let word = &slice[start..end];
            let idx = *counter;
            *counter += 1;
            out.push(Token {
                idx,
                kind: TokenKind::Word {
                    text: word.to_owned(),
                    bold,
                },
            });
        }
    }
}

/// Formats the plain-text clipboard payload matching `a(answer, sources)` in `ai-answer.tsx`.
pub fn format_copy_text(answer: &str, sources: &[AnswerSource]) -> String {
    let mut plain = String::with_capacity(answer.len());
    let bytes = answer.as_bytes();
    let mut pos = 0usize;

    while pos < bytes.len() {
        if bytes[pos..].starts_with(b"**")
            && let Some(end_rel) = find_bold_close(&answer[pos + 2..])
        {
            plain.push_str(&answer[pos + 2..pos + 2 + end_rel]);
            pos += 2 + end_rel + 2;
            continue;
        }
        // Collapse optional leading whitespace before `[1, 2]` into ` [1,2]`
        if bytes[pos] == b'['
            && let Some(end_abs) = match_raw_cite(answer, pos)
        {
            let trimmed_plain = plain.trim_end_matches([' ', '\t']);
            plain.truncate(trimmed_plain.len());
            let inner: String = answer[pos + 1..end_abs - 1]
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            plain.push_str(" [");
            plain.push_str(&inner);
            plain.push(']');
            pos = end_abs;
            continue;
        }
        let len = next_char_len(answer, pos);
        plain.push_str(&answer[pos..pos + len]);
        pos += len;
    }

    let trimmed = plain.trim();
    if sources.is_empty() {
        trimmed.to_owned()
    } else {
        let mut out = format!("{trimmed}\n\nSources:\n");
        for (i, s) in sources.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&format!("[{}] {}", i + 1, s.title));
            if let Some(href) = &s.href {
                out.push_str(&format!(" – {href}"));
            }
        }
        out
    }
}

fn match_raw_cite(input: &str, start: usize) -> Option<usize> {
    let rest = &input[start + 1..];
    let close = rest.find(']')?;
    let inner = &rest[..close];
    if inner.is_empty() {
        return None;
    }
    for part in inner.split(',') {
        let t = part.trim();
        if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    Some(start + 1 + close + 1)
}

pub(crate) fn format_elapsed(secs: f32) -> String {
    if secs < 60.0 {
        // Trim trailing `.0` for exact integers like `1.0` -> `1s`, keep `0.1s`
        let rounded = (secs * 10.0).round() / 10.0;
        if (rounded.fract()).abs() < 1e-4 {
            format!("{}s", rounded as u64)
        } else {
            format!("{rounded:.1}s")
        }
    } else {
        let total = secs.round() as u64;
        if total < 3600 {
            format!("{}m {:02}s", total / 60, total % 60)
        } else {
            format!("{}h {:02}m", total / 3600, (total % 3600) / 60)
        }
    }
}

#[derive(Clone, Debug)]
struct PopoverState {
    ids: Vec<usize>,
    anchor_bounds: Bounds<Pixels>,
}

struct AiAnswerState {
    last_answer: SharedString,
    phase: AiAnswerPhase,
    shown: usize,
    elapsed_secs: f32,
    started_at: Instant,
    copied: bool,
    feedback: Option<AnswerFeedback>,
    reason: Option<SharedString>,
    hover_sources: Option<Vec<usize>>,
    popover: Option<PopoverState>,
    hovered_follow: Option<usize>,
    hovered_action: Option<usize>,
    hovered_reason: Option<usize>,
    root_width: Cell<Pixels>,
    root_bounds: Cell<Bounds<Pixels>>,
    cite_bounds: Vec<(Vec<usize>, Bounds<Pixels>)>,
    _phase_task: Option<Task<()>>,
    _copy_task: Option<Task<()>>,
    _close_pop_task: Option<Task<()>>,
}

impl AiAnswerState {
    fn new(
        answer: SharedString,
        total_tokens: usize,
        source_count: usize,
        animate: bool,
        streaming: bool,
        speed: f32,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            last_answer: answer,
            phase: AiAnswerPhase::Reading,
            shown: 0,
            elapsed_secs: 0.1,
            started_at: Instant::now(),
            copied: false,
            feedback: None,
            reason: None,
            hover_sources: None,
            popover: None,
            hovered_follow: None,
            hovered_action: None,
            hovered_reason: None,
            root_width: Cell::new(MAX_WIDTH),
            root_bounds: Cell::new(Bounds::default()),
            cite_bounds: Vec::new(),
            _phase_task: None,
            _copy_task: None,
            _close_pop_task: None,
        };
        this.restart_stream(total_tokens, source_count, animate, streaming, speed, cx);
        this
    }

    fn restart_stream(
        &mut self,
        total_tokens: usize,
        source_count: usize,
        animate: bool,
        streaming: bool,
        speed: f32,
        cx: &mut Context<Self>,
    ) {
        self.started_at = Instant::now();
        self.copied = false;
        self.feedback = None;
        self.reason = None;
        self.popover = None;
        self._phase_task = None;

        if !animate {
            self.shown = total_tokens;
            self.elapsed_secs = 0.1;
            self.phase = if streaming {
                AiAnswerPhase::Writing
            } else {
                AiAnswerPhase::Done
            };
            return;
        }

        self.shown = 0;
        self.phase = AiAnswerPhase::Reading;
        let read_delay_ms = if source_count > 0 {
            READ_BASE_MS + (source_count.min(4) as u64) * READ_PER_SOURCE_MS
        } else {
            0
        };
        let wps = if speed.is_finite() && speed > 0.0 {
            speed
        } else {
            DEFAULT_SPEED_WPS
        };
        let step_ms = (1000.0 / wps).max(16.0) as u64;

        self._phase_task = Some(cx.spawn(async move |weak, cx| {
            if read_delay_ms > 0 {
                cx.background_executor()
                    .timer(Duration::from_millis(read_delay_ms))
                    .await;
            }
            let alive = weak
                .update(cx, |this, cx| {
                    if this.phase == AiAnswerPhase::Reading {
                        this.phase = AiAnswerPhase::Writing;
                        cx.notify();
                    }
                    this.phase == AiAnswerPhase::Writing
                })
                .unwrap_or(false);
            if !alive {
                return;
            }

            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(step_ms))
                    .await;
                let cont = weak
                    .update(cx, |this, cx| {
                        if this.phase != AiAnswerPhase::Writing {
                            return false;
                        }
                        if this.shown < total_tokens {
                            this.shown += 1;
                        }
                        if this.shown >= total_tokens && !streaming {
                            let secs =
                                (this.started_at.elapsed().as_secs_f32() * 10.0).round() / 10.0;
                            this.elapsed_secs = secs.max(0.1);
                            this.phase = AiAnswerPhase::Done;
                            cx.notify();
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !cont {
                    break;
                }
            }
        }));
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self._phase_task = None;
        let secs = (self.started_at.elapsed().as_secs_f32() * 10.0).round() / 10.0;
        self.elapsed_secs = secs.max(0.1);
        self.phase = AiAnswerPhase::Stopped;
        cx.notify();
    }

    fn trigger_copy(&mut self, cx: &mut Context<Self>) {
        self.copied = true;
        cx.notify();
        self._copy_task = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(COPY_RESET_MS))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.copied = false;
                cx.notify();
            });
        }));
    }

    fn toggle_feedback(
        &mut self,
        value: AnswerFeedback,
        cx: &mut Context<Self>,
    ) -> Option<AnswerFeedback> {
        let next = if self.feedback == Some(value) {
            None
        } else {
            Some(value)
        };
        self.feedback = next;
        self.reason = None;
        cx.notify();
        next
    }

    fn select_reason(&mut self, reason: SharedString, cx: &mut Context<Self>) {
        self.reason = Some(reason);
        cx.notify();
    }

    fn open_popover(
        &mut self,
        ids: Vec<usize>,
        anchor_bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self._close_pop_task = None;
        self.popover = Some(PopoverState { ids, anchor_bounds });
        cx.notify();
    }

    fn schedule_close_popover(&mut self, cx: &mut Context<Self>) {
        self._close_pop_task = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(140))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.popover = None;
                cx.notify();
            });
        }));
    }

    fn cancel_close_popover(&mut self) {
        self._close_pop_task = None;
    }

    fn toggle_popover(
        &mut self,
        ids: Vec<usize>,
        anchor_bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self._close_pop_task = None;
        if self.popover.as_ref().is_some_and(|p| p.ids == ids) {
            self.popover = None;
        } else {
            self.popover = Some(PopoverState { ids, anchor_bounds });
        }
        cx.notify();
    }
}

/// Streamed AI answer with source cards, citation chips + preview popover,
/// copy, regenerate, feedback with reasons, and related follow-ups.
#[derive(IntoElement)]
pub struct AiAnswer {
    id: ElementId,
    question: SharedString,
    sources: Vec<AnswerSource>,
    answer: SharedString,
    streaming: bool,
    animate: bool,
    speed: f32,
    follow_ups: Vec<SharedString>,
    feedback_reasons: Vec<SharedString>,
    framed: bool,
    width: Option<Pixels>,
    on_follow_up: Option<FollowUpHandler>,
    on_regenerate: Option<VoidHandler>,
    on_stop: Option<VoidHandler>,
    on_feedback: Option<FeedbackHandler>,
    on_copy: Option<CopyHandler>,
    pin: Option<AiAnswerPin>,
}

impl AiAnswer {
    pub fn new(
        id: impl Into<ElementId>,
        question: impl Into<SharedString>,
        sources: Vec<AnswerSource>,
        answer: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            question: question.into(),
            sources,
            answer: answer.into(),
            streaming: false,
            animate: true,
            speed: DEFAULT_SPEED_WPS,
            follow_ups: Vec::new(),
            feedback_reasons: DEFAULT_FEEDBACK_REASONS
                .iter()
                .map(|&s| SharedString::from(s))
                .collect(),
            framed: false,
            width: None,
            on_follow_up: None,
            on_regenerate: None,
            on_stop: None,
            on_feedback: None,
            on_copy: None,
            pin: None,
        }
    }

    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    pub fn animate(mut self, animate: bool) -> Self {
        self.animate = animate;
        self
    }

    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    pub fn follow_ups(mut self, items: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.follow_ups = items.into_iter().map(Into::into).collect();
        self
    }

    pub fn feedback_reasons(
        mut self,
        reasons: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.feedback_reasons = reasons.into_iter().map(Into::into).collect();
        self
    }

    pub fn framed(mut self, framed: bool) -> Self {
        self.framed = framed;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_follow_up(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_follow_up = Some(Rc::new(handler));
        self
    }

    pub fn on_regenerate(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_regenerate = Some(Rc::new(handler));
        self
    }

    pub fn on_stop(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(handler));
        self
    }

    pub fn on_feedback(
        mut self,
        handler: impl Fn(AnswerFeedback, Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_feedback = Some(Rc::new(handler));
        self
    }

    pub fn on_copy(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Rc::new(handler));
        self
    }

    pub fn pin(mut self, pin: AiAnswerPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for AiAnswer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let parsed = parse_answer(&self.answer, self.sources.len());
        let total_tokens = parsed.total;
        let source_count = self.sources.len();

        let state: Entity<AiAnswerState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                AiAnswerState::new(
                    self.answer.clone(),
                    total_tokens,
                    source_count,
                    self.animate,
                    self.streaming,
                    self.speed,
                    cx,
                )
            });

        // If `answer` replaced (not a prefix growth), restart streaming cleanly.
        let needs_restart = {
            let s = state.read(cx);
            !self.answer.starts_with(s.last_answer.as_ref())
        };
        if needs_restart {
            let answer_clone = self.answer.clone();
            state.update(cx, |s, cx| {
                s.last_answer = answer_clone;
                s.restart_stream(
                    total_tokens,
                    source_count,
                    self.animate,
                    self.streaming,
                    self.speed,
                    cx,
                );
            });
        } else {
            let needs_update_last = state.read(cx).last_answer != self.answer;
            if needs_update_last {
                let answer_clone = self.answer.clone();
                state.update(cx, |s, _| {
                    s.last_answer = answer_clone;
                    if !self.animate {
                        s.shown = total_tokens;
                        s.phase = if self.streaming {
                            AiAnswerPhase::Writing
                        } else {
                            AiAnswerPhase::Done
                        };
                    }
                });
            }
        }

        let snap = state.read(cx);
        let pin = self.pin.clone().unwrap_or_default();

        let phase = pin.phase.unwrap_or(snap.phase);
        let shown = pin.shown_tokens.unwrap_or(snap.shown);
        let elapsed_secs = pin.elapsed_secs.unwrap_or(snap.elapsed_secs);
        let copied = pin.copied.unwrap_or(snap.copied);
        let feedback = pin.feedback.or(snap.feedback);
        let reason = pin.reason.clone().or_else(|| snap.reason.clone());
        let hovered_follow = snap.hovered_follow;
        let hovered_action = snap.hovered_action;
        let hovered_reason = snap.hovered_reason;
        let measured_w = self.width.unwrap_or_else(|| snap.root_width.get());
        let root_bounds = snap.root_bounds.get();
        let active_popover = if !pin.open_cite_ids.is_empty() {
            let anchor = snap
                .cite_bounds
                .iter()
                .find(|(ids, _)| ids == &pin.open_cite_ids)
                .map(|(_, b)| *b)
                .unwrap_or(root_bounds);
            Some(PopoverState {
                ids: pin.open_cite_ids.clone(),
                anchor_bounds: anchor,
            })
        } else {
            snap.popover.clone()
        };

        let lit_set: BTreeSet<usize> = if let Some(pop) = &active_popover {
            pop.ids.iter().copied().collect()
        } else if !pin.hover_sources.is_empty() {
            pin.hover_sources.iter().copied().collect()
        } else if let Some(hover) = &snap.hover_sources {
            hover.iter().copied().collect()
        } else {
            BTreeSet::new()
        };

        let is_settled = matches!(phase, AiAnswerPhase::Done | AiAnswerPhase::Stopped);
        let is_narrow = measured_w <= NARROW_BREAKPOINT;
        let is_compact_status = measured_w <= COMPACT_STATUS_BREAKPOINT;
        let shown_source_limit = if is_narrow {
            NARROW_SOURCE_LIMIT
        } else {
            WIDE_SOURCE_LIMIT
        };

        // Request animation frames while animating (unless frozen for deterministic capture)
        let anim_elapsed_ms = if let Some(freeze) = pin.freeze {
            freeze.as_secs_f32() * 1000.0
        } else {
            let t = snap.started_at.elapsed().as_secs_f32() * 1000.0;
            if !is_settled {
                window.request_animation_frame();
            }
            t
        };

        let mascot_mode = match phase {
            AiAnswerPhase::Reading => MascotMode::Reading,
            AiAnswerPhase::Writing => MascotMode::Writing,
            AiAnswerPhase::Done | AiAnswerPhase::Stopped => MascotMode::Idle,
        };

        let label_text: SharedString = match phase {
            AiAnswerPhase::Reading => {
                let n = crate::paint::format_grouped(self.sources.len() as u64);
                let noun = if self.sources.len() == 1 {
                    "source"
                } else {
                    "sources"
                };
                format!("Reading {n} {noun}").into()
            }
            AiAnswerPhase::Writing => "Writing".into(),
            AiAnswerPhase::Done | AiAnswerPhase::Stopped => "Answer".into(),
        };

        let status_text: SharedString = if copied {
            "Copied".into()
        } else if feedback == Some(AnswerFeedback::Up) || reason.is_some() {
            "Thanks for the feedback".into()
        } else if feedback == Some(AnswerFeedback::Down) {
            "What went wrong?".into()
        } else if phase == AiAnswerPhase::Stopped {
            "Stopped".into()
        } else if is_compact_status {
            format_elapsed(elapsed_secs).into()
        } else {
            format!("Answered in {}", format_elapsed(elapsed_secs)).into()
        };

        let tnum_font = {
            let mut f = font(theme.font_family.clone());
            f.features = crate::paint::tabular_figures();
            f
        };

        // Question heading
        let question_el = (!self.question.is_empty()).then(|| {
            let q_size = if is_narrow { px(16.5) } else { px(18.) };
            div()
                .mb(px(16.))
                .text_size(q_size)
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(q_size * 1.35)
                .text_color(look.ink)
                .child(self.question.clone())
        });

        // Source cards row
        let sources_el = (!self.sources.is_empty()).then(|| {
            let visible_count = self.sources.len().min(shown_source_limit);
            let rest_count = self.sources.len().saturating_sub(shown_source_limit);
            let rest_lit = lit_set.iter().any(|&i| i >= shown_source_limit);

            let mut row = div().w_full().flex().items_stretch().gap(px(8.));

            for (idx, src) in self.sources.iter().take(visible_count).enumerate() {
                let is_lit = lit_set.contains(&idx);
                let st_hover = state.clone();
                let has_href = src.href.is_some();
                let chip_hover = look.chip_hover;

                let favicon = src.icon.as_ref().map(|ic| match ic {
                    AnswerSourceIcon::Brand(brand) => brand_favicon_el(*brand, look.favicon_ring),
                    AnswerSourceIcon::Image(uri) => div()
                        .flex_none()
                        .w(FAVICON_SIZE)
                        .h(FAVICON_SIZE)
                        .rounded(px(4.))
                        .overflow_hidden()
                        .child(img(uri.clone()).size_full())
                        .into_any_element(),
                });

                let site_row = div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .when_some(favicon, |d, f| d.child(f))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(src.name.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font(tnum_font.clone())
                            .text_size(px(11.))
                            .line_height(px(16.5))
                            .text_color(look.faint)
                            .child((idx + 1).to_string()),
                    );

                let card = div()
                    .id(ElementId::from((self.id.clone(), format!("src-{idx}"))))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .pt(px(10.))
                    .px(px(12.))
                    .pb(px(11.))
                    .rounded(look.source_radius)
                    .bg(look.chip)
                    .when(has_href, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .hover(move |s| s.bg(chip_hover))
                    })
                    .when(is_lit, |d| d.shadow(look.lit_shadow.clone()))
                    .on_hover(move |hovered, _, cx| {
                        st_hover.update(cx, |s, cx| {
                            s.hover_sources = if *hovered { Some(vec![idx]) } else { None };
                            cx.notify();
                        });
                    })
                    .child(site_row)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(17.5))
                            .text_color(look.ink)
                            .line_clamp(2)
                            .text_ellipsis()
                            .overflow_hidden()
                            .child(src.title.clone()),
                    );

                row = row.child(card);
            }

            if rest_count > 0 {
                let st_rest = state.clone();
                let total_sources = self.sources.len();
                let rest_tile = div()
                    .id(ElementId::from((self.id.clone(), "src-rest")))
                    .flex_none()
                    .min_w(px(52.))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap(px(6.))
                    .pt(px(10.))
                    .px(px(12.))
                    .pb(px(11.))
                    .rounded(look.source_radius)
                    .bg(look.chip)
                    .when(rest_lit, |d| d.shadow(look.lit_shadow.clone()))
                    .on_hover(move |hovered, _, cx| {
                        st_rest.update(cx, |s, cx| {
                            s.hover_sources = if *hovered {
                                Some((shown_source_limit..total_sources).collect())
                            } else {
                                None
                            };
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(17.5))
                            .text_color(look.ink)
                            .whitespace_nowrap()
                            .child(format!(
                                "+{}",
                                crate::paint::format_grouped(rest_count as u64)
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .child("more"),
                    );
                row = row.child(rest_tile);
            }

            row
        });

        // Mascot + label row
        let label_el = {
            let label_text_el: AnyElement = if is_settled {
                div()
                    .text_size(px(13.))
                    .line_height(px(19.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child(label_text.clone())
                    .into_any_element()
            } else {
                shimmer_text_el(
                    label_text.clone(),
                    px(13.),
                    px(19.5),
                    FontWeight::MEDIUM,
                    look.muted,
                    look.shine,
                    theme.font_family.clone(),
                    anim_elapsed_ms,
                )
            };

            div()
                .mt(px(20.))
                .mb(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(mascot_el(
                    look.dark,
                    look.blue,
                    mascot_mode,
                    anim_elapsed_ms,
                ))
                .child(label_text_el)
        };

        // Answer body (markdown blocks + inline citation chips + streaming caret)
        let answer_size = if is_narrow { px(14.5) } else { px(15.) };
        let answer_lh = answer_size * 1.65;
        let caret_alpha = {
            let phase_t = (anim_elapsed_ms % 1000.0) / 1000.0;
            let wave = (phase_t * std::f32::consts::TAU).cos(); // 1 -> -1 -> 1
            let pulse = (1.0 - wave) * 0.5; // 0 at 0%, 1 at 50%
            1.0 - 0.55 * pulse
        };
        let caret_scale = {
            let phase_t = (anim_elapsed_ms % 1000.0) / 1000.0;
            let wave = (phase_t * std::f32::consts::TAU).cos();
            let pulse = (1.0 - wave) * 0.5;
            1.0 - 0.4 * pulse
        };

        let mut answer_body = div().w_full().flex().flex_col();

        if phase == AiAnswerPhase::Writing && shown == 0 {
            answer_body =
                answer_body.child(div().h(answer_lh).flex().items_center().child(caret_dot_el(
                    look.ink,
                    caret_alpha,
                    caret_scale,
                )));
        } else if phase == AiAnswerPhase::Stopped && shown == 0 {
            answer_body = answer_body.child(
                div()
                    .text_size(answer_size)
                    .line_height(answer_lh)
                    .text_color(look.muted)
                    .child("Stopped before answering."),
            );
        }

        let visible_blocks: Vec<&Block> = parsed
            .blocks
            .iter()
            .filter(|b| block_first_idx(b) < shown)
            .collect();
        let last_block_i = visible_blocks.len().saturating_sub(1);

        for (b_idx, block) in visible_blocks.iter().enumerate() {
            let is_last_block = b_idx == last_block_i;
            let b_end = block_end_idx(block);
            let block_shown = shown.min(b_end);
            let show_caret = phase == AiAnswerPhase::Writing && shown <= b_end;

            match block {
                Block::Paragraph(tokens) => {
                    let row = render_inline_tokens(
                        &self.id,
                        b_idx,
                        0,
                        tokens,
                        block_shown,
                        show_caret,
                        &lit_set,
                        &self.sources,
                        &look,
                        answer_size,
                        answer_lh,
                        caret_alpha,
                        caret_scale,
                        state.clone(),
                    );
                    answer_body = answer_body.child(row.when(!is_last_block, |d| d.mb(px(12.))));
                }
                Block::List(items) => {
                    // In CSS, the last `<li>`'s 6px bottom margin collapses with `<ul>`'s
                    // 12px bottom margin to 12px total (not 18px).
                    let mut ul = div()
                        .w_full()
                        .pl(px(20.))
                        .flex()
                        .flex_col()
                        .when(!is_last_block, |d| d.mb(px(6.)));

                    for (li_idx, item_tokens) in items.iter().enumerate() {
                        if item_tokens.first().is_none_or(|t| t.idx >= block_shown) {
                            continue;
                        }
                        let item_end = item_tokens.last().map_or(0, |t| t.idx + 1);
                        let item_caret =
                            show_caret && shown <= item_end && shown > item_tokens[0].idx;
                        let tokens_el = render_inline_tokens(
                            &self.id,
                            b_idx,
                            li_idx + 1,
                            item_tokens,
                            block_shown,
                            item_caret,
                            &lit_set,
                            &self.sources,
                            &look,
                            answer_size,
                            answer_lh,
                            caret_alpha,
                            caret_scale,
                            state.clone(),
                        );

                        ul = ul.child(
                            div()
                                .relative()
                                .w_full()
                                .pl(px(2.))
                                .mb(px(6.))
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(-13.))
                                        .top(answer_lh * 0.5 - px(2.5))
                                        .w(px(5.))
                                        .h(px(5.))
                                        .rounded_full()
                                        .bg(look.faint),
                                )
                                .child(tokens_el),
                        );
                    }
                    answer_body = answer_body.child(ul);
                }
            }
        }

        // Related follow-ups
        let follow_ups_el =
            (phase == AiAnswerPhase::Done && !self.follow_ups.is_empty()).then(|| {
                let last_f = self.follow_ups.len().saturating_sub(1);
                let mut section = div()
                    .w_full()
                    .mt(px(20.))
                    .pt(px(14.))
                    .border_t_1()
                    .border_color(look.line)
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .pb(px(4.))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.faint)
                            .child("Related"),
                    );

                for (f_idx, q) in self.follow_ups.iter().enumerate() {
                    let is_last = f_idx == last_f;
                    let is_hov = hovered_follow == Some(f_idx);
                    let q_click = q.clone();
                    let on_follow = self.on_follow_up.clone();
                    let st_hov = state.clone();

                    let row = div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("follow-{f_idx}"),
                        )))
                        .role(Role::Button)
                        .aria_label(q.clone())
                        .test_support()
                        .w_full()
                        .min_h(px(40.))
                        .pt(px(8.))
                        .pb(if is_last { px(0.) } else { px(8.) })
                        .when(!is_last, |d| d.border_b_1().border_color(look.line))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_hov.update(cx, |s, cx| {
                                s.hovered_follow = if *h { Some(f_idx) } else { None };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if let Some(cb) = &on_follow {
                                cb(&q_click, window, cx);
                            }
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(14.))
                                .line_height(px(21.))
                                .text_color(look.ink)
                                .child(q.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .when(is_hov, |d| d.ml(px(3.)).mr(px(-3.)))
                                .child(glyph_el(
                                    Glyph::Arrow,
                                    if is_hov { look.ink } else { look.faint },
                                    false,
                                    1.7,
                                )),
                        );

                    section = section.child(row);
                }
                section
            });

        // Inner card content
        let inner = div()
            .w_full()
            .flex()
            .flex_col()
            .when(self.framed, |d| {
                if is_narrow {
                    d.pt(px(18.)).px(px(18.)).pb(px(16.))
                } else {
                    d.pt(px(22.)).px(px(24.)).pb(px(20.))
                }
            })
            .when(!self.framed, |d| d.py(px(4.)))
            .when_some(question_el, |d, q| d.child(q))
            .when_some(sources_el, |d, s| d.child(s))
            .child(label_el)
            .child(answer_body)
            .when_some(follow_ups_el, |d, f| d.child(f));

        let card = div()
            .w_full()
            .when(self.framed, |d| {
                d.rounded(look.card_radius)
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .overflow_hidden()
            })
            .when(!self.framed, |d| d.my(px(-4.)))
            .child(inner);

        // Footer bar (actions + status or Stop button)
        let foot = {
            let mut bar = div()
                .w_full()
                .h(FOOT_HEIGHT)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .when(self.framed, |d| d.pl(px(6.)).pr(px(8.)))
                .when(!self.framed, |d| d.mt(px(8.)));

            if is_settled {
                let st_copy = state.clone();
                let copy_answer = self.answer.clone();
                let copy_sources = self.sources.clone();
                let on_copy = self.on_copy.clone();

                let st_redo = state.clone();
                let on_regen = self.on_regenerate.clone();
                let animate_flag = self.animate;
                let streaming_flag = self.streaming;
                let speed_val = self.speed;

                let st_up = state.clone();
                let on_fb_up = self.on_feedback.clone();

                let st_down = state.clone();

                let actions = div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(action_btn_el(
                        &self.id,
                        "copy",
                        if copied { "Copied" } else { "Copy answer" },
                        0,
                        if copied { Glyph::Check } else { Glyph::Copy },
                        false,
                        copied,
                        hovered_action == Some(0),
                        &look,
                        state.clone(),
                        move |window, cx| {
                            let text = format_copy_text(&copy_answer, &copy_sources);
                            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                text.clone(),
                            ));
                            st_copy.update(cx, |s, cx| s.trigger_copy(cx));
                            if let Some(cb) = &on_copy {
                                cb(&text, window, cx);
                            }
                        },
                    ))
                    .child(action_btn_el(
                        &self.id,
                        "redo",
                        "Regenerate",
                        1,
                        Glyph::Redo,
                        false,
                        false,
                        hovered_action == Some(1),
                        &look,
                        state.clone(),
                        move |window, cx| {
                            st_redo.update(cx, |s, cx| {
                                s.restart_stream(
                                    total_tokens,
                                    source_count,
                                    animate_flag,
                                    streaming_flag,
                                    speed_val,
                                    cx,
                                );
                                cx.notify();
                            });
                            if let Some(cb) = &on_regen {
                                cb(window, cx);
                            }
                        },
                    ))
                    .child(action_btn_el(
                        &self.id,
                        "thumb-up",
                        "Good answer",
                        2,
                        Glyph::ThumbUp,
                        feedback == Some(AnswerFeedback::Up),
                        false,
                        hovered_action == Some(2),
                        &look,
                        state.clone(),
                        move |window, cx| {
                            let next =
                                st_up.update(cx, |s, cx| s.toggle_feedback(AnswerFeedback::Up, cx));
                            if next == Some(AnswerFeedback::Up)
                                && let Some(cb) = &on_fb_up
                            {
                                cb(AnswerFeedback::Up, None, window, cx);
                            }
                        },
                    ))
                    .child(action_btn_el(
                        &self.id,
                        "thumb-down",
                        "Bad answer",
                        3,
                        Glyph::ThumbDown,
                        feedback == Some(AnswerFeedback::Down),
                        false,
                        hovered_action == Some(3),
                        &look,
                        state.clone(),
                        move |_, cx| {
                            st_down.update(cx, |s, cx| {
                                s.toggle_feedback(AnswerFeedback::Down, cx);
                            });
                        },
                    ));

                bar = bar.child(actions).child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .line_height(px(18.75))
                        .text_color(look.muted)
                        .child(status_text),
                );
            } else {
                let st_stop = state.clone();
                let on_stop = self.on_stop.clone();
                let hover_bg = look.hover;
                let stop_btn = div()
                    .id(ElementId::from((self.id.clone(), "stop")))
                    .role(Role::Button)
                    .aria_label("Stop")
                    .test_support()
                    .h(STOP_HEIGHT)
                    .pl(px(10.))
                    .pr(px(12.))
                    .rounded(look.action_radius)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor(CursorStyle::PointingHand)
                    .text_size(px(13.))
                    .line_height(px(19.5))
                    .text_color(look.text)
                    .hover(move |s| s.bg(hover_bg))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        st_stop.update(cx, |s, cx| s.stop(cx));
                        if let Some(cb) = &on_stop {
                            cb(window, cx);
                        }
                    })
                    .child(div().w(px(9.)).h(px(9.)).rounded(px(2.)).bg(look.ink))
                    .child("Stop");
                bar = bar.child(stop_btn);
            }

            bar
        };

        // Feedback reasons fold (when thumbs down is pressed and no reason picked yet)
        let reasons_open = feedback == Some(AnswerFeedback::Down) && reason.is_none();
        let reasons_el = reasons_open.then(|| {
            let mut wrap = div()
                .w_full()
                .mt(px(-4.))
                .pt(px(4.))
                .when(self.framed, |d| d.px(px(6.)))
                .when(!self.framed, |d| d.pb(px(8.)))
                .flex()
                .flex_wrap()
                .gap(px(6.));

            for (r_idx, r_text) in self.feedback_reasons.iter().enumerate() {
                let is_hov = hovered_reason == Some(r_idx);
                let st_hov = state.clone();
                let st_pick = state.clone();
                let r_val = r_text.clone();
                let on_fb = self.on_feedback.clone();

                let pill = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("reason-{r_idx}"),
                    )))
                    .role(Role::Button)
                    .aria_label(r_text.clone())
                    .test_support()
                    .min_h(px(30.))
                    .py(px(4.))
                    .px(px(11.))
                    .rounded(look.action_radius)
                    .bg(look.card)
                    .shadow(if is_hov {
                        look.reason_hover_shadow.clone()
                    } else {
                        look.reason_shadow.clone()
                    })
                    .flex()
                    .items_center()
                    .cursor(CursorStyle::PointingHand)
                    .text_size(px(12.5))
                    .line_height(px(18.75))
                    .text_color(if is_hov { look.ink } else { look.text })
                    .on_hover(move |h, _, cx| {
                        st_hov.update(cx, |s, cx| {
                            s.hovered_reason = if *h { Some(r_idx) } else { None };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        st_pick.update(cx, |s, cx| s.select_reason(r_val.clone(), cx));
                        if let Some(cb) = &on_fb {
                            cb(AnswerFeedback::Down, Some(&r_val), window, cx);
                        }
                    })
                    .child(r_text.clone());

                wrap = wrap.child(pill);
            }
            wrap
        });

        // Floating citation preview popover
        let popover_el = active_popover.as_ref().map(|pop| {
            let pop_w = px(300.).min((measured_w - px(16.)).max(px(160.)));
            let anchor_center_x = pop.anchor_bounds.origin.x + pop.anchor_bounds.size.width * 0.5;
            let min_x = root_bounds.origin.x + px(8.);
            let max_x = (root_bounds.origin.x + root_bounds.size.width - pop_w - px(8.)).max(min_x);
            let left = (anchor_center_x - pop_w * 0.5).clamp(min_x, max_x);
            let top = pop.anchor_bounds.origin.y + pop.anchor_bounds.size.height + px(6.);

            let st_pop = state.clone();
            let chip_bg = look.chip;

            let mut panel = div()
                .id(ElementId::from((self.id.clone(), "pop")))
                .w(pop_w)
                .p(px(6.))
                .rounded(look.pop_radius)
                .bg(look.overlay)
                .shadow(look.pop_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_hover(move |hovered, _, cx| {
                    st_pop.update(cx, |s, cx| {
                        if *hovered {
                            s.cancel_close_popover();
                        } else {
                            s.schedule_close_popover(cx);
                        }
                    });
                });

            for &sid in &pop.ids {
                let Some(src) = self.sources.get(sid) else {
                    continue;
                };
                let favicon = src.icon.as_ref().map(|ic| match ic {
                    AnswerSourceIcon::Brand(brand) => brand_favicon_el(*brand, look.favicon_ring),
                    AnswerSourceIcon::Image(uri) => div()
                        .flex_none()
                        .w(FAVICON_SIZE)
                        .h(FAVICON_SIZE)
                        .rounded(px(4.))
                        .overflow_hidden()
                        .child(img(uri.clone()).size_full())
                        .into_any_element(),
                });

                let item = div()
                    .pt(px(8.))
                    .px(px(10.))
                    .pb(px(10.))
                    .rounded(look.pop_item_radius)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .when(src.href.is_some(), |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .hover(move |s| s.bg(chip_bg))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .min_w_0()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .when_some(favicon, |d, f| d.child(f))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(src.display_domain()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .text_size(px(11.))
                                    .line_height(px(16.5))
                                    .text_color(look.faint)
                                    .child((sid + 1).to_string()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(18.2))
                            .text_color(look.ink)
                            .child(src.title.clone()),
                    )
                    .when(pop.ids.len() == 1, |d| {
                        d.when_some(src.snippet.clone(), |d, snip| {
                            d.child(
                                div()
                                    .text_size(px(12.5))
                                    .line_height(px(18.75))
                                    .text_color(look.muted)
                                    .line_clamp(3)
                                    .text_ellipsis()
                                    .overflow_hidden()
                                    .child(snip),
                            )
                        })
                    });

                panel = panel.child(item);
            }

            deferred(
                anchored()
                    .position(point(left, top))
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            .with_priority(2)
        });

        // Root bounds tracker canvas
        let st_measure = state.clone();
        let measure_overlay = canvas(
            move |bounds, _, cx| {
                st_measure.update(cx, |s, _| {
                    s.root_bounds.set(bounds);
                    if bounds.size.width > px(0.) {
                        s.root_width.set(bounds.size.width);
                    }
                });
            },
            |_, _, _, _| {},
        )
        .size_full();

        let st_leave = state.clone();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(21.))
            .text_color(look.text)
            .when(self.framed, |d| {
                d.p(px(4.)).rounded(look.tray_radius).bg(look.tray)
            })
            .on_hover(move |hovered, _, cx| {
                if !*hovered {
                    st_leave.update(cx, |s, cx| {
                        if s.hover_sources.is_some() {
                            s.hover_sources = None;
                            cx.notify();
                        }
                    });
                }
            })
            .child(div().absolute().inset_0().child(measure_overlay))
            .child(card)
            .child(foot)
            .when_some(reasons_el, |d, r| d.child(r))
            .when_some(popover_el, |d, p| d.child(p))
    }
}

fn block_first_idx(block: &Block) -> usize {
    match block {
        Block::Paragraph(tokens) => tokens.first().map_or(usize::MAX, |t| t.idx),
        Block::List(items) => items
            .iter()
            .flat_map(|v| v.iter())
            .next()
            .map_or(usize::MAX, |t| t.idx),
    }
}

fn block_end_idx(block: &Block) -> usize {
    match block {
        Block::Paragraph(tokens) => tokens.last().map_or(0, |t| t.idx + 1),
        Block::List(items) => items
            .iter()
            .flat_map(|v| v.iter())
            .last()
            .map_or(0, |t| t.idx + 1),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_inline_tokens(
    root_id: &ElementId,
    b_idx: usize,
    sub_idx: usize,
    tokens: &[Token],
    shown: usize,
    caret: bool,
    lit_set: &BTreeSet<usize>,
    sources: &[AnswerSource],
    look: &Look,
    font_size: Pixels,
    line_height: Pixels,
    caret_alpha: f32,
    caret_scale: f32,
    state: Entity<AiAnswerState>,
) -> gpui_kit::Div {
    let mut row = div().w_full().flex().flex_wrap().items_center();
    let visible: Vec<&Token> = tokens.iter().filter(|t| t.idx < shown).collect();
    let mut i = 0usize;

    while i < visible.len() {
        let tok = visible[i];
        let is_caret_here = caret && tok.idx + 1 == shown;

        match &tok.kind {
            TokenKind::Word { text, bold } => {
                let el = div()
                    .h(line_height)
                    .flex()
                    .items_center()
                    .text_size(font_size)
                    .line_height(line_height)
                    .when(*bold, |d| {
                        d.font_weight(FontWeight::SEMIBOLD).text_color(look.ink)
                    })
                    .when(!*bold, |d| d.text_color(look.text))
                    .child(text.clone())
                    .when(is_caret_here, |d| {
                        d.child(caret_dot_el(look.ink, caret_alpha, caret_scale))
                    });
                row = row.child(el);
                i += 1;
            }
            TokenKind::Cite { ids } => {
                let chip = cite_chip_el(
                    root_id,
                    b_idx,
                    sub_idx,
                    tok.idx,
                    ids,
                    lit_set,
                    sources,
                    look,
                    state.clone(),
                );
                // Keep immediate trailing punctuation (e.g. `.` or `,`) attached to the chip
                let attached_punct = visible.get(i + 1).and_then(|next| match &next.kind {
                    TokenKind::Word { text, bold }
                        if !*bold
                            && text.chars().next().is_some_and(|c| {
                                matches!(c, '.' | ',' | ';' | ':' | '!' | '?')
                            }) =>
                    {
                        Some((text.clone(), caret && next.idx + 1 == shown))
                    }
                    _ => None,
                });

                if let Some((punct, punct_caret)) = attached_punct {
                    row = row.child(
                        div()
                            .h(line_height)
                            .flex()
                            .items_center()
                            .child(chip)
                            .child(
                                div()
                                    .text_size(font_size)
                                    .line_height(line_height)
                                    .text_color(look.text)
                                    .child(punct),
                            )
                            .when(is_caret_here || punct_caret, |d| {
                                d.child(caret_dot_el(look.ink, caret_alpha, caret_scale))
                            }),
                    );
                    i += 2;
                } else {
                    row = row.child(
                        div()
                            .h(line_height)
                            .flex()
                            .items_center()
                            .child(chip)
                            .when(is_caret_here, |d| {
                                d.child(caret_dot_el(look.ink, caret_alpha, caret_scale))
                            }),
                    );
                    i += 1;
                }
            }
        }
    }

    row
}

#[allow(clippy::too_many_arguments)]
fn cite_chip_el(
    root_id: &ElementId,
    b_idx: usize,
    sub_idx: usize,
    tok_idx: usize,
    ids: &[usize],
    lit_set: &BTreeSet<usize>,
    sources: &[AnswerSource],
    look: &Look,
    state: Entity<AiAnswerState>,
) -> AnyElement {
    let Some(&first_id) = ids.first() else {
        return div().into_any_element();
    };
    let Some(first_src) = sources.get(first_id) else {
        return div().into_any_element();
    };
    let is_lit = ids.iter().any(|id| lit_set.contains(id));

    let bg = if is_lit { look.lit } else { look.chip };
    let fg = if is_lit { look.lit_text } else { look.muted };
    let hover_bg = if is_lit { look.lit } else { look.chip_hover };
    let hover_fg = if is_lit { look.lit_text } else { look.ink };
    let mut more_fg = fg;
    more_fg.a *= 0.7;

    let ids_vec = ids.to_vec();
    let bounds_cell = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let bounds_measure = bounds_cell.clone();
    let st_measure = state.clone();
    let ids_measure = ids_vec.clone();

    let st_hover = state.clone();
    let ids_hover = ids_vec.clone();
    let bounds_hover = bounds_cell.clone();

    let st_click = state;
    let ids_click = ids_vec;
    let bounds_click = bounds_cell;
    let cite_aria: SharedString = {
        let joined = ids
            .iter()
            .filter_map(|&id| sources.get(id).map(|s| s.title.as_ref()))
            .collect::<Vec<_>>()
            .join(", ");
        format!("Source: {joined}").into()
    };

    div()
        .id(ElementId::from((
            root_id.clone(),
            format!("cite-{b_idx}-{sub_idx}-{tok_idx}"),
        )))
        .role(Role::Button)
        .aria_label(cite_aria)
        .test_support()
        .relative()
        .h(CITE_HEIGHT)
        .ml(px(3.))
        .mr(px(1.))
        .px(px(7.))
        .rounded(look.cite_radius)
        .bg(bg)
        .text_color(fg)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .line_height(px(11.5))
        .flex()
        .items_center()
        .gap(px(3.))
        .cursor(CursorStyle::PointingHand)
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .on_hover(move |hovered, _, cx| {
            let ids_c = ids_hover.clone();
            let b = bounds_hover.get();
            st_hover.update(cx, |s, cx| {
                if *hovered {
                    s.open_popover(ids_c, b, cx);
                } else {
                    s.schedule_close_popover(cx);
                }
            });
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            let ids_c = ids_click.clone();
            let b = bounds_click.get();
            st_click.update(cx, |s, cx| s.toggle_popover(ids_c, b, cx));
        })
        .child(
            div().absolute().inset_0().child(
                canvas(
                    move |bounds, _, cx| {
                        bounds_measure.set(bounds);
                        st_measure.update(cx, |s, _| {
                            if let Some((_, existing)) =
                                s.cite_bounds.iter_mut().find(|(k, _)| k == &ids_measure)
                            {
                                *existing = bounds;
                            } else {
                                s.cite_bounds.push((ids_measure.clone(), bounds));
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .size_full(),
            ),
        )
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(first_src.name.clone()),
        )
        .when(ids.len() > 1, |d| {
            d.child(
                div()
                    .flex_none()
                    .text_color(more_fg)
                    .child(format!("+{}", ids.len() - 1)),
            )
        })
        .into_any_element()
}

fn caret_dot_el(ink: Hsla, alpha: f32, scale: f32) -> AnyElement {
    let mut color = ink;
    color.a *= alpha;
    let sz = px(8.0 * scale);
    let pad = px(4.0 * (1.0 - scale));
    div()
        .flex_none()
        .ml(px(4.) + pad)
        .w(sz)
        .h(sz)
        .rounded_full()
        .bg(color)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn action_btn_el(
    root_id: &ElementId,
    suffix: &'static str,
    aria_label: &'static str,
    idx: usize,
    glyph: Glyph,
    pressed: bool,
    is_ok: bool,
    hovered: bool,
    look: &Look,
    state: Entity<AiAnswerState>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let fg = if is_ok {
        look.ok
    } else if pressed || hovered {
        look.ink
    } else {
        look.muted
    };
    let bg = if hovered {
        look.hover
    } else {
        Hsla::transparent_black()
    };
    let stroke = if is_ok { 2.2 } else { 1.7 };

    div()
        .id(ElementId::from((root_id.clone(), suffix)))
        .role(Role::Button)
        .aria_label(aria_label)
        .test_support()
        .w(ACTION_SIZE)
        .h(ACTION_SIZE)
        .rounded(look.action_radius)
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .cursor(CursorStyle::PointingHand)
        .on_hover(move |h, _, cx| {
            state.update(cx, |s, cx| {
                s.hovered_action = if *h { Some(idx) } else { None };
                cx.notify();
            });
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(glyph_el(glyph, fg, pressed, stroke))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn shimmer_text_el(
    text: SharedString,
    font_size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
    base_color: Hsla,
    shine_color: Hsla,
    font_family: SharedString,
    elapsed_ms: f32,
) -> AnyElement {
    let phase = (elapsed_ms % SHIMMER_PERIOD_MS) / SHIMMER_PERIOD_MS;
    let text_paint = text.clone();
    let family_paint = font_family.clone();

    div()
        .relative()
        .h(line_height)
        .child(
            div()
                .text_size(font_size)
                .line_height(line_height)
                .font_weight(weight)
                .text_color(base_color)
                .whitespace_nowrap()
                .child(text),
        )
        .child(
            div().absolute().inset_0().child(
                canvas(
                    move |_, window, _| {
                        let mut f = font(family_paint.clone());
                        f.weight = weight;
                        let run = TextRun {
                            len: text_paint.len(),
                            font: f,
                            color: shine_color,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        window
                            .text_system()
                            .shape_line(text_paint.clone(), font_size, &[run], None)
                    },
                    move |bounds: Bounds<Pixels>, shaped: ShapedLine, window: &mut Window, cx| {
                        // Sweep a narrow luminous band across the text width
                        let w = f32::from(bounds.size.width).max(1.0);
                        let band_w = (w * 0.36).max(20.0);
                        let cx_pos = -band_w + (w + 2.0 * band_w) * phase;
                        let clip = Bounds::new(
                            point(bounds.origin.x + px(cx_pos - band_w * 0.5), bounds.origin.y),
                            gpui_kit::size(px(band_w), bounds.size.height),
                        );
                        window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                            let _ = shaped.paint(
                                bounds.origin,
                                line_height,
                                gpui_kit::TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        });
                    },
                )
                .size_full(),
            ),
        )
        .into_any_element()
}

#[derive(Clone, Copy, Debug)]
enum Glyph {
    Copy,
    Check,
    Redo,
    ThumbUp,
    ThumbDown,
    Arrow,
}

fn glyph_el(glyph: Glyph, color: Hsla, filled: bool, stroke_width: f32) -> AnyElement {
    div()
        .flex_none()
        .w(GLYPH_SIZE)
        .h(GLYPH_SIZE)
        .child(
            canvas(
                move |_, _, _| (),
                move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                    paint_glyph(glyph, bounds, color, filled, stroke_width, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn paint_glyph(
    glyph: Glyph,
    bounds: Bounds<Pixels>,
    color: Hsla,
    filled: bool,
    stroke_width: f32,
    window: &mut Window,
) {
    let sx = bounds.size.width / 24.0;
    let sy = bounds.size.height / 24.0;
    let pt = |x: f32, y: f32| point(bounds.origin.x + sx * x, bounds.origin.y + sy * y);
    let pt_flip =
        |x: f32, y: f32| point(bounds.origin.x + sx * x, bounds.origin.y + sy * (24.0 - y));
    let sw = bounds.size.width * (stroke_width / 24.0);

    match glyph {
        Glyph::Copy => {
            let mut pb = PathBuilder::stroke(sw);
            // Front rounded rect (9, 8) -> (20, 20), r=1.5
            let r = 1.5;
            pb.move_to(pt(9.0, 8.0 + r));
            pb.cubic_bezier_to(pt(9.0 + r, 8.0), pt(9.0, 8.0), pt(9.0 + r, 8.0));
            pb.line_to(pt(20.0 - r, 8.0));
            pb.cubic_bezier_to(pt(20.0, 8.0 + r), pt(20.0, 8.0), pt(20.0, 8.0 + r));
            pb.line_to(pt(20.0, 20.0 - r));
            pb.cubic_bezier_to(pt(20.0 - r, 20.0), pt(20.0, 20.0), pt(20.0 - r, 20.0));
            pb.line_to(pt(9.0 + r, 20.0));
            pb.cubic_bezier_to(pt(9.0, 20.0 - r), pt(9.0, 20.0), pt(9.0, 20.0 - r));
            pb.line_to(pt(9.0, 8.0 + r));
            // Back offset corner
            pb.move_to(pt(15.0, 8.0));
            pb.line_to(pt(15.0, 4.0 + r));
            pb.cubic_bezier_to(pt(15.0 - r, 4.0), pt(15.0, 4.0), pt(15.0 - r, 4.0));
            pb.line_to(pt(4.0 + r, 4.0));
            pb.cubic_bezier_to(pt(4.0, 4.0 + r), pt(4.0, 4.0), pt(4.0, 4.0 + r));
            pb.line_to(pt(4.0, 16.0 - r));
            pb.cubic_bezier_to(pt(4.0 + r, 16.0), pt(4.0, 16.0), pt(4.0 + r, 16.0));
            pb.line_to(pt(9.0, 16.0));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
        Glyph::Check => {
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(pt(5.0, 12.5));
            pb.line_to(pt(9.5, 17.0));
            pb.line_to(pt(19.0, 7.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
        Glyph::Redo => {
            // M20 12a8 8 0 1 1-2.34-5.66L20 8.5 M20 4v4.5h-4.5
            let mut pb = PathBuilder::stroke(sw);
            let steps = 28;
            let a0 = 0.0f32;
            let a1 = 1.75 * std::f32::consts::PI; // clockwise 315° from 3 o'clock to 1:30
            for i in 0..=steps {
                let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
                let p = pt(12.0 + 8.0 * a.cos(), 12.0 + 8.0 * a.sin());
                if i == 0 {
                    pb.move_to(p);
                } else {
                    pb.line_to(p);
                }
            }
            pb.line_to(pt(20.0, 8.5));
            pb.move_to(pt(20.0, 4.0));
            pb.line_to(pt(20.0, 8.5));
            pb.line_to(pt(15.5, 8.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
        Glyph::ThumbUp | Glyph::ThumbDown => {
            let map = |x: f32, y: f32| -> Point<Pixels> {
                if matches!(glyph, Glyph::ThumbDown) {
                    pt_flip(x, y)
                } else {
                    pt(x, y)
                }
            };
            if filled {
                let mut fill_col = color;
                fill_col.a *= 0.12;
                let mut fb = PathBuilder::fill();
                fb.move_to(map(7.0, 10.0));
                fb.line_to(map(10.6, 3.7));
                fb.cubic_bezier_to(map(14.1, 5.0), map(12.0, 2.2), map(14.4, 3.1));
                fb.line_to(map(13.3, 9.0));
                fb.line_to(map(18.0, 9.0));
                fb.cubic_bezier_to(map(20.0, 11.4), map(19.6, 9.0), map(20.3, 10.1));
                fb.line_to(map(18.6, 18.4));
                fb.cubic_bezier_to(map(16.6, 20.0), map(18.3, 19.4), map(17.5, 20.0));
                fb.line_to(map(5.0, 20.0));
                fb.cubic_bezier_to(map(4.0, 19.0), map(4.4, 20.0), map(4.0, 19.6));
                fb.line_to(map(4.0, 11.0));
                fb.cubic_bezier_to(map(5.0, 10.0), map(4.0, 10.4), map(4.4, 10.0));
                fb.close();
                if let Ok(path) = fb.build() {
                    window.paint_path(path, fill_col);
                }
            }
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(map(7.0, 10.0));
            pb.line_to(map(7.0, 20.0));
            pb.move_to(map(7.0, 10.0));
            pb.line_to(map(10.6, 3.7));
            pb.cubic_bezier_to(map(14.1, 5.0), map(12.0, 2.2), map(14.4, 3.1));
            pb.line_to(map(13.3, 9.0));
            pb.line_to(map(18.0, 9.0));
            pb.cubic_bezier_to(map(20.0, 11.4), map(19.6, 9.0), map(20.3, 10.1));
            pb.line_to(map(18.6, 18.4));
            pb.cubic_bezier_to(map(16.6, 20.0), map(18.3, 19.4), map(17.5, 20.0));
            pb.line_to(map(5.0, 20.0));
            pb.cubic_bezier_to(map(4.0, 19.0), map(4.4, 20.0), map(4.0, 19.6));
            pb.line_to(map(4.0, 11.0));
            pb.cubic_bezier_to(map(5.0, 10.0), map(4.0, 10.4), map(4.4, 10.0));
            pb.line_to(map(7.0, 10.0));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
        Glyph::Arrow => {
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(pt(5.0, 12.0));
            pb.line_to(pt(19.0, 12.0));
            pb.move_to(pt(13.0, 6.0));
            pb.line_to(pt(19.0, 12.0));
            pb.line_to(pt(13.0, 18.0));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
    }
}
