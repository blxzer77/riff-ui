//! riff-uiux `ToolCallCard` and `ToolCallGroup`: expandable tool invocation
//! cards with live timers, syntax-highlighted JSON arguments/results, copy
//! feedback, height capping, error retry banners, and stacked group summaries.

mod style;
#[cfg(test)]
mod tests;

use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, ClipboardItem, Context, Corners, CursorStyle, Edges,
    ElementId, Entity, FocusHandle, FontWeight, HighlightStyle, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, PathBuilder, Pixels, Point,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, Task,
    TestSupportExt as _, Window, canvas, div, font, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px, quad, relative, size,
};

use crate::paint::{format_grouped, paint_circle, tabular_figures};
use crate::spinner::Spinner;
use crate::theme::RiffTheme;
use style::{
    CAP_TOLERANCE, CODE_LINE_HEIGHT_PX, CODE_PAD_Y_PX, COPIED_DURATION, DEFAULT_MAX_CODE_HEIGHT,
    EXPANDED_MAX_CODE_HEIGHT, Look,
};

/// Execution status of a [`ToolCallCard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolCallStatus {
    Running,
    #[default]
    Success,
    Error,
}

/// Built-in 14×14 stroke icons rendered inside [`ToolCallCard`] and [`ToolCallGroup`] tiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToolCallIcon {
    #[default]
    Wrench,
    Globe,
    Database,
    Search,
    File,
    Terminal,
    Mail,
}

/// Syntax token kind emitted by the built-in JSON formatter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonTokenKind {
    Key,
    Str,
    Num,
    Lit,
}

/// One pretty-printed line together with byte-range syntax tokens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HighlightedLine {
    pub text: String,
    pub tokens: Vec<(Range<usize>, JsonTokenKind)>,
}

pub type OpenChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;
pub type RetryHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Deterministic overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct ToolCallCardPin {
    pub freeze: Option<Duration>,
    pub now_ms: Option<i64>,
}

/// Formats a tool duration in milliseconds matching `tool-call-card.tsx`'s `formatMs(ms, live)`.
pub fn format_ms(ms: f64, live: bool) -> String {
    let ms = if ms.is_finite() && ms > 0.0 { ms } else { 0.0 };
    if !live && ms < 1000.0 {
        let rounded = (ms.round() as u64).max(1);
        return format!("{rounded}ms");
    }
    if ms < 60_000.0 {
        let tenths = (ms / 100.0).floor() / 10.0;
        return format!("{tenths:.1}s");
    }
    let total_secs = (ms / 1000.0).floor() as u64;
    if total_secs < 3600 {
        format!("{}m {:02}s", total_secs / 60, total_secs % 60)
    } else if total_secs < 86_400 {
        let m = total_secs / 60;
        format!("{}h {:02}m", m / 60, m % 60)
    } else {
        let h = total_secs / 3600;
        format!("{}d {}h", h / 24, h % 24)
    }
}

/// Pure helper capturing `open_on_error` transition rules when status updates.
pub(crate) fn resolve_open_on_error(
    prev_status: ToolCallStatus,
    next_status: ToolCallStatus,
    current_open: bool,
    open_on_error: bool,
    user_toggled: bool,
    controlled: bool,
) -> bool {
    if !controlled
        && open_on_error
        && !user_toggled
        && next_status == ToolCallStatus::Error
        && prev_status != ToolCallStatus::Error
    {
        true
    } else {
        current_open
    }
}

// --- Zero-dependency JSON parser, 2-space pretty-printer & tokenizer ---------

#[derive(Clone, Debug, PartialEq, Eq)]
enum JsonVal {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<JsonVal>),
    Object(Vec<(String, JsonVal)>),
}

struct JsonParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_all(mut self) -> Option<JsonVal> {
        let val = self.parse_value()?;
        self.skip_ws();
        (self.pos == self.bytes.len()).then_some(val)
    }

    fn parse_value(&mut self) -> Option<JsonVal> {
        self.skip_ws();
        let &b = self.bytes.get(self.pos)?;
        match b {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string_raw().map(JsonVal::String),
            b't' => self.consume_lit(b"true").then_some(JsonVal::Bool(true)),
            b'f' => self.consume_lit(b"false").then_some(JsonVal::Bool(false)),
            b'n' => self.consume_lit(b"null").then_some(JsonVal::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(JsonVal::Number),
            _ => None,
        }
    }

    fn consume_lit(&mut self, lit: &[u8]) -> bool {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            true
        } else {
            false
        }
    }

    /// Parses a JSON string literal and preserves the exact quoted source slice.
    fn parse_string_raw(&mut self) -> Option<String> {
        let start = self.pos;
        if *self.bytes.get(self.pos)? != b'"' {
            return None;
        }
        self.pos += 1;
        while let Some(&b) = self.bytes.get(self.pos) {
            match b {
                b'"' => {
                    self.pos += 1;
                    return Some(self.src[start..self.pos].to_owned());
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = *self.bytes.get(self.pos)?;
                    match esc {
                        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {
                            self.pos += 1;
                        }
                        b'u' => {
                            self.pos += 1;
                            for _ in 0..4 {
                                let h = *self.bytes.get(self.pos)?;
                                if !h.is_ascii_hexdigit() {
                                    return None;
                                }
                                self.pos += 1;
                            }
                        }
                        _ => return None,
                    }
                }
                0x00..=0x1f => return None,
                _ => {
                    self.pos += 1;
                }
            }
        }
        None
    }

    fn parse_number(&mut self) -> Option<String> {
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        match *self.bytes.get(self.pos)? {
            b'0' => {
                self.pos += 1;
            }
            b'1'..=b'9' => {
                self.pos += 1;
                while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                    self.pos += 1;
                }
            }
            _ => return None,
        }
        if self.bytes.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            if !self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                return None;
            }
            while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                self.pos += 1;
            }
        }
        if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                return None;
            }
            while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
                self.pos += 1;
            }
        }
        Some(self.src[start..self.pos].to_owned())
    }

    fn parse_array(&mut self) -> Option<JsonVal> {
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Some(JsonVal::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match *self.bytes.get(self.pos)? {
                b',' => {
                    self.pos += 1;
                }
                b']' => {
                    self.pos += 1;
                    return Some(JsonVal::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_object(&mut self) -> Option<JsonVal> {
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Some(JsonVal::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string_raw()?;
            self.skip_ws();
            if *self.bytes.get(self.pos)? != b':' {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value()?;
            entries.push((key, val));
            self.skip_ws();
            match *self.bytes.get(self.pos)? {
                b',' => {
                    self.pos += 1;
                }
                b'}' => {
                    self.pos += 1;
                    return Some(JsonVal::Object(entries));
                }
                _ => return None,
            }
        }
    }
}

struct JsonPrettyWriter {
    lines: Vec<HighlightedLine>,
}

impl JsonPrettyWriter {
    fn new() -> Self {
        Self {
            lines: vec![HighlightedLine {
                text: String::new(),
                tokens: Vec::new(),
            }],
        }
    }

    fn cur(&mut self) -> &mut HighlightedLine {
        self.lines.last_mut().expect("always at least one line")
    }

    fn push_plain(&mut self, s: &str) {
        self.cur().text.push_str(s);
    }

    fn push_tok(&mut self, s: &str, kind: JsonTokenKind) {
        let line = self.cur();
        let start = line.text.len();
        line.text.push_str(s);
        let end = line.text.len();
        line.tokens.push((start..end, kind));
    }

    fn newline(&mut self, indent: usize) {
        self.lines.push(HighlightedLine {
            text: " ".repeat(indent * 2),
            tokens: Vec::new(),
        });
    }

    fn write_val(&mut self, val: &JsonVal, indent: usize) {
        match val {
            JsonVal::Null => self.push_tok("null", JsonTokenKind::Lit),
            JsonVal::Bool(true) => self.push_tok("true", JsonTokenKind::Lit),
            JsonVal::Bool(false) => self.push_tok("false", JsonTokenKind::Lit),
            JsonVal::Number(n) => self.push_tok(n, JsonTokenKind::Num),
            JsonVal::String(s) => self.push_tok(s, JsonTokenKind::Str),
            JsonVal::Array(items) => {
                if items.is_empty() {
                    self.push_plain("[]");
                    return;
                }
                self.push_plain("[");
                for (i, item) in items.iter().enumerate() {
                    self.newline(indent + 1);
                    self.write_val(item, indent + 1);
                    if i + 1 < items.len() {
                        self.push_plain(",");
                    }
                }
                self.newline(indent);
                self.push_plain("]");
            }
            JsonVal::Object(entries) => {
                if entries.is_empty() {
                    self.push_plain("{}");
                    return;
                }
                self.push_plain("{");
                for (i, (k, v)) in entries.iter().enumerate() {
                    self.newline(indent + 1);
                    self.push_tok(k, JsonTokenKind::Key);
                    self.push_plain(": ");
                    self.write_val(v, indent + 1);
                    if i + 1 < entries.len() {
                        self.push_plain(",");
                    }
                }
                self.newline(indent);
                self.push_plain("}");
            }
        }
    }
}

/// Pretty-prints valid JSON with 2-space indentation and returns syntax-highlighted
/// lines plus the formatted text for clipboard copying. Non-JSON input is returned
/// verbatim as plain lines.
pub fn format_payload(raw: &str) -> (String, Vec<HighlightedLine>, bool) {
    let trimmed = raw.trim();
    if let Some(parsed) = JsonParser::new(trimmed).parse_all() {
        let mut writer = JsonPrettyWriter::new();
        writer.write_val(&parsed, 0);
        let formatted = writer
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        (formatted, writer.lines, true)
    } else {
        let normalized = raw.replace("\r\n", "\n");
        let lines = normalized
            .split('\n')
            .map(|line| HighlightedLine {
                text: line.to_owned(),
                tokens: Vec::new(),
            })
            .collect();
        (normalized, lines, false)
    }
}

fn current_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CopySlot {
    Args,
    Result,
}

struct ToolCallState {
    initialized: bool,
    inner_open: bool,
    user_toggled: bool,
    prev_status: ToolCallStatus,
    args_expanded: bool,
    result_expanded: bool,
    copied_slot: Option<(CopySlot, Instant)>,
    _copy_task: Option<Task<()>>,
    started: Instant,
    header_focus: FocusHandle,
    retry_focus: FocusHandle,
    args_copy_focus: FocusHandle,
    result_copy_focus: FocusHandle,
    args_toggle_focus: FocusHandle,
    result_toggle_focus: FocusHandle,
}

impl ToolCallState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            initialized: false,
            inner_open: false,
            user_toggled: false,
            prev_status: ToolCallStatus::Success,
            args_expanded: false,
            result_expanded: false,
            copied_slot: None,
            _copy_task: None,
            started: Instant::now(),
            header_focus: cx.focus_handle(),
            retry_focus: cx.focus_handle(),
            args_copy_focus: cx.focus_handle(),
            result_copy_focus: cx.focus_handle(),
            args_toggle_focus: cx.focus_handle(),
            result_toggle_focus: cx.focus_handle(),
        }
    }

    fn is_copied(&self, slot: CopySlot) -> bool {
        self.copied_slot
            .is_some_and(|(s, until)| s == slot && Instant::now() < until)
    }
}

/// Expandable tool invocation card matching riff-uiux `ToolCallCard`.
#[derive(IntoElement)]
pub struct ToolCallCard {
    id: ElementId,
    name: SharedString,
    status: ToolCallStatus,
    summary: Option<SharedString>,
    icon: ToolCallIcon,
    args: Option<SharedString>,
    result: Option<SharedString>,
    error: Option<SharedString>,
    started_at: Option<i64>,
    duration: Option<f64>,
    default_open: bool,
    open: Option<bool>,
    on_open_change: Option<OpenChangeHandler>,
    open_on_error: bool,
    on_retry: Option<RetryHandler>,
    max_code_height: Pixels,
    width: Option<Pixels>,
    pin: Option<ToolCallCardPin>,
}

impl ToolCallCard {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            status: ToolCallStatus::Success,
            summary: None,
            icon: ToolCallIcon::Wrench,
            args: None,
            result: None,
            error: None,
            started_at: None,
            duration: None,
            default_open: false,
            open: None,
            on_open_change: None,
            open_on_error: true,
            on_retry: None,
            max_code_height: DEFAULT_MAX_CODE_HEIGHT,
            width: None,
            pin: None,
        }
    }

    pub fn status(mut self, status: ToolCallStatus) -> Self {
        self.status = status;
        self
    }

    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        let s = summary.into();
        self.summary = (!s.is_empty()).then_some(s);
        self
    }

    pub fn icon(mut self, icon: ToolCallIcon) -> Self {
        self.icon = icon;
        self
    }

    pub fn args(mut self, args: impl Into<SharedString>) -> Self {
        self.args = Some(args.into());
        self
    }

    pub fn result(mut self, result: impl Into<SharedString>) -> Self {
        self.result = Some(result.into());
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        let e = error.into();
        self.error = (!e.is_empty()).then_some(e);
        self
    }

    pub fn started_at(mut self, epoch_ms: i64) -> Self {
        self.started_at = Some(epoch_ms);
        self
    }

    pub fn duration(mut self, ms: f64) -> Self {
        self.duration = Some(ms);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn on_open_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    pub fn open_on_error(mut self, open_on_error: bool) -> Self {
        self.open_on_error = open_on_error;
        self
    }

    pub fn on_retry(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    pub fn max_code_height(mut self, height: Pixels) -> Self {
        self.max_code_height = height.max(px(60.));
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ToolCallCardPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

struct CodeSectionCtx<'a> {
    card_id: &'a ElementId,
    slot: CopySlot,
    title: &'static str,
    raw: &'a str,
    max_code_height: Pixels,
    expanded: bool,
    copied: bool,
    font_mono: &'a SharedString,
    look: &'a Look,
    state: &'a Entity<ToolCallState>,
    copy_focus: FocusHandle,
    toggle_focus: FocusHandle,
}

fn render_code_section(ctx: CodeSectionCtx<'_>) -> AnyElement {
    let (formatted, lines, is_json) = format_payload(ctx.raw);
    let natural_h = lines.len() as f32 * CODE_LINE_HEIGHT_PX + CODE_PAD_Y_PX;
    let cap = f32::from(ctx.max_code_height);
    let is_capped = natural_h > cap + CAP_TOLERANCE;
    let look = ctx.look;

    let slot_key = match ctx.slot {
        CopySlot::Args => "args",
        CopySlot::Result => "result",
    };

    let copy_focus_click = ctx.copy_focus.clone();
    let st_copy = ctx.state.clone();
    let copy_text = formatted;
    let copy_slot = ctx.slot;
    let hover_bg = look.hover;
    let copy_fg = if ctx.copied { look.ok } else { look.muted };

    let copy_btn = div()
        .id(ElementId::from((
            ctx.card_id.clone(),
            format!("copy-{slot_key}"),
        )))
        .role(Role::Button)
        .aria_label(if ctx.copied {
            format!("Copied {}", ctx.title)
        } else {
            format!("Copy {}", ctx.title)
        })
        .test_support()
        .track_focus(&ctx.copy_focus)
        .flex_none()
        .size(px(24.))
        .rounded(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .cursor(CursorStyle::PointingHand)
        .hover(move |s| s.bg(hover_bg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            copy_focus_click.focus(window, cx);
            cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()));
            st_copy.update(cx, |s, cx| {
                s.copied_slot = Some((copy_slot, Instant::now() + COPIED_DURATION));
                s._copy_task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(COPIED_DURATION).await;
                    let _ = this.update(cx, |s, cx| {
                        if s.copied_slot.is_some_and(|(sl, _)| sl == copy_slot) {
                            s.copied_slot = None;
                            cx.notify();
                        }
                    });
                }));
                cx.notify();
            });
        })
        .child(if ctx.copied {
            icon_check_sm(copy_fg)
        } else {
            icon_copy(copy_fg)
        });

    let section_head = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(11.5))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.muted)
                .child(ctx.title),
        )
        .child(copy_btn);

    let mut code_lines = div().w_full().flex().flex_col();
    for line in lines {
        let el: AnyElement = if is_json && !line.tokens.is_empty() {
            let highlights: Vec<(Range<usize>, HighlightStyle)> = line
                .tokens
                .into_iter()
                .map(|(range, kind)| {
                    let col = match kind {
                        JsonTokenKind::Key => look.syn_key,
                        JsonTokenKind::Str => look.syn_str,
                        JsonTokenKind::Num => look.syn_num,
                        JsonTokenKind::Lit => look.syn_lit,
                    };
                    (
                        range,
                        HighlightStyle {
                            color: Some(col),
                            ..Default::default()
                        },
                    )
                })
                .collect();
            let text = if line.text.is_empty() {
                " ".to_owned()
            } else {
                line.text
            };
            div()
                .w_full()
                .child(StyledText::new(text).with_highlights(highlights))
                .into_any_element()
        } else {
            let text = if line.text.is_empty() {
                " ".to_owned()
            } else {
                line.text
            };
            div().w_full().child(text).into_any_element()
        };
        code_lines = code_lines.child(el);
    }

    let code_inner = div()
        .id(ElementId::from((
            ctx.card_id.clone(),
            format!("code-{slot_key}"),
        )))
        .w_full()
        .py(px(10.))
        .px(px(12.))
        .font_family(ctx.font_mono.clone())
        .text_size(px(12.))
        .line_height(px(CODE_LINE_HEIGHT_PX))
        .text_color(look.text)
        .when(is_capped && !ctx.expanded, |d| {
            d.max_h(ctx.max_code_height).overflow_hidden()
        })
        .when(is_capped && ctx.expanded, |d| {
            d.max_h(EXPANDED_MAX_CODE_HEIGHT).overflow_y_scroll()
        })
        .child(code_lines);

    let bg_solid = look.code;
    let bg_clear = Hsla { a: 0.0, ..bg_solid };
    let fade_overlay = (is_capped && !ctx.expanded).then(|| {
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(40.))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, _| {
                        window.paint_quad(quad(
                            bounds,
                            Corners::default(),
                            linear_gradient(
                                180.,
                                linear_color_stop(bg_clear, 0.),
                                linear_color_stop(bg_solid, 1.),
                            ),
                            Edges::all(px(0.)),
                            Hsla::transparent_black(),
                            BorderStyle::Solid,
                        ));
                    },
                )
                .size_full(),
            )
    });

    let toggle_btn = is_capped.then(|| {
        let toggle_focus_click = ctx.toggle_focus.clone();
        let st_toggle = ctx.state.clone();
        let slot = ctx.slot;
        let label = if ctx.expanded {
            "Show less"
        } else {
            "Show all"
        };
        let aria = format!("{label} {}", ctx.title);
        let btn_hover = look.hover;

        div().w_full().pt(px(6.)).flex().justify_center().child(
            div()
                .id(ElementId::from((
                    ctx.card_id.clone(),
                    format!("toggle-{slot_key}"),
                )))
                .role(Role::Button)
                .aria_label(aria)
                .test_support()
                .track_focus(&ctx.toggle_focus)
                .h(px(24.))
                .px(px(10.))
                .rounded(px(5.))
                .bg(look.bg)
                .shadow(look.inset_line.clone())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.text)
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| s.bg(btn_hover))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    toggle_focus_click.focus(window, cx);
                    st_toggle.update(cx, |s, cx| {
                        match slot {
                            CopySlot::Args => s.args_expanded = !s.args_expanded,
                            CopySlot::Result => s.result_expanded = !s.result_expanded,
                        }
                        cx.notify();
                    });
                })
                .child(label),
        )
    });

    let code_box = div()
        .relative()
        .w_full()
        .rounded(look.code_radius)
        .bg(look.code)
        .shadow(look.inset_line.clone())
        .overflow_hidden()
        .child(code_inner)
        .when_some(fade_overlay, |d, f| d.child(f));

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(section_head)
        .child(code_box)
        .when_some(toggle_btn, |d, btn| d.child(btn))
        .into_any_element()
}

impl RenderOnce for ToolCallCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_controlled = self.open.is_some();
        let is_running = self.status == ToolCallStatus::Running;
        let is_frozen = pin.freeze.is_some();

        let state: Entity<ToolCallState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                ToolCallState::new(cx)
            });

        let (
            inner_open,
            args_expanded,
            result_expanded,
            args_copied,
            result_copied,
            started,
            header_focus,
            retry_focus,
            args_copy_focus,
            result_copy_focus,
            args_toggle_focus,
            result_toggle_focus,
        ) = state.update(cx, |s, _| {
            if !s.initialized {
                s.inner_open = self.default_open
                    || (self.open_on_error && self.status == ToolCallStatus::Error);
                s.prev_status = self.status;
                s.initialized = true;
            } else {
                s.inner_open = resolve_open_on_error(
                    s.prev_status,
                    self.status,
                    s.inner_open,
                    self.open_on_error,
                    s.user_toggled,
                    is_controlled,
                );
                s.prev_status = self.status;
            }
            (
                s.inner_open,
                s.args_expanded,
                s.result_expanded,
                s.is_copied(CopySlot::Args),
                s.is_copied(CopySlot::Result),
                s.started,
                s.header_focus.clone(),
                s.retry_focus.clone(),
                s.args_copy_focus.clone(),
                s.result_copy_focus.clone(),
                s.args_toggle_focus.clone(),
                s.result_toggle_focus.clone(),
            )
        });

        let effective_open = self.open.unwrap_or(inner_open);

        if is_running && !is_frozen {
            window.request_animation_frame();
        }

        let live_ms = if let Some(d) = pin.freeze {
            if let (Some(st), Some(now)) = (self.started_at, pin.now_ms) {
                (now - st).max(0) as f64
            } else {
                d.as_secs_f64() * 1000.0
            }
        } else if let Some(st) = self.started_at {
            (pin.now_ms.unwrap_or_else(current_epoch_ms) - st).max(0) as f64
        } else {
            started.elapsed().as_secs_f64() * 1000.0
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let status_el: AnyElement = match self.status {
            ToolCallStatus::Running => {
                let mut sp = Spinner::new().size(px(13.)).color(look.muted);
                if let Some(d) = pin.freeze {
                    sp = sp.freeze_motion_at(d);
                }
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(sp)
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(format_ms(live_ms, true)),
                    )
                    .into_any_element()
            }
            ToolCallStatus::Success => div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icon_ok_check(look.ok))
                .when_some(self.duration, |d, ms| {
                    d.child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(format_ms(ms, false)),
                    )
                })
                .into_any_element(),
            ToolCallStatus::Error => div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(icon_error(look.red))
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.red)
                        .whitespace_nowrap()
                        .child("Failed"),
                )
                .into_any_element(),
        };

        let status_word = match self.status {
            ToolCallStatus::Running => "running",
            ToolCallStatus::Success => "success",
            ToolCallStatus::Error => "failed",
        };

        let header_focus_click = header_focus.clone();
        let st_click = state.clone();
        let st_key = state.clone();
        let cb_click = self.on_open_change.clone();
        let cb_key = self.on_open_change.clone();
        let hover_bg = look.hover;

        let icon_tile = div()
            .flex_none()
            .size(px(26.))
            .rounded(px(7.))
            .bg(look.tile)
            .shadow(look.inset_line.clone())
            .flex()
            .items_center()
            .justify_center()
            .child(icon_tool(self.icon, look.text, px(14.)));

        let name_el = div()
            .flex_none()
            .max_w(relative(0.55))
            .font_family(theme.font_mono.clone())
            .text_size(px(12.5))
            .line_height(px(18.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.ink)
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(self.name.clone());

        let summary_el = if let Some(summary) = self.summary.clone() {
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(look.text)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(summary)
        } else {
            div().flex_1().min_w_0()
        };

        let header = div()
            .id(ElementId::from((self.id.clone(), "head")))
            .role(Role::Button)
            .aria_label(format!("{} ({status_word})", self.name))
            .test_support()
            .track_focus(&header_focus)
            .w_full()
            .min_h(px(44.))
            .pt(px(8.))
            .pr(px(10.))
            .pb(px(8.))
            .pl(px(9.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor(CursorStyle::PointingHand)
            .hover(move |s| s.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                header_focus_click.focus(window, cx);
                let next = !effective_open;
                if !is_controlled {
                    st_click.update(cx, |s, cx| {
                        s.inner_open = next;
                        s.user_toggled = true;
                        cx.notify();
                    });
                }
                if let Some(cb) = &cb_click {
                    cb(next, window, cx);
                }
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let key = ev.keystroke.key.as_str();
                if key == "enter" || key == "space" || key == " " {
                    cx.stop_propagation();
                    let next = !effective_open;
                    if !is_controlled {
                        st_key.update(cx, |s, cx| {
                            s.inner_open = next;
                            s.user_toggled = true;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &cb_key {
                        cb(next, window, cx);
                    }
                }
            })
            .child(icon_tile)
            .child(name_el)
            .child(summary_el)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(status_el)
                    .child(icon_chevron(look.muted, effective_open)),
            );

        let body_el = effective_open.then(|| {
            let mut sections = div()
                .w_full()
                .border_t_1()
                .border_color(look.line)
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(12.));

            if let Some(err) = &self.error {
                let retry_btn = self.on_retry.clone().map(|cb| {
                    let rf_click = retry_focus.clone();
                    let h_bg = look.hover;
                    div()
                        .id(ElementId::from((self.id.clone(), "retry")))
                        .role(Role::Button)
                        .aria_label("Retry")
                        .test_support()
                        .track_focus(&retry_focus)
                        .flex_none()
                        .h(px(26.))
                        .pl(px(8.))
                        .pr(px(10.))
                        .rounded(look.retry_radius)
                        .bg(look.bg)
                        .shadow(look.retry_shadow.clone())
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
                            rf_click.focus(window, cx);
                            cb(window, cx);
                        })
                        .child(icon_retry(look.ink))
                        .child("Retry")
                });

                sections = sections.child(
                    div()
                        .id(ElementId::from((self.id.clone(), "error-banner")))
                        .role(Role::Status)
                        .aria_label(err.clone())
                        .w_full()
                        .pt(px(9.))
                        .pr(px(10.))
                        .pb(px(9.))
                        .pl(px(11.))
                        .rounded(look.code_radius)
                        .bg(look.red_bg)
                        .shadow(look.inset_red_line.clone())
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icon_error(look.red))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.red)
                                .child(err.clone()),
                        )
                        .when_some(retry_btn, |d, btn| d.child(btn)),
                );
            }

            if let Some(args) = &self.args {
                sections = sections.child(render_code_section(CodeSectionCtx {
                    card_id: &self.id,
                    slot: CopySlot::Args,
                    title: "Arguments",
                    raw: args.as_ref(),
                    max_code_height: self.max_code_height,
                    expanded: args_expanded,
                    copied: args_copied,
                    font_mono: &theme.font_mono,
                    look: &look,
                    state: &state,
                    copy_focus: args_copy_focus,
                    toggle_focus: args_toggle_focus,
                }));
            }

            if let Some(result) = &self.result {
                sections = sections.child(render_code_section(CodeSectionCtx {
                    card_id: &self.id,
                    slot: CopySlot::Result,
                    title: "Result",
                    raw: result.as_ref(),
                    max_code_height: self.max_code_height,
                    expanded: result_expanded,
                    copied: result_copied,
                    font_mono: &theme.font_mono,
                    look: &look,
                    state: &state,
                    copy_focus: result_copy_focus,
                    toggle_focus: result_toggle_focus,
                }));
            } else if is_running {
                sections = sections.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Result"),
                        )
                        .child(
                            div()
                                .w_full()
                                .py(px(10.))
                                .px(px(12.))
                                .rounded(look.code_radius)
                                .bg(look.code)
                                .shadow(look.inset_line.clone())
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.muted)
                                .child("Waiting for result\u{2026}"),
                        ),
                );
            }

            if self.args.is_none()
                && self.result.is_none()
                && self.error.is_none()
                && self.status == ToolCallStatus::Success
            {
                sections = sections.child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child("No arguments or result."),
                );
            }

            sections
        });

        let mut card = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.name)
            .w_full()
            .rounded(look.card_radius)
            .bg(look.bg)
            .shadow(look.card_shadow)
            .overflow_hidden()
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(header)
            .when_some(body_el, |d, b| d.child(b));

        if let Some(w) = self.width {
            card = card.w(w);
        }

        card
    }
}

// --- ToolCallGroup -----------------------------------------------------------

/// Computed header summary for a [`ToolCallGroup`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GroupSummary {
    pub title: String,
    pub running: bool,
    pub failed: usize,
    pub total_duration: Option<f64>,
    pub stacked_icons: Vec<ToolCallIcon>,
}

pub(crate) fn summarize_group(
    cards: &[ToolCallCard],
    label: Option<&str>,
    running_label: Option<&str>,
    duration_override: Option<f64>,
) -> GroupSummary {
    let running = cards.iter().any(|c| c.status == ToolCallStatus::Running);
    let failed = cards
        .iter()
        .filter(|c| c.status == ToolCallStatus::Error)
        .count();
    let total_duration = if let Some(d) = duration_override {
        Some(d)
    } else if !cards.is_empty() && cards.iter().all(|c| c.duration.is_some()) {
        Some(cards.iter().filter_map(|c| c.duration).sum())
    } else {
        None
    };

    let title = if running {
        running_label.unwrap_or("Using tools\u{2026}").to_owned()
    } else if let Some(l) = label {
        l.to_owned()
    } else {
        let count = format_grouped(cards.len() as u64);
        let noun = if cards.len() == 1 { "tool" } else { "tools" };
        format!("Used {count} {noun}")
    };

    let start = cards.len().saturating_sub(3);
    let stacked_icons = cards[start..].iter().map(|c| c.icon).collect();

    GroupSummary {
        title,
        running,
        failed,
        total_duration,
        stacked_icons,
    }
}

struct GroupState {
    initialized: bool,
    inner_open: bool,
    head_focus: FocusHandle,
}

impl GroupState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            initialized: false,
            inner_open: false,
            head_focus: cx.focus_handle(),
        }
    }
}

/// Collapsible summary wrapper for a list of [`ToolCallCard`] invocations.
#[derive(IntoElement)]
pub struct ToolCallGroup {
    id: ElementId,
    cards: Vec<ToolCallCard>,
    label: Option<SharedString>,
    running_label: Option<SharedString>,
    duration: Option<f64>,
    default_open: bool,
    open: Option<bool>,
    on_open_change: Option<OpenChangeHandler>,
    width: Option<Pixels>,
}

impl ToolCallGroup {
    pub fn new(id: impl Into<ElementId>, cards: impl IntoIterator<Item = ToolCallCard>) -> Self {
        Self {
            id: id.into(),
            cards: cards.into_iter().collect(),
            label: None,
            running_label: None,
            duration: None,
            default_open: false,
            open: None,
            on_open_change: None,
            width: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let l = label.into();
        self.label = (!l.is_empty()).then_some(l);
        self
    }

    pub fn running_label(mut self, label: impl Into<SharedString>) -> Self {
        let l = label.into();
        self.running_label = (!l.is_empty()).then_some(l);
        self
    }

    pub fn duration(mut self, ms: f64) -> Self {
        self.duration = Some(ms);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn on_open_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
}

impl RenderOnce for ToolCallGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let is_controlled = self.open.is_some();

        let state: Entity<GroupState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "group-state")),
            cx,
            |_, cx| GroupState::new(cx),
        );

        let (inner_open, head_focus) = state.update(cx, |s, _| {
            if !s.initialized {
                s.inner_open = self.default_open;
                s.initialized = true;
            }
            (s.inner_open, s.head_focus.clone())
        });
        let effective_open = self.open.unwrap_or(inner_open);

        let summary = summarize_group(
            &self.cards,
            self.label.as_deref(),
            self.running_label.as_deref(),
            self.duration,
        );

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let mut stack = div().flex_none().flex().items_center();
        for (i, icon) in summary.stacked_icons.iter().copied().enumerate() {
            stack = stack.child(
                div()
                    .flex_none()
                    .size(px(24.))
                    .rounded(px(7.))
                    .bg(look.tile)
                    .shadow(look.stack_tile_shadow.clone())
                    .when(i > 0, |d| d.ml(px(-5.)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon_tool(icon, look.text, px(13.))),
            );
        }

        let head_focus_click = head_focus.clone();
        let st_click = state.clone();
        let st_key = state.clone();
        let cb_click = self.on_open_change.clone();
        let cb_key = self.on_open_change.clone();
        let hover_bg = look.hover;

        let title_row = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(summary.title.clone()),
            )
            .when(!summary.running && summary.failed > 0, |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.red)
                        .whitespace_nowrap()
                        .child(format!("\u{00b7} {} failed", summary.failed)),
                )
            })
            .when(!summary.running, |d| {
                d.when_some(summary.total_duration, |d, ms| {
                    d.child(
                        div()
                            .flex_none()
                            .font(tnum_font.clone())
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(format!("\u{00b7} {}", format_ms(ms, false))),
                    )
                })
            });

        let head = div()
            .id(ElementId::from((self.id.clone(), "head")))
            .role(Role::Button)
            .aria_label(summary.title.clone())
            .test_support()
            .track_focus(&head_focus)
            .w_full()
            .min_h(px(36.))
            .pt(px(4.))
            .pr(px(10.))
            .pb(px(4.))
            .pl(px(5.))
            .rounded(look.group_radius)
            .flex()
            .items_center()
            .gap(px(9.))
            .cursor(CursorStyle::PointingHand)
            .hover(move |s| s.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                head_focus_click.focus(window, cx);
                let next = !effective_open;
                if !is_controlled {
                    st_click.update(cx, |s, cx| {
                        s.inner_open = next;
                        cx.notify();
                    });
                }
                if let Some(cb) = &cb_click {
                    cb(next, window, cx);
                }
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let key = ev.keystroke.key.as_str();
                if key == "enter" || key == "space" || key == " " {
                    cx.stop_propagation();
                    let next = !effective_open;
                    if !is_controlled {
                        st_key.update(cx, |s, cx| {
                            s.inner_open = next;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &cb_key {
                        cb(next, window, cx);
                    }
                }
            })
            .child(stack)
            .child(title_row)
            .child(icon_chevron(look.muted, effective_open));

        let list_el = effective_open.then(|| {
            let mut list = div().w_full().pt(px(8.)).flex().flex_col().gap(px(8.));
            for card in self.cards {
                list = list.child(card);
            }
            list
        });

        let mut root = div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(summary.title)
            .w_full()
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(head)
            .when_some(list_el, |d, list| d.child(list));

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root
    }
}

// --- Vector icons (exact 16×16 / 14×14 stroke primitives) --------------------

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

fn icon_tool(icon: ToolCallIcon, color: Hsla, sz: Pixels) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let sw = b.size.width * (1.45 / 16.0);
            match icon {
                ToolCallIcon::Wrench => {
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p(10.0, 4.0));
                    pb.line_to(p(12.0, 6.0));
                    pb.line_to(p(13.6, 4.4));
                    pb.line_to(p(13.6, 6.8));
                    pb.line_to(p(11.6, 8.8));
                    pb.line_to(p(9.2, 8.8));
                    pb.line_to(p(4.4, 13.6));
                    pb.line_to(p(2.4, 11.6));
                    pb.line_to(p(7.2, 6.8));
                    pb.line_to(p(7.2, 4.4));
                    pb.line_to(p(9.2, 2.4));
                    pb.line_to(p(11.6, 2.4));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                }
                ToolCallIcon::Globe => {
                    let r = b.size.width * (5.5 / 16.0);
                    stroke_circle(b.center(), r, sw, color, window);
                    let mut eq = PathBuilder::stroke(sw);
                    eq.move_to(p(2.5, 8.0));
                    eq.line_to(p(13.5, 8.0));
                    if let Ok(path) = eq.build() {
                        window.paint_path(path, color);
                    }
                    let rx = b.size.width * (2.6 / 16.0);
                    let ry = r;
                    let mut mer = PathBuilder::stroke(sw);
                    mer.move_to(p(8.0, 2.5));
                    mer.arc_to(point(rx, ry), px(0.), false, true, p(8.0, 13.5));
                    mer.arc_to(point(rx, ry), px(0.), false, true, p(8.0, 2.5));
                    if let Ok(path) = mer.build() {
                        window.paint_path(path, color);
                    }
                }
                ToolCallIcon::Database => {
                    let rx = b.size.width * (4.8 / 16.0);
                    let ry = b.size.height * (1.8 / 16.0);
                    let mut top = PathBuilder::stroke(sw);
                    top.move_to(p(3.2, 4.2));
                    top.arc_to(point(rx, ry), px(0.), false, true, p(12.8, 4.2));
                    top.arc_to(point(rx, ry), px(0.), false, true, p(3.2, 4.2));
                    if let Ok(path) = top.build() {
                        window.paint_path(path, color);
                    }
                    let mut body = PathBuilder::stroke(sw);
                    body.move_to(p(3.2, 4.2));
                    body.line_to(p(3.2, 11.8));
                    body.arc_to(point(rx, ry), px(0.), false, false, p(12.8, 11.8));
                    body.line_to(p(12.8, 4.2));
                    if let Ok(path) = body.build() {
                        window.paint_path(path, color);
                    }
                    let mut mid = PathBuilder::stroke(sw);
                    mid.move_to(p(3.2, 8.0));
                    mid.arc_to(point(rx, ry), px(0.), false, false, p(12.8, 8.0));
                    if let Ok(path) = mid.build() {
                        window.paint_path(path, color);
                    }
                }
                ToolCallIcon::Search => {
                    let r = b.size.width * (4.4 / 16.0);
                    stroke_circle(p(7.0, 7.0), r, sw, color, window);
                    let mut handle = PathBuilder::stroke(sw);
                    handle.move_to(p(10.3, 10.3));
                    handle.line_to(p(13.6, 13.6));
                    if let Ok(path) = handle.build() {
                        window.paint_path(path, color);
                    }
                }
                ToolCallIcon::File => {
                    let mut doc = PathBuilder::stroke(sw);
                    doc.move_to(p(3.8, 2.2));
                    doc.line_to(p(9.4, 2.2));
                    doc.line_to(p(12.4, 5.2));
                    doc.line_to(p(12.4, 13.8));
                    doc.line_to(p(3.8, 13.8));
                    doc.close();
                    if let Ok(path) = doc.build() {
                        window.paint_path(path, color);
                    }
                    let mut fold = PathBuilder::stroke(sw);
                    fold.move_to(p(9.4, 2.2));
                    fold.line_to(p(9.4, 5.2));
                    fold.line_to(p(12.4, 5.2));
                    if let Ok(path) = fold.build() {
                        window.paint_path(path, color);
                    }
                }
                ToolCallIcon::Terminal => {
                    let mut prompt = PathBuilder::stroke(sw);
                    prompt.move_to(p(3.2, 5.2));
                    prompt.line_to(p(6.8, 8.2));
                    prompt.line_to(p(3.2, 11.2));
                    if let Ok(path) = prompt.build() {
                        window.paint_path(path, color);
                    }
                    let mut bar = PathBuilder::stroke(sw);
                    bar.move_to(p(8.2, 11.2));
                    bar.line_to(p(13.0, 11.2));
                    if let Ok(path) = bar.build() {
                        window.paint_path(path, color);
                    }
                }
                ToolCallIcon::Mail => {
                    let mut rect = PathBuilder::stroke(sw);
                    rect.move_to(p(2.4, 3.8));
                    rect.line_to(p(13.6, 3.8));
                    rect.line_to(p(13.6, 12.2));
                    rect.line_to(p(2.4, 12.2));
                    rect.close();
                    if let Ok(path) = rect.build() {
                        window.paint_path(path, color);
                    }
                    let mut flap = PathBuilder::stroke(sw);
                    flap.move_to(p(2.6, 4.4));
                    flap.line_to(p(8.0, 8.6));
                    flap.line_to(p(13.4, 4.4));
                    if let Ok(path) = flap.build() {
                        window.paint_path(path, color);
                    }
                }
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_ok_check(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.6 / 14.0));
            pb.move_to(p(2.8, 7.3));
            pb.line_to(p(5.7, 10.2));
            pb.line_to(p(11.3, 4.2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_error(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.4 / 14.0);
            stroke_circle(b.center(), b.size.width * (5.4 / 14.0), sw, color, window);
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(7.0, 4.3));
            stem.line_to(p(7.0, 7.6));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            paint_circle(p(7.0, 9.7), b.size.width * (0.8 / 14.0), color, window);
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_chevron(color: Hsla, open: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 14.0));
            if open {
                pb.move_to(p(3.6, 8.6));
                pb.line_to(p(7.0, 5.2));
                pb.line_to(p(10.4, 8.6));
            } else {
                pb.move_to(p(3.6, 5.4));
                pb.line_to(p(7.0, 8.8));
                pb.line_to(p(10.4, 5.4));
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_retry(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.4 / 12.0);
            let r = b.size.width * (4.1 / 12.0);
            let radii = point(r, r);
            let mut arc = PathBuilder::stroke(sw);
            arc.move_to(p(9.9, 6.0));
            arc.arc_to(radii, px(0.), true, true, p(6.0, 1.9));
            if let Ok(path) = arc.build() {
                window.paint_path(path, color);
            }
            let mut arrow = PathBuilder::stroke(sw);
            arrow.move_to(p(4.4, 0.9));
            arrow.line_to(p(6.4, 2.0));
            arrow.line_to(p(4.7, 3.6));
            if let Ok(path) = arrow.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_copy(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let sx = b.size.width / 16.;
            let sy = b.size.height / 16.;
            let p = |x: f32, y: f32| point(b.left() + sx * x, b.top() + sy * y);
            let sw = sx * 1.45;
            let rect_bounds = Bounds::new(p(5.5, 5.5), size(sx * 8.5, sy * 8.5));
            let r = sx * 2.;
            let radii = point(r, r);
            let (l, t, rt, bt) = (
                rect_bounds.left(),
                rect_bounds.top(),
                rect_bounds.right(),
                rect_bounds.bottom(),
            );
            let mut front = PathBuilder::stroke(sw);
            front.move_to(point(l + r, t));
            front.line_to(point(rt - r, t));
            front.arc_to(radii, px(0.), false, true, point(rt, t + r));
            front.line_to(point(rt, bt - r));
            front.arc_to(radii, px(0.), false, true, point(rt - r, bt));
            front.line_to(point(l + r, bt));
            front.arc_to(radii, px(0.), false, true, point(l, bt - r));
            front.line_to(point(l, t + r));
            front.arc_to(radii, px(0.), false, true, point(l + r, t));
            front.close();
            if let Ok(path) = front.build() {
                window.paint_path(path, color);
            }
            let r2 = sx * 1.5;
            let radii2 = point(r2, r2);
            let mut back = PathBuilder::stroke(sw);
            back.move_to(p(10.5, 3.75));
            back.line_to(p(10.5, 3.5));
            back.arc_to(radii2, px(0.), false, false, p(9., 2.));
            back.line_to(p(3.5, 2.));
            back.arc_to(radii2, px(0.), false, false, p(2., 3.5));
            back.line_to(p(2., 9.));
            back.arc_to(radii2, px(0.), false, false, p(3.5, 10.5));
            back.line_to(p(3.75, 10.5));
            if let Ok(path) = back.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_check_sm(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 14.0));
            pb.move_to(p(2.8, 7.3));
            pb.line_to(p(5.7, 10.2));
            pb.line_to(p(11.3, 4.2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}
