//! riff-uiux `ReviewCenter`: focused human-in-the-loop review workspace with
//! risk/SLA-sorted queue, filter pills, diff/plan/field proposal viewer,
//! inline amber flagged spans with `"Agent's note"` popovers, inline edit &
//! reject reason flows, undo stack, and keyboard shortcuts.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::base::input::{
    Input, InputAccessibility, InputEditorStyle, InputEvent, InputState, Textarea, TextareaState,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, CursorStyle, Edges, ElementId, Entity,
    FocusHandle, Focusable, FontWeight, HighlightStyle, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, ParentElement as _, PathBuilder, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, Subscription,
    TestSupportExt as _, Window, canvas, deferred, div, font, point, px,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    ACTIONS_MIN_H, DEFAULT_WIDTH, Look, MEDIUM_BP, NARROW_BP, NARROW_QUEUE_MAX_H, PANE_HEIGHT,
    PROGRESS_W, QUEUE_ROW_H, QUEUE_W_MED, QUEUE_W_WIDE, avatar_tone,
};

const DEFAULT_SLA_MS: i64 = 15 * 60 * 1000;
const DEFAULT_LOW_CONFIDENCE: f32 = 0.7;
const DEFAULT_REASONS: [&str; 4] = ["Wrong info", "Tone", "Not allowed", "Other"];

/// Risk tier for a [`ReviewItem`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewRisk {
    High,
    Medium,
    #[default]
    Low,
}

impl ReviewRisk {
    pub(crate) fn rank(self) -> u8 {
        match self {
            Self::High => 0,
            Self::Medium => 1,
            Self::Low => 2,
        }
    }
}

/// Queue ordering strategy for [`ReviewCenter`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewOrder {
    #[default]
    Risk,
    Oldest,
    Given,
}

/// Active queue filter pill in [`ReviewCenter`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewFilter {
    #[default]
    All,
    HighRisk,
    Unsure,
}

/// Active interaction mode of the sticky actions bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewMode {
    #[default]
    View,
    Reject,
    Edit,
}

/// Presentation format of [`ReviewItem::body`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewBodyFormat {
    #[default]
    Text,
    Code,
}

/// SLA wait urgency bucket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlaTier {
    Normal,
    Near,
    Over,
}

/// One key/value field displayed in a proposal (editable in [`ReviewMode::Edit`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewField {
    pub label: SharedString,
    pub value: SharedString,
}

impl ReviewField {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// An inline flagged phrase with an `"Agent's note"` tooltip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewFlag {
    pub text: SharedString,
    pub note: SharedString,
    pub source: Option<SharedString>,
}

impl ReviewFlag {
    pub fn new(text: impl Into<SharedString>, note: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            note: note.into(),
            source: None,
        }
    }

    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        let s = source.into();
        self.source = (!s.is_empty()).then_some(s);
        self
    }
}

/// One file diff entry inside a code-change proposal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewFile {
    pub path: SharedString,
    pub added: Option<u32>,
    pub removed: Option<u32>,
    pub diff: Option<SharedString>,
    pub start: Option<u32>,
}

impl ReviewFile {
    pub fn new(path: impl Into<SharedString>) -> Self {
        Self {
            path: path.into(),
            added: None,
            removed: None,
            diff: None,
            start: None,
        }
    }

    pub fn added(mut self, count: u32) -> Self {
        self.added = Some(count);
        self
    }

    pub fn removed(mut self, count: u32) -> Self {
        self.removed = Some(count);
        self
    }

    pub fn diff(mut self, diff: impl Into<SharedString>) -> Self {
        self.diff = Some(diff.into());
        self
    }

    pub fn start(mut self, line: u32) -> Self {
        self.start = Some(line);
        self
    }
}

/// One numbered execution step inside a plan proposal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewStep {
    pub title: SharedString,
    pub tool: Option<SharedString>,
    pub icon: Option<SharedString>,
    pub detail: Option<SharedString>,
}

impl ReviewStep {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            tool: None,
            icon: None,
            detail: None,
        }
    }

    pub fn tool(mut self, tool: impl Into<SharedString>) -> Self {
        let t = tool.into();
        self.tool = (!t.is_empty()).then_some(t);
        self
    }

    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        let i = icon.into();
        self.icon = (!i.is_empty()).then_some(i);
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }
}

/// One reference link shown in the proposal's sources footer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewSource {
    pub label: SharedString,
    pub href: Option<SharedString>,
}

impl ReviewSource {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            href: None,
        }
    }

    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        let h = href.into();
        self.href = (!h.is_empty()).then_some(h);
        self
    }
}

/// One item waiting in [`ReviewCenter`].
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewItem {
    pub id: SharedString,
    pub title: SharedString,
    pub item_type: SharedString,
    pub agent: SharedString,
    pub model: Option<SharedString>,
    pub risk: ReviewRisk,
    pub confidence: Option<f32>,
    /// Epoch milliseconds when this item entered the queue.
    pub created_at: i64,
    pub reasoning: Option<SharedString>,
    pub fields: Vec<ReviewField>,
    pub body: Option<SharedString>,
    pub body_label: Option<SharedString>,
    pub body_format: ReviewBodyFormat,
    pub files: Vec<ReviewFile>,
    pub steps: Vec<ReviewStep>,
    pub flags: Vec<ReviewFlag>,
    pub sources: Vec<ReviewSource>,
}

impl ReviewItem {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        item_type: impl Into<SharedString>,
        agent: impl Into<SharedString>,
        created_at: i64,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            item_type: item_type.into(),
            agent: agent.into(),
            model: None,
            risk: ReviewRisk::Low,
            confidence: None,
            created_at,
            reasoning: None,
            fields: Vec::new(),
            body: None,
            body_label: None,
            body_format: ReviewBodyFormat::Text,
            files: Vec::new(),
            steps: Vec::new(),
            flags: Vec::new(),
            sources: Vec::new(),
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn risk(mut self, risk: ReviewRisk) -> Self {
        self.risk = risk;
        self
    }

    pub fn confidence(mut self, confidence: f32) -> Self {
        self.confidence = Some(confidence);
        self
    }

    pub fn reasoning(mut self, reasoning: impl Into<SharedString>) -> Self {
        let r = reasoning.into();
        self.reasoning = (!r.is_empty()).then_some(r);
        self
    }

    pub fn fields(mut self, fields: impl IntoIterator<Item = ReviewField>) -> Self {
        self.fields = fields.into_iter().collect();
        self
    }

    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn body_label(mut self, label: impl Into<SharedString>) -> Self {
        let l = label.into();
        self.body_label = (!l.is_empty()).then_some(l);
        self
    }

    pub fn body_format(mut self, format: ReviewBodyFormat) -> Self {
        self.body_format = format;
        self
    }

    pub fn files(mut self, files: impl IntoIterator<Item = ReviewFile>) -> Self {
        self.files = files.into_iter().collect();
        self
    }

    pub fn steps(mut self, steps: impl IntoIterator<Item = ReviewStep>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    pub fn flags(mut self, flags: impl IntoIterator<Item = ReviewFlag>) -> Self {
        self.flags = flags.into_iter().collect();
        self
    }

    pub fn sources(mut self, sources: impl IntoIterator<Item = ReviewSource>) -> Self {
        self.sources = sources.into_iter().collect();
        self
    }

    pub fn is_editable(&self) -> bool {
        self.body.is_some() || !self.fields.is_empty()
    }
}

/// Edited field/body values submitted when approving from [`ReviewMode::Edit`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewEdits {
    pub body: Option<SharedString>,
    pub fields: Vec<ReviewField>,
}

/// Kind of recorded review decision (also used for undo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewDecisionKind {
    Approved,
    Edited,
    Rejected,
}

/// Decision record pushed to the undo stack and delivered to [`ReviewCenter::on_undo`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewDecision {
    pub item_id: SharedString,
    pub kind: ReviewDecisionKind,
    pub reason: Option<SharedString>,
    pub edits: Option<ReviewEdits>,
}

pub type ApproveHandler =
    Rc<dyn Fn(&ReviewItem, Option<&ReviewEdits>, &mut Window, &mut App) + 'static>;
pub type RejectHandler = Rc<dyn Fn(&ReviewItem, &str, &mut Window, &mut App) + 'static>;
pub type SkipHandler = Rc<dyn Fn(&ReviewItem, &mut Window, &mut App) + 'static>;
pub type UndoHandler = Rc<dyn Fn(&ReviewDecision, &mut Window, &mut App) + 'static>;
pub type SelectHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Deterministic overrides for stories and snapshot tests.
#[derive(Clone, Debug, Default)]
pub struct ReviewCenterPin {
    pub selected_id: Option<SharedString>,
    pub filter: Option<ReviewFilter>,
    pub mode: Option<ReviewMode>,
    pub open_flag: Option<usize>,
}

/* ---------- Pure helpers (tested directly) ---------- */

/// Formats wait duration from milliseconds (`<1m`, `4m`, `2h`, `3d`).
pub fn format_wait(ms: i64) -> String {
    let clamped = ms.max(0);
    let secs = clamped / 1000;
    if secs < 60 {
        return "<1m".to_owned();
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins}m");
    }
    let hrs = mins / 60;
    if hrs < 24 {
        return format!("{hrs}h");
    }
    format!("{}d", hrs / 24)
}

/// Classifies wait age relative to SLA (`>=75%` Near, `>=100%` Over).
pub fn sla_tier(age_ms: i64, sla_ms: i64) -> SlaTier {
    if sla_ms <= 0 || age_ms <= 0 {
        return SlaTier::Normal;
    }
    if age_ms >= sla_ms {
        SlaTier::Over
    } else if age_ms * 4 >= sla_ms * 3 {
        SlaTier::Near
    } else {
        SlaTier::Normal
    }
}

/// Returns ordered item indices for remaining items, placing skipped items at the end.
pub(crate) fn sort_queue_indices(
    items: &[ReviewItem],
    decided: &HashSet<SharedString>,
    skipped: &[SharedString],
    order: ReviewOrder,
) -> Vec<usize> {
    let mut active: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| !decided.contains(&item.id))
        .map(|(i, _)| i)
        .collect();

    active.sort_by(|&a, &b| {
        let ia = &items[a];
        let ib = &items[b];
        let skip_a = skipped.iter().position(|id| id == &ia.id);
        let skip_b = skipped.iter().position(|id| id == &ib.id);
        match (skip_a, skip_b) {
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(pa), Some(pb)) => return pa.cmp(&pb),
            (None, None) => {}
        }
        match order {
            ReviewOrder::Risk => ia
                .risk
                .rank()
                .cmp(&ib.risk.rank())
                .then_with(|| ia.created_at.cmp(&ib.created_at))
                .then_with(|| a.cmp(&b)),
            ReviewOrder::Oldest => ia.created_at.cmp(&ib.created_at).then_with(|| a.cmp(&b)),
            ReviewOrder::Given => a.cmp(&b),
        }
    });
    active
}

pub(crate) fn matches_filter(item: &ReviewItem, filter: ReviewFilter, low_confidence: f32) -> bool {
    match filter {
        ReviewFilter::All => true,
        ReviewFilter::HighRisk => item.risk == ReviewRisk::High,
        ReviewFilter::Unsure => item.confidence.is_some_and(|c| c < low_confidence),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiffLineKind {
    Context,
    Add,
    Del,
    Hunk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiffRow {
    pub kind: DiffLineKind,
    pub line_no: Option<u32>,
    pub text: String,
}

/// Parses a unified diff snippet into numbered rows.
pub(crate) fn parse_unified_diff(diff: &str, start_line: u32) -> Vec<DiffRow> {
    let mut rows = Vec::new();
    let mut line_no = start_line.max(1);
    for raw in diff.lines() {
        if raw.starts_with("@@") {
            if let Some(next_start) = parse_hunk_new_start(raw) {
                line_no = next_start;
            }
            rows.push(DiffRow {
                kind: DiffLineKind::Hunk,
                line_no: None,
                text: raw.to_owned(),
            });
        } else if let Some(rest) = raw.strip_prefix('+') {
            rows.push(DiffRow {
                kind: DiffLineKind::Add,
                line_no: Some(line_no),
                text: rest.to_owned(),
            });
            line_no += 1;
        } else if let Some(rest) = raw.strip_prefix('-') {
            rows.push(DiffRow {
                kind: DiffLineKind::Del,
                line_no: None,
                text: rest.to_owned(),
            });
        } else {
            let text = raw.strip_prefix(' ').unwrap_or(raw);
            rows.push(DiffRow {
                kind: DiffLineKind::Context,
                line_no: Some(line_no),
                text: text.to_owned(),
            });
            line_no += 1;
        }
    }
    rows
}

fn parse_hunk_new_start(hunk: &str) -> Option<u32> {
    let plus_pos = hunk.find('+')?;
    let after = &hunk[plus_pos + 1..];
    let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u32>().ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiffTok {
    Plain,
    Kw,
    Str,
    Type,
    Fn,
    Com,
}

/// Lightweight tokenizer producing `kw`/`str`/`type`/`fn`/`com` tokens for diff lines.
pub(crate) fn tokenize_diff_line(text: &str) -> Vec<(DiffTok, String)> {
    const KWS: &[&str] = &[
        "async",
        "await",
        "const",
        "let",
        "var",
        "return",
        "if",
        "else",
        "for",
        "while",
        "fn",
        "pub",
        "let",
        "mut",
        "match",
        "import",
        "from",
        "export",
        "default",
        "function",
        "throw",
        "new",
        "try",
        "catch",
        "type",
        "interface",
        "true",
        "false",
        "null",
        "undefined",
        "def",
        "class",
        "in",
        "of",
        "as",
    ];
    let bytes = text.as_bytes();
    let mut out: Vec<(DiffTok, String)> = Vec::new();
    let mut i = 0;

    let push = |out: &mut Vec<(DiffTok, String)>, tok: DiffTok, slice: &str| {
        if slice.is_empty() {
            return;
        }
        if let Some((prev_tok, prev_s)) = out.last_mut()
            && *prev_tok == tok
        {
            prev_s.push_str(slice);
        } else {
            out.push((tok, slice.to_owned()));
        }
    };

    while i < bytes.len() {
        let b = bytes[i];
        // Line comment `//` or `#`
        if (b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/')
            || (b == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()))
        {
            push(&mut out, DiffTok::Com, &text[i..]);
            break;
        }
        // Quoted string
        if matches!(b, b'"' | b'\'' | b'`') {
            let q = b;
            let mut end = i + 1;
            while end < bytes.len() {
                if bytes[end] == b'\\' {
                    end = (end + 2).min(bytes.len());
                    continue;
                }
                if bytes[end] == q {
                    end += 1;
                    break;
                }
                end += 1;
            }
            push(&mut out, DiffTok::Str, &text[i..end]);
            i = end;
            continue;
        }
        // Identifier
        if b.is_ascii_alphabetic() || b == b'_' {
            let mut end = i + 1;
            while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                end += 1;
            }
            let word = &text[i..end];
            let mut next = end;
            while next < bytes.len() && bytes[next].is_ascii_whitespace() {
                next += 1;
            }
            let tok = if KWS.contains(&word) {
                DiffTok::Kw
            } else if next < bytes.len() && bytes[next] == b'(' {
                DiffTok::Fn
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                && word.chars().any(|c| c.is_ascii_lowercase())
            {
                DiffTok::Type
            } else {
                DiffTok::Plain
            };
            push(&mut out, tok, word);
            i = end;
            continue;
        }
        let ch = text[i..].chars().next().unwrap();
        push(&mut out, DiffTok::Plain, &text[i..i + ch.len_utf8()]);
        i += ch.len_utf8();
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TextSegment<'a> {
    Plain(&'a str),
    Flagged { flag_idx: usize, text: &'a str },
}

/// Splits `text` into plain and earliest non-overlapping flagged spans.
pub(crate) fn split_flagged_spans<'a>(text: &'a str, flags: &[ReviewFlag]) -> Vec<TextSegment<'a>> {
    if text.is_empty() || flags.is_empty() {
        return if text.is_empty() {
            Vec::new()
        } else {
            vec![TextSegment::Plain(text)]
        };
    }

    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < text.len() {
        let rest = &text[pos..];
        let mut best: Option<(usize, usize, usize)> = None; // (rel_start, len, flag_idx)
        for (idx, flag) in flags.iter().enumerate() {
            if flag.text.is_empty() {
                continue;
            }
            if let Some(rel) = rest.find(flag.text.as_ref()) {
                let len = flag.text.len();
                let better = match best {
                    None => true,
                    Some((b_rel, b_len, _)) => rel < b_rel || (rel == b_rel && len > b_len),
                };
                if better {
                    best = Some((rel, len, idx));
                }
            }
        }
        if let Some((rel, len, flag_idx)) = best {
            if rel > 0 {
                out.push(TextSegment::Plain(&rest[..rel]));
            }
            out.push(TextSegment::Flagged {
                flag_idx,
                text: &rest[rel..rel + len],
            });
            pos += rel + len;
        } else {
            out.push(TextSegment::Plain(rest));
            break;
        }
    }
    out
}

pub(crate) fn step_has_flag(step: &ReviewStep, flags: &[ReviewFlag]) -> bool {
    flags.iter().any(|f| {
        !f.text.is_empty()
            && (step.title.contains(f.text.as_ref())
                || step
                    .detail
                    .as_ref()
                    .is_some_and(|d| d.contains(f.text.as_ref())))
    })
}

fn split_inline_words(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i > start {
            out.push(&s[start..i]);
        }
    }
    out
}

fn agent_initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.is_empty() {
        return "A".to_owned();
    }
    let mut out = String::new();
    for w in words.iter().take(2) {
        if let Some(ch) = w.chars().find(|c| c.is_alphanumeric()) {
            for up in ch.to_uppercase() {
                out.push(up);
            }
        }
    }
    if out.is_empty() { "A".to_owned() } else { out }
}

fn split_file_path(path: &str) -> (&str, &str) {
    if let Some(idx) = path.rfind('/') {
        (&path[..=idx], &path[idx + 1..])
    } else {
        ("", path)
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/* ---------- Internal State ---------- */

#[derive(Clone)]
struct UndoEntry {
    decision: ReviewDecision,
    was_skipped_at: Option<usize>,
}

struct ReviewState {
    filter: ReviewFilter,
    selected_id: Option<SharedString>,
    mode: ReviewMode,
    decided: HashSet<SharedString>,
    skipped: Vec<SharedString>,
    undo_stack: Vec<UndoEntry>,
    hovered_flag: Option<usize>,
    pinned_flag: Option<usize>,
    draft_item_id: Option<SharedString>,
    draft_fields: Vec<SharedString>,
    draft_body: SharedString,
    field_inputs: Vec<Entity<InputState>>,
    field_subs: Vec<Subscription>,
    body_editor: Entity<TextareaState>,
    _body_sub: Subscription,
    focus_handle: FocusHandle,
    root_width: Cell<Pixels>,
}

impl ReviewState {
    fn new(
        default_filter: ReviewFilter,
        default_selected: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let body_editor = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx)
                .soft_wrap(true)
                .auto_grow(3, 10);
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("Edit proposal body".into()))
                    .with_value_exposed(true),
            );
            s
        });
        let body_sub = cx.subscribe_in(
            &body_editor,
            window,
            |this, ed, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) && this.mode == ReviewMode::Edit {
                    this.draft_body = ed.read(cx).value();
                    cx.notify();
                }
            },
        );

        Self {
            filter: default_filter,
            selected_id: default_selected,
            mode: ReviewMode::View,
            decided: HashSet::new(),
            skipped: Vec::new(),
            undo_stack: Vec::new(),
            hovered_flag: None,
            pinned_flag: None,
            draft_item_id: None,
            draft_fields: Vec::new(),
            draft_body: SharedString::default(),
            field_inputs: Vec::new(),
            field_subs: Vec::new(),
            body_editor,
            _body_sub: body_sub,
            focus_handle: cx.focus_handle().tab_stop(true),
            root_width: Cell::new(DEFAULT_WIDTH),
        }
    }

    fn begin_edit(&mut self, item: &ReviewItem, window: &mut Window, cx: &mut Context<Self>) {
        if !item.is_editable() {
            return;
        }
        self.mode = ReviewMode::Edit;
        self.pinned_flag = None;
        self.hovered_flag = None;
        self.draft_item_id = Some(item.id.clone());
        self.draft_fields = item.fields.iter().map(|f| f.value.clone()).collect();
        self.draft_body = item.body.clone().unwrap_or_default();

        self.field_inputs.clear();
        self.field_subs.clear();
        for (idx, field) in item.fields.iter().enumerate() {
            let val = field.value.clone();
            let label = field.label.clone();
            let inp = cx.new(|cx| {
                let mut s = InputState::new(window, cx).default_value(val);
                s.set_accessibility(
                    InputAccessibility::new(Some(Role::TextInput))
                        .with_label(Some(label))
                        .with_value_exposed(true),
                );
                s
            });
            let sub = cx.subscribe_in(&inp, window, move |this, ed, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change)
                    && this.mode == ReviewMode::Edit
                    && let Some(slot) = this.draft_fields.get_mut(idx)
                {
                    *slot = ed.read(cx).value();
                    cx.notify();
                }
            });
            self.field_inputs.push(inp);
            self.field_subs.push(sub);
        }

        let body_val = self.draft_body.clone();
        self.body_editor.update(cx, |ed, cx| {
            ed.set_value(body_val, window, cx);
        });
        if let Some(first) = self.field_inputs.first() {
            first.update(cx, |s, cx| s.focus(window, cx));
        } else if item.body.is_some() {
            self.body_editor.update(cx, |s, cx| s.focus(window, cx));
        }
        cx.notify();
    }

    fn record_decision(
        &mut self,
        decision: ReviewDecision,
        next_selected: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let was_skipped_at = self.skipped.iter().position(|id| id == &decision.item_id);
        if let Some(pos) = was_skipped_at {
            self.skipped.remove(pos);
        }
        self.decided.insert(decision.item_id.clone());
        self.undo_stack.push(UndoEntry {
            decision,
            was_skipped_at,
        });
        self.mode = ReviewMode::View;
        self.hovered_flag = None;
        self.pinned_flag = None;
        self.selected_id = next_selected;
        cx.notify();
    }

    fn undo_last(&mut self, cx: &mut Context<Self>) -> Option<ReviewDecision> {
        let entry = self.undo_stack.pop()?;
        self.decided.remove(&entry.decision.item_id);
        if let Some(pos) = entry.was_skipped_at {
            let idx = pos.min(self.skipped.len());
            self.skipped.insert(idx, entry.decision.item_id.clone());
        }
        self.selected_id = Some(entry.decision.item_id.clone());
        self.mode = ReviewMode::View;
        self.hovered_flag = None;
        self.pinned_flag = None;
        cx.notify();
        Some(entry.decision)
    }
}

impl Focusable for ReviewState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/* ---------- Component ---------- */

/// Focused human-in-the-loop review workspace matching riff-uiux `ReviewCenter`.
#[derive(IntoElement)]
pub struct ReviewCenter {
    id: ElementId,
    items: Vec<ReviewItem>,
    title: SharedString,
    order: ReviewOrder,
    sla_ms: i64,
    low_confidence: f32,
    now: Option<i64>,
    filter: Option<ReviewFilter>,
    default_filter: ReviewFilter,
    selected: Option<SharedString>,
    default_selected: Option<SharedString>,
    reviewed_offset: usize,
    reasons: Vec<SharedString>,
    width: Option<Pixels>,
    on_approve: Option<ApproveHandler>,
    on_reject: Option<RejectHandler>,
    on_skip: Option<SkipHandler>,
    on_undo: Option<UndoHandler>,
    on_select: Option<SelectHandler>,
    pin: Option<ReviewCenterPin>,
}

impl ReviewCenter {
    pub fn new(id: impl Into<ElementId>, items: impl IntoIterator<Item = ReviewItem>) -> Self {
        Self {
            id: id.into(),
            items: items.into_iter().collect(),
            title: "Review".into(),
            order: ReviewOrder::Risk,
            sla_ms: DEFAULT_SLA_MS,
            low_confidence: DEFAULT_LOW_CONFIDENCE,
            now: None,
            filter: None,
            default_filter: ReviewFilter::All,
            selected: None,
            default_selected: None,
            reviewed_offset: 0,
            reasons: DEFAULT_REASONS.into_iter().map(Into::into).collect(),
            width: None,
            on_approve: None,
            on_reject: None,
            on_skip: None,
            on_undo: None,
            on_select: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn order(mut self, order: ReviewOrder) -> Self {
        self.order = order;
        self
    }

    pub fn sla_ms(mut self, sla_ms: i64) -> Self {
        self.sla_ms = sla_ms.max(1);
        self
    }

    pub fn low_confidence(mut self, threshold: f32) -> Self {
        self.low_confidence = threshold;
        self
    }

    pub fn now(mut self, now_ms: i64) -> Self {
        self.now = Some(now_ms);
        self
    }

    pub fn filter(mut self, filter: ReviewFilter) -> Self {
        self.filter = Some(filter);
        self
    }

    pub fn default_filter(mut self, filter: ReviewFilter) -> Self {
        self.default_filter = filter;
        self
    }

    pub fn selected(mut self, id: impl Into<SharedString>) -> Self {
        let s = id.into();
        self.selected = (!s.is_empty()).then_some(s);
        self
    }

    pub fn default_selected(mut self, id: impl Into<SharedString>) -> Self {
        let s = id.into();
        self.default_selected = (!s.is_empty()).then_some(s);
        self
    }

    pub fn reviewed_count(mut self, count: usize) -> Self {
        self.reviewed_offset = count;
        self
    }

    pub fn reject_reasons(
        mut self,
        reasons: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        let collected: Vec<SharedString> = reasons.into_iter().map(Into::into).collect();
        if !collected.is_empty() {
            self.reasons = collected;
        }
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_approve(
        mut self,
        handler: impl Fn(&ReviewItem, Option<&ReviewEdits>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_approve = Some(Rc::new(handler));
        self
    }

    pub fn on_reject(
        mut self,
        handler: impl Fn(&ReviewItem, &str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reject = Some(Rc::new(handler));
        self
    }

    pub fn on_skip(
        mut self,
        handler: impl Fn(&ReviewItem, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_skip = Some(Rc::new(handler));
        self
    }

    pub fn on_undo(
        mut self,
        handler: impl Fn(&ReviewDecision, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_undo = Some(Rc::new(handler));
        self
    }

    pub fn on_select(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ReviewCenterPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for ReviewCenter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let now_ms = self.now.unwrap_or_else(now_millis);

        let init_filter = self.default_filter;
        let init_selected = self.default_selected.clone();
        let state: Entity<ReviewState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |w, cx| {
                ReviewState::new(init_filter, init_selected, w, cx)
            });

        let (
            state_filter,
            state_selected,
            state_mode,
            decided,
            skipped,
            can_undo,
            hovered_flag,
            pinned_flag,
            measured_w,
            focus_handle,
        ) = {
            let s = state.read(cx);
            (
                s.filter,
                s.selected_id.clone(),
                s.mode,
                s.decided.clone(),
                s.skipped.clone(),
                !s.undo_stack.is_empty(),
                s.hovered_flag,
                s.pinned_flag,
                self.width.unwrap_or_else(|| s.root_width.get()),
                s.focus_handle.clone(),
            )
        };

        let active_filter = pin.filter.or(self.filter).unwrap_or(state_filter);
        let active_mode = pin.mode.unwrap_or(state_mode);
        let narrow = measured_w < NARROW_BP;
        let medium = !narrow && measured_w <= MEDIUM_BP;
        let queue_w = if medium { QUEUE_W_MED } else { QUEUE_W_WIDE };

        // Queue ordering & filter counts over all remaining items
        let remaining_indices = sort_queue_indices(&self.items, &decided, &skipped, self.order);
        let count_all = remaining_indices.len();
        let count_high = remaining_indices
            .iter()
            .filter(|&&i| self.items[i].risk == ReviewRisk::High)
            .count();
        let count_unsure = remaining_indices
            .iter()
            .filter(|&&i| {
                self.items[i]
                    .confidence
                    .is_some_and(|c| c < self.low_confidence)
            })
            .count();

        let visible_indices: Vec<usize> = remaining_indices
            .iter()
            .copied()
            .filter(|&i| matches_filter(&self.items[i], active_filter, self.low_confidence))
            .collect();

        let desired_sel = pin
            .selected_id
            .clone()
            .or_else(|| self.selected.clone())
            .or(state_selected);

        let active_idx: Option<usize> = desired_sel
            .as_ref()
            .and_then(|sel| {
                visible_indices
                    .iter()
                    .copied()
                    .find(|&i| &self.items[i].id == sel)
            })
            .or_else(|| visible_indices.first().copied());

        let active_item: Option<ReviewItem> = active_idx.map(|i| self.items[i].clone());
        let visible_pos: Option<usize> =
            active_idx.and_then(|idx| visible_indices.iter().position(|&v| v == idx));

        // Sync edit inputs when pinned into Edit mode or editor styles on every frame
        if let Some(item) = &active_item
            && active_mode == ReviewMode::Edit
        {
            let needs_init = state.read(cx).draft_item_id.as_ref() != Some(&item.id)
                || state.read(cx).field_inputs.len() != item.fields.len();
            if needs_init {
                state.update(cx, |s, cx| s.begin_edit(item, window, cx));
            }
            let editor_style = InputEditorStyle {
                foreground: look.ink,
                muted_foreground: look.muted,
                caret: look.ink,
                selection: look.focus.opacity(0.24),
                ..Default::default()
            };
            let (inputs, body_ed) = {
                let s = state.read(cx);
                (s.field_inputs.clone(), s.body_editor.clone())
            };
            for inp in &inputs {
                inp.update(cx, |ed, _| {
                    ed.set_editor_paddings(Edges::all(px(0.)));
                    ed.set_editor_style(editor_style.clone());
                });
            }
            body_ed.update(cx, |ed, _| {
                ed.set_editor_paddings(Edges::all(px(0.)));
                ed.set_editor_style(editor_style);
            });
        }

        let reviewed_now = self.reviewed_offset + decided.len();
        let total_items = self.reviewed_offset + self.items.len();
        let progress_frac = if total_items == 0 {
            1.0f32
        } else {
            (reviewed_now as f32 / total_items as f32).clamp(0.0, 1.0)
        };

        let oldest_age = remaining_indices
            .iter()
            .map(|&i| (now_ms - self.items[i].created_at).max(0))
            .max();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_medium = tnum_font.clone();
        tnum_medium.weight = FontWeight::MEDIUM;

        // Next selection helper when current item is removed
        let next_after_current = visible_pos.and_then(|pos| {
            visible_indices
                .get(pos + 1)
                .or_else(|| pos.checked_sub(1).and_then(|p| visible_indices.get(p)))
                .map(|&idx| self.items[idx].id.clone())
        });

        let active_flag = pin.open_flag.or(pinned_flag).or(hovered_flag);

        // --- Header bar ---
        let oldest_el = oldest_age.map(|age| {
            let color = match sla_tier(age, self.sla_ms) {
                SlaTier::Over => look.high_fg,
                SlaTier::Near => look.mid_fg,
                SlaTier::Normal => look.muted,
            };
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(div().text_color(look.faint).child("·"))
                .child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(color)
                        .whitespace_nowrap()
                        .child(format!("oldest {}", format_wait(age))),
                )
        });

        let undo_btn = can_undo.then(|| {
            let st_undo = state.clone();
            let on_undo = self.on_undo.clone();
            let hover_bg = look.wash;
            div()
                .id(ElementId::from((self.id.clone(), "undo")))
                .role(Role::Button)
                .aria_label("Undo")
                .test_support()
                .flex_none()
                .h(px(26.))
                .px(px(9.))
                .rounded_full()
                .bg(look.card)
                .shadow(look.raised_shadow.clone())
                .hover(move |s| s.bg(hover_bg))
                .flex()
                .items_center()
                .gap(px(5.))
                .cursor(CursorStyle::PointingHand)
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let undone = st_undo.update(cx, |s, cx| s.undo_last(cx));
                    if let (Some(dec), Some(cb)) = (undone, &on_undo) {
                        cb(&dec, window, cx);
                    }
                })
                .child(icon_undo(look.muted))
                .child("Undo")
                .child(key_chip("Z", false, &look))
        });

        let header = div()
            .w_full()
            .min_h(px(40.))
            .pt(px(6.))
            .pr(px(10.))
            .pb(px(8.))
            .pl(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(icon_shield_check(px(16.), look.bar_mark))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(13.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.strong)
                            .whitespace_nowrap()
                            .child(self.title.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(PROGRESS_W)
                            .h(px(6.))
                            .rounded_full()
                            .bg(look.bar_bg)
                            .border_1()
                            .border_color(look.bar_edge)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(px((PROGRESS_W.as_f32() * progress_frac).round()))
                                    .rounded_full()
                                    .bg(look.bar_mark),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font(tnum_font.clone())
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(format!("{reviewed_now} of {total_items} reviewed")),
                    )
                    .when_some(oldest_el, |d, el| d.child(el)),
            )
            .when_some(undo_btn, |d, btn| d.child(btn));

        // --- Left queue pane ---
        let filter_pill = |target: ReviewFilter, label: &'static str, count: usize| {
            let selected = active_filter == target;
            let st_f = state.clone();
            let controlled_f = self.filter.is_some();
            let hover_ink = look.ink;
            div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("filter-{label}"),
                )))
                .role(Role::Button)
                .aria_label(label)
                .test_support()
                .flex_none()
                .h(px(28.))
                .px(px(9.))
                .rounded(px(8.))
                .when(selected, |d| {
                    d.bg(look.card).shadow(look.raised_shadow.clone())
                })
                .flex()
                .items_center()
                .gap(px(5.))
                .cursor(CursorStyle::PointingHand)
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(if selected {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if selected { look.ink } else { look.muted })
                .when(!selected, |d| d.hover(move |s| s.text_color(hover_ink)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    if !controlled_f {
                        st_f.update(cx, |s, cx| {
                            s.filter = target;
                            s.mode = ReviewMode::View;
                            s.hovered_flag = None;
                            s.pinned_flag = None;
                            cx.notify();
                        });
                    }
                })
                .child(label)
                .child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(11.5))
                        .text_color(if selected { look.muted } else { look.faint })
                        .child(count.to_string()),
                )
        };

        let filter_header = div()
            .flex_none()
            .w_full()
            .p(px(8.))
            .bg(look.card)
            .border_b_1()
            .border_color(look.line)
            .child(
                div()
                    .w_full()
                    .p(px(2.))
                    .rounded(px(10.))
                    .bg(look.wash)
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(filter_pill(ReviewFilter::All, "All", count_all))
                    .child(filter_pill(ReviewFilter::HighRisk, "High risk", count_high))
                    .child(filter_pill(ReviewFilter::Unsure, "Unsure", count_unsure)),
            );

        let mut queue_rows: Vec<AnyElement> = Vec::new();
        if visible_indices.is_empty() {
            let msg = if count_all > 0 {
                "Nothing matches this filter"
            } else {
                "Nothing waiting"
            };
            queue_rows.push(
                div()
                    .flex_none()
                    .w_full()
                    .py(px(32.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(msg)
                    .into_any_element(),
            );
        } else {
            for &idx in &visible_indices {
                let item = &self.items[idx];
                let is_active = active_idx == Some(idx);
                let is_skipped = skipped.iter().any(|id| id == &item.id);
                let age = (now_ms - item.created_at).max(0);
                let wait_col = match sla_tier(age, self.sla_ms) {
                    SlaTier::Over => look.high_fg,
                    SlaTier::Near => look.mid_fg,
                    SlaTier::Normal => look.muted,
                };
                let (av_bg, av_fg) = avatar_tone(&item.agent, look.dark);
                let st_sel = state.clone();
                let fh_sel = focus_handle.clone();
                let on_sel = self.on_select.clone();
                let item_id = item.id.clone();
                let controlled_sel = self.selected.is_some();
                let hover_bg = look.wash;

                let risk_dot = match item.risk {
                    ReviewRisk::High => Some(look.high_fg),
                    ReviewRisk::Medium => Some(look.mid_fg),
                    ReviewRisk::Low => None,
                };

                queue_rows.push(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("row-{}", item.id),
                        )))
                        .role(Role::Button)
                        .aria_label(item.title.clone())
                        .test_support()
                        .flex_none()
                        .w_full()
                        .h(QUEUE_ROW_H)
                        .px(px(10.))
                        .rounded(px(10.))
                        .when(is_active, |d| {
                            d.bg(look.card).shadow(look.raised_shadow.clone())
                        })
                        .when(!is_active, |d| d.hover(move |s| s.bg(hover_bg)))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh_sel.focus(window, cx);
                            if !controlled_sel {
                                st_sel.update(cx, |s, cx| {
                                    s.selected_id = Some(item_id.clone());
                                    s.mode = ReviewMode::View;
                                    s.hovered_flag = None;
                                    s.pinned_flag = None;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &on_sel {
                                cb(item_id.as_ref(), window, cx);
                            }
                        })
                        .child(
                            div()
                                .flex_none()
                                .size(px(28.))
                                .rounded(px(8.))
                                .bg(av_bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(av_fg)
                                .child(agent_initials(&item.agent)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .text_size(px(13.))
                                                .line_height(px(18.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(item.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex_none()
                                                .font(tnum_font.clone())
                                                .text_size(px(11.5))
                                                .line_height(px(16.))
                                                .text_color(wait_col)
                                                .whitespace_nowrap()
                                                .child(format_wait(age)),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .text_size(px(12.))
                                        .line_height(px(16.))
                                        .text_color(look.muted)
                                        .when_some(risk_dot, |d, col| {
                                            d.child(
                                                div()
                                                    .flex_none()
                                                    .size(px(6.))
                                                    .rounded_full()
                                                    .bg(col),
                                            )
                                        })
                                        .child(
                                            div()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .child(if is_skipped {
                                                    format!("{} · skipped", item.item_type)
                                                } else {
                                                    item.item_type.to_string()
                                                }),
                                        ),
                                ),
                        )
                        .into_any_element(),
                );
            }
        }

        let mut queue_list = div()
            .id(ElementId::from((self.id.clone(), "queue-list")))
            .w_full()
            .overflow_y_scroll()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(queue_rows);

        if narrow {
            queue_list = queue_list.max_h(NARROW_QUEUE_MAX_H);
        } else {
            queue_list = queue_list.flex_1().min_h_0();
        }

        let queue_pane = div()
            .flex_none()
            .bg(look.queue_bg)
            .flex()
            .flex_col()
            .when(!narrow, |d| {
                d.w(queue_w).h_full().border_r_1().border_color(look.line)
            })
            .when(narrow, |d| d.w_full().border_b_1().border_color(look.line))
            .child(filter_header)
            .child(queue_list);

        // --- Right main pane (detail stage + sticky actions bar) ---
        let detail_stage: AnyElement = if let Some(item) = &active_item {
            let (av_bg, av_fg) = avatar_tone(&item.agent, look.dark);

            let risk_pill = match item.risk {
                ReviewRisk::High => Some((look.high_bg, look.high_edge, look.high_fg, "High risk")),
                ReviewRisk::Medium => {
                    Some((look.mid_bg, look.mid_edge, look.mid_fg, "Medium risk"))
                }
                ReviewRisk::Low => None,
            };

            let agent_row = div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .flex_none()
                        .size(px(34.))
                        .rounded(px(9.))
                        .bg(av_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(av_fg)
                        .child(agent_initials(&item.agent)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .line_height(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.ink)
                                .child(item.agent.clone()),
                        )
                        .when_some(risk_pill, |d, (bg, edge, fg, lbl)| {
                            d.child(
                                div()
                                    .flex_none()
                                    .h(px(20.))
                                    .px(px(8.))
                                    .rounded_full()
                                    .bg(bg)
                                    .border_1()
                                    .border_color(edge)
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.5))
                                    .line_height(px(14.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .whitespace_nowrap()
                                    .child(lbl),
                            )
                        })
                        .when_some(item.model.clone(), |d, model| {
                            d.child(
                                div()
                                    .text_size(px(12.5))
                                    .line_height(px(18.))
                                    .text_color(look.muted)
                                    .child(model),
                            )
                        }),
                );

            let title_el = div()
                .w_full()
                .text_size(px(18.))
                .line_height(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.strong)
                .child(item.title.clone());

            let why_el = item.reasoning.as_ref().map(|why| {
                let full = format!("Why {why}");
                let styled = StyledText::new(full).with_highlights([(
                    0..3,
                    HighlightStyle {
                        color: Some(look.ink),
                        font_weight: Some(FontWeight::SEMIBOLD),
                        ..Default::default()
                    },
                )]);
                div()
                    .w_full()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child(styled)
            });

            let mut proposal = div().w_full().flex().flex_col().gap(px(16.));

            // 1. Optional fields
            if !item.fields.is_empty() {
                if active_mode == ReviewMode::Edit {
                    let inputs = state.read(cx).field_inputs.clone();
                    let mut grid = div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .gap_x(px(16.))
                        .gap_y(px(10.));
                    for (idx, field) in item.fields.iter().enumerate() {
                        if let Some(inp) = inputs.get(idx) {
                            grid = grid.child(
                                div()
                                    .min_w(px(160.))
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .line_height(px(16.))
                                            .text_color(look.muted)
                                            .child(field.label.clone()),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(32.))
                                            .px(px(10.))
                                            .rounded(px(8.))
                                            .bg(look.queue_bg)
                                            .border_1()
                                            .border_color(look.line_strong)
                                            .flex()
                                            .items_center()
                                            .text_size(px(13.))
                                            .line_height(px(18.))
                                            .text_color(look.ink)
                                            .child(Input::new(inp)),
                                    ),
                            );
                        }
                    }
                    proposal = proposal.child(grid);
                } else {
                    let mut grid = div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .gap_x(px(24.))
                        .gap_y(px(12.));
                    for (f_idx, field) in item.fields.iter().enumerate() {
                        grid = grid.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .line_height(px(16.))
                                        .text_color(look.muted)
                                        .child(field.label.clone()),
                                )
                                .child(render_flagged_prose(
                                    &self.id,
                                    &format!("field-{f_idx}"),
                                    &field.value,
                                    &item.flags,
                                    active_flag,
                                    px(13.5),
                                    px(20.),
                                    FontWeight::MEDIUM,
                                    look.ink,
                                    &look,
                                    state.clone(),
                                )),
                        );
                    }
                    proposal = proposal.child(grid);
                }
            }

            // 2. Optional body
            if let Some(body) = &item.body {
                let mut body_wrap = div().w_full().flex().flex_col().gap(px(6.));
                if let Some(lbl) = &item.body_label {
                    body_wrap = body_wrap.child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child(lbl.clone()),
                    );
                }
                if active_mode == ReviewMode::Edit {
                    let body_ed = state.read(cx).body_editor.clone();
                    body_wrap = body_wrap.child(
                        div()
                            .w_full()
                            .p(px(10.))
                            .rounded(px(10.))
                            .bg(look.queue_bg)
                            .border_1()
                            .border_color(look.line_strong)
                            .when(item.body_format == ReviewBodyFormat::Code, |d| {
                                d.font_family(theme.font_mono.clone()).text_size(px(12.))
                            })
                            .when(item.body_format == ReviewBodyFormat::Text, |d| {
                                d.text_size(px(13.5))
                            })
                            .line_height(px(20.))
                            .text_color(look.ink)
                            .child(Textarea::new(&body_ed)),
                    );
                } else if item.body_format == ReviewBodyFormat::Code {
                    body_wrap = body_wrap.child(render_diff_card(
                        &self.id,
                        "body-code",
                        None,
                        None,
                        None,
                        body,
                        1,
                        &item.flags,
                        active_flag,
                        &theme.font_mono,
                        &tnum_font,
                        &look,
                        state.clone(),
                    ));
                } else {
                    let mut quote_col = div()
                        .w_full()
                        .pl(px(14.))
                        .border_l_1()
                        .border_color(look.line_strong)
                        .flex()
                        .flex_col()
                        .gap(px(8.));
                    for (p_idx, para) in body.split("\n\n").enumerate() {
                        quote_col = quote_col.child(render_flagged_prose(
                            &self.id,
                            &format!("body-p-{p_idx}"),
                            para,
                            &item.flags,
                            active_flag,
                            px(13.5),
                            px(21.),
                            FontWeight::NORMAL,
                            look.ink,
                            &look,
                            state.clone(),
                        ));
                    }
                    body_wrap = body_wrap.child(quote_col);
                }
                proposal = proposal.child(body_wrap);
            }

            // 3. Optional files (unified diff cards)
            for (file_idx, file) in item.files.iter().enumerate() {
                proposal = proposal.child(render_diff_card(
                    &self.id,
                    &format!("file-{file_idx}"),
                    Some(&file.path),
                    file.added,
                    file.removed,
                    file.diff.as_deref().unwrap_or(""),
                    file.start.unwrap_or(1),
                    &item.flags,
                    active_flag,
                    &theme.font_mono,
                    &tnum_font,
                    &look,
                    state.clone(),
                ));
            }

            // 4. Optional steps (numbered circular badges)
            if !item.steps.is_empty() {
                let mut steps_col = div().w_full().flex().flex_col().gap(px(10.));
                for (s_idx, step) in item.steps.iter().enumerate() {
                    let flagged = step_has_flag(step, &item.flags);
                    let badge = div()
                        .flex_none()
                        .mt(px(1.))
                        .size(px(22.))
                        .rounded_full()
                        .bg(if flagged { look.flag_bg } else { look.chip })
                        .border_1()
                        .border_color(if flagged { look.flag_edge } else { look.line })
                        .flex()
                        .items_center()
                        .justify_center()
                        .font(tnum_medium.clone())
                        .text_size(px(11.5))
                        .line_height(px(14.))
                        .text_color(if flagged { look.flag_ink } else { look.muted })
                        .child((s_idx + 1).to_string());

                    let step_head = div()
                        .w_full()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(render_flagged_prose(
                            &self.id,
                            &format!("step-t-{s_idx}"),
                            &step.title,
                            &item.flags,
                            active_flag,
                            px(13.5),
                            px(20.),
                            FontWeight::MEDIUM,
                            look.ink,
                            &look,
                            state.clone(),
                        ))
                        .when_some(step.tool.clone(), |d, tool| {
                            d.child(
                                div()
                                    .flex_none()
                                    .h(px(20.))
                                    .px(px(7.))
                                    .rounded(px(6.))
                                    .bg(look.chip)
                                    .flex()
                                    .items_center()
                                    .font_family(theme.font_mono.clone())
                                    .text_size(px(11.5))
                                    .line_height(px(14.))
                                    .text_color(look.text)
                                    .child(tool),
                            )
                        });

                    let mut right_col = div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(step_head);

                    if let Some(detail) = &step.detail {
                        right_col = right_col.child(render_flagged_prose(
                            &self.id,
                            &format!("step-d-{s_idx}"),
                            detail,
                            &item.flags,
                            active_flag,
                            px(12.5),
                            px(18.),
                            FontWeight::NORMAL,
                            look.muted,
                            &look,
                            state.clone(),
                        ));
                    }

                    steps_col = steps_col.child(
                        div()
                            .w_full()
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .child(badge)
                            .child(right_col),
                    );
                }
                proposal = proposal.child(steps_col);
            }

            // 5. Optional sources footer
            let sources_el = (!item.sources.is_empty()).then(|| {
                let mut row = div()
                    .w_full()
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(12.));
                for src in &item.sources {
                    row = row.child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .child(icon_link(look.muted))
                            .child(src.label.clone()),
                    );
                }
                row
            });

            let stage_content = div()
                .flex_none()
                .w_full()
                .pt(px(22.))
                .px(px(26.))
                .pb(px(24.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(agent_row)
                .child(title_el)
                .when_some(why_el, |d, el| d.child(el))
                .child(proposal)
                .when_some(sources_el, |d, el| d.child(el));

            div()
                .id(ElementId::from((self.id.clone(), "detail-stage")))
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .child(stage_content)
                .into_any_element()
        } else {
            let empty_title = if count_all > 0 {
                "Nothing matches this filter"
            } else {
                "All caught up"
            };
            let empty_sub = if count_all > 0 {
                format!("{count_all} waiting in other filters")
            } else if reviewed_now > 0 {
                format!("{reviewed_now} of {total_items} reviewed")
            } else {
                "No items waiting for review".to_owned()
            };
            let show_all_btn = (count_all > 0 && active_filter != ReviewFilter::All).then(|| {
                let st_all = state.clone();
                let hover_bg = look.wash;
                div()
                    .id(ElementId::from((self.id.clone(), "show-all")))
                    .role(Role::Button)
                    .aria_label("Show all")
                    .test_support()
                    .mt(px(4.))
                    .h(px(30.))
                    .px(px(12.))
                    .rounded(px(8.))
                    .bg(look.card)
                    .border_1()
                    .border_color(look.line_strong)
                    .hover(move |s| s.bg(hover_bg))
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_all.update(cx, |s, cx| {
                            s.filter = ReviewFilter::All;
                            cx.notify();
                        });
                    })
                    .child("Show all")
            });

            div()
                .flex_1()
                .w_full()
                .min_h(px(240.))
                .p(px(32.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .child(
                    div()
                        .size(px(44.))
                        .rounded_full()
                        .bg(look.low_bg)
                        .border_1()
                        .border_color(look.low_edge)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon_shield_check(px(22.), look.low_fg)),
                )
                .child(
                    div()
                        .text_size(px(16.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.strong)
                        .child(empty_title),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child(empty_sub),
                )
                .when_some(show_all_btn, |d, b| d.child(b))
                .into_any_element()
        };

        // --- Sticky bottom actions bar ---
        let actions_bar = active_item.as_ref().map(|item| {
            let can_edit = item.is_editable();
            let can_skip = visible_indices.len() >= 2;
            let bar = div()
                .flex_none()
                .w_full()
                .min_h(ACTIONS_MIN_H)
                .px(px(16.))
                .py(px(12.))
                .border_t_1()
                .border_color(look.line)
                .bg(look.card)
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap(px(8.));

            match active_mode {
                ReviewMode::View => {
                    let st_app = state.clone();
                    let on_app = self.on_approve.clone();
                    let item_app = item.clone();
                    let next_app = next_after_current.clone();
                    let approve_btn = div()
                        .id(ElementId::from((self.id.clone(), "approve")))
                        .role(Role::Button)
                        .aria_label("Approve")
                        .test_support()
                        .flex_none()
                        .h(px(34.))
                        .px(px(14.))
                        .rounded(px(9.))
                        .bg(look.primary)
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.primary_fg)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_app.update(cx, |s, cx| {
                                s.record_decision(
                                    ReviewDecision {
                                        item_id: item_app.id.clone(),
                                        kind: ReviewDecisionKind::Approved,
                                        reason: None,
                                        edits: None,
                                    },
                                    next_app.clone(),
                                    cx,
                                );
                            });
                            if let Some(cb) = &on_app {
                                cb(&item_app, None, window, cx);
                            }
                        })
                        .child("Approve")
                        .child(key_chip("A", true, &look));

                    let st_edit = state.clone();
                    let item_edit = item.clone();
                    let hover_bg = look.wash;
                    let mut edit_btn = div()
                        .id(ElementId::from((self.id.clone(), "edit")))
                        .role(Role::Button)
                        .aria_label("Edit")
                        .test_support()
                        .flex_none()
                        .h(px(34.))
                        .px(px(12.))
                        .rounded(px(9.))
                        .bg(look.card)
                        .border_1()
                        .border_color(look.line_strong)
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .when(!can_edit, |d| d.opacity(0.45).cursor_not_allowed())
                        .when(can_edit, |d| {
                            d.cursor(CursorStyle::PointingHand)
                                .hover(move |s| s.bg(hover_bg))
                        })
                        .child("Edit")
                        .child(key_chip("E", false, &look));
                    if can_edit {
                        edit_btn = edit_btn
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_edit.update(cx, |s, cx| s.begin_edit(&item_edit, window, cx));
                            });
                    }

                    let st_rej = state.clone();
                    let reject_btn = div()
                        .id(ElementId::from((self.id.clone(), "reject")))
                        .role(Role::Button)
                        .aria_label("Reject")
                        .test_support()
                        .flex_none()
                        .h(px(34.))
                        .px(px(12.))
                        .rounded(px(9.))
                        .bg(look.card)
                        .border_1()
                        .border_color(look.line_strong)
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_rej.update(cx, |s, cx| {
                                s.mode = ReviewMode::Reject;
                                s.pinned_flag = None;
                                cx.notify();
                            });
                        })
                        .child("Reject")
                        .child(key_chip("R", false, &look));

                    let st_skip = state.clone();
                    let on_skip = self.on_skip.clone();
                    let item_skip = item.clone();
                    let next_skip = next_after_current.clone();
                    let mut skip_btn = div()
                        .id(ElementId::from((self.id.clone(), "skip")))
                        .role(Role::Button)
                        .aria_label("Skip")
                        .test_support()
                        .flex_none()
                        .h(px(34.))
                        .px(px(10.))
                        .rounded(px(9.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .when(!can_skip, |d| d.opacity(0.45).cursor_not_allowed())
                        .when(can_skip, |d| {
                            d.cursor(CursorStyle::PointingHand)
                                .hover(move |s| s.bg(hover_bg))
                        })
                        .child("Skip")
                        .child(key_chip("S", false, &look));
                    if can_skip {
                        skip_btn = skip_btn
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_skip.update(cx, |s, cx| {
                                    s.skipped.retain(|id| id != &item_skip.id);
                                    s.skipped.push(item_skip.id.clone());
                                    s.selected_id = next_skip.clone();
                                    s.pinned_flag = None;
                                    s.hovered_flag = None;
                                    cx.notify();
                                });
                                if let Some(cb) = &on_skip {
                                    cb(&item_skip, window, cx);
                                }
                            });
                    }

                    bar.child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(approve_btn)
                            .child(edit_btn)
                            .child(reject_btn),
                    )
                    .child(skip_btn)
                }
                ReviewMode::Reject => {
                    let mut reasons_row =
                        div().flex().items_center().flex_wrap().gap(px(6.)).child(
                            div()
                                .mr(px(4.))
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Why?"),
                        );

                    let hover_bg = look.wash;
                    for (r_idx, reason) in self.reasons.iter().enumerate() {
                        let st_r = state.clone();
                        let on_rej = self.on_reject.clone();
                        let item_r = item.clone();
                        let next_r = next_after_current.clone();
                        let reason_str = reason.clone();
                        let num = (r_idx + 1).to_string();
                        reasons_row = reasons_row.child(
                            div()
                                .id(ElementId::from((
                                    self.id.clone(),
                                    format!("reason-{r_idx}"),
                                )))
                                .role(Role::Button)
                                .aria_label(reason.clone())
                                .test_support()
                                .flex_none()
                                .h(px(32.))
                                .px(px(10.))
                                .rounded(px(8.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line_strong)
                                .hover(move |s| s.bg(hover_bg))
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    st_r.update(cx, |s, cx| {
                                        s.record_decision(
                                            ReviewDecision {
                                                item_id: item_r.id.clone(),
                                                kind: ReviewDecisionKind::Rejected,
                                                reason: Some(reason_str.clone()),
                                                edits: None,
                                            },
                                            next_r.clone(),
                                            cx,
                                        );
                                    });
                                    if let Some(cb) = &on_rej {
                                        cb(&item_r, reason_str.as_ref(), window, cx);
                                    }
                                })
                                .child(key_chip(&num, false, &look))
                                .child(reason.clone()),
                        );
                    }

                    let st_cancel = state.clone();
                    let cancel_btn = div()
                        .id(ElementId::from((self.id.clone(), "reject-cancel")))
                        .role(Role::Button)
                        .aria_label("Cancel reject")
                        .test_support()
                        .flex_none()
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(px(8.))
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(12.5))
                        .text_color(look.muted)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_cancel.update(cx, |s, cx| {
                                s.mode = ReviewMode::View;
                                cx.notify();
                            });
                        })
                        .child(key_chip("Esc", false, &look));

                    bar.child(reasons_row).child(cancel_btn)
                }
                ReviewMode::Edit => {
                    let st_save = state.clone();
                    let on_app = self.on_approve.clone();
                    let item_save = item.clone();
                    let next_save = next_after_current.clone();
                    let save_btn = div()
                        .id(ElementId::from((self.id.clone(), "approve-edits")))
                        .role(Role::Button)
                        .aria_label("Approve with edits")
                        .test_support()
                        .flex_none()
                        .h(px(34.))
                        .px(px(14.))
                        .rounded(px(9.))
                        .bg(look.primary)
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.primary_fg)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            let edits = collect_edits(&st_save, &item_save, cx);
                            st_save.update(cx, |s, cx| {
                                s.record_decision(
                                    ReviewDecision {
                                        item_id: item_save.id.clone(),
                                        kind: ReviewDecisionKind::Edited,
                                        reason: None,
                                        edits: Some(edits.clone()),
                                    },
                                    next_save.clone(),
                                    cx,
                                );
                            });
                            if let Some(cb) = &on_app {
                                cb(&item_save, Some(&edits), window, cx);
                            }
                        })
                        .child("Approve with edits")
                        .child(key_chip("⌘↵", true, &look));

                    let st_cancel = state.clone();
                    let hover_bg = look.wash;
                    let cancel_btn = div()
                        .id(ElementId::from((self.id.clone(), "edit-cancel")))
                        .role(Role::Button)
                        .aria_label("Cancel")
                        .test_support()
                        .flex_none()
                        .h(px(34.))
                        .px(px(12.))
                        .rounded(px(9.))
                        .bg(look.card)
                        .border_1()
                        .border_color(look.line_strong)
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_cancel.update(cx, |s, cx| {
                                s.mode = ReviewMode::View;
                                cx.notify();
                            });
                        })
                        .child("Cancel")
                        .child(key_chip("Esc", false, &look));

                    bar.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(save_btn)
                            .child(cancel_btn),
                    )
                }
            }
        });

        let main_pane = div()
            .flex_1()
            .min_w_0()
            .when(!narrow, |d| d.h_full())
            .bg(look.card)
            .flex()
            .flex_col()
            .child(detail_stage)
            .when_some(actions_bar, |d, bar| d.child(bar));

        let inner_card = div()
            .w_full()
            .when(!narrow, |d| d.h(PANE_HEIGHT).flex().flex_row())
            .when(narrow, |d| d.flex().flex_col())
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .overflow_hidden()
            .child(queue_pane)
            .child(main_pane);

        // --- Keyboard shortcut handler ---
        let st_key = state.clone();
        let key_items: Vec<ReviewItem> = visible_indices
            .iter()
            .map(|&i| self.items[i].clone())
            .collect();
        let key_reasons = self.reasons.clone();
        let key_on_app = self.on_approve.clone();
        let key_on_rej = self.on_reject.clone();
        let key_on_skip = self.on_skip.clone();
        let key_on_undo = self.on_undo.clone();
        let key_on_sel = self.on_select.clone();
        let key_active = active_item.clone();
        let key_pos = visible_pos;
        let key_next = next_after_current;
        let key_controlled_sel = self.selected.is_some();

        let st_measure = state;
        let measure_overlay = canvas(
            move |b, _, cx| {
                if b.size.width > px(0.) {
                    st_measure.update(cx, |s, _| s.root_width.set(b.size.width));
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let fh_root = focus_handle.clone();
        let mut root = div()
            .id(self.id)
            .relative()
            .track_focus(&focus_handle)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                fh_root.focus(window, cx);
            })
            .w_full()
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .flex()
            .flex_col()
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let key = ev.keystroke.key.as_str();
                let is_mod = ev.keystroke.modifiers.platform || ev.keystroke.modifiers.control;
                let mode_now = st_key.read(cx).mode;

                if mode_now == ReviewMode::Edit {
                    if key == "escape" {
                        st_key.update(cx, |s, cx| {
                            s.mode = ReviewMode::View;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    } else if key == "enter" && is_mod {
                        if let Some(item) = &key_active {
                            let edits = collect_edits(&st_key, item, cx);
                            st_key.update(cx, |s, cx| {
                                s.record_decision(
                                    ReviewDecision {
                                        item_id: item.id.clone(),
                                        kind: ReviewDecisionKind::Edited,
                                        reason: None,
                                        edits: Some(edits.clone()),
                                    },
                                    key_next.clone(),
                                    cx,
                                );
                            });
                            if let Some(cb) = &key_on_app {
                                cb(item, Some(&edits), window, cx);
                            }
                        }
                        cx.stop_propagation();
                    }
                    return;
                }

                if mode_now == ReviewMode::Reject {
                    if key == "escape" {
                        st_key.update(cx, |s, cx| {
                            s.mode = ReviewMode::View;
                            cx.notify();
                        });
                        cx.stop_propagation();
                        return;
                    }
                    let digit = match key {
                        "1" => Some(0),
                        "2" => Some(1),
                        "3" => Some(2),
                        "4" => Some(3),
                        _ => None,
                    };
                    if let (Some(idx), Some(item)) = (digit, &key_active)
                        && let Some(reason) = key_reasons.get(idx)
                    {
                        st_key.update(cx, |s, cx| {
                            s.record_decision(
                                ReviewDecision {
                                    item_id: item.id.clone(),
                                    kind: ReviewDecisionKind::Rejected,
                                    reason: Some(reason.clone()),
                                    edits: None,
                                },
                                key_next.clone(),
                                cx,
                            );
                        });
                        if let Some(cb) = &key_on_rej {
                            cb(item, reason.as_ref(), window, cx);
                        }
                        cx.stop_propagation();
                    }
                    return;
                }

                // View mode shortcuts
                if key == "z" && (is_mod || !ev.keystroke.modifiers.alt) {
                    let undone = st_key.update(cx, |s, cx| s.undo_last(cx));
                    if let Some(dec) = undone {
                        if let Some(cb) = &key_on_undo {
                            cb(&dec, window, cx);
                        }
                        cx.stop_propagation();
                    }
                    return;
                }

                if is_mod || ev.keystroke.modifiers.alt {
                    return;
                }

                match key {
                    "escape" => {
                        st_key.update(cx, |s, cx| {
                            if s.pinned_flag.is_some() || s.hovered_flag.is_some() {
                                s.pinned_flag = None;
                                s.hovered_flag = None;
                                cx.notify();
                            }
                        });
                    }
                    "a" => {
                        if let Some(item) = &key_active {
                            st_key.update(cx, |s, cx| {
                                s.record_decision(
                                    ReviewDecision {
                                        item_id: item.id.clone(),
                                        kind: ReviewDecisionKind::Approved,
                                        reason: None,
                                        edits: None,
                                    },
                                    key_next.clone(),
                                    cx,
                                );
                            });
                            if let Some(cb) = &key_on_app {
                                cb(item, None, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    }
                    "e" => {
                        if let Some(item) = &key_active
                            && item.is_editable()
                        {
                            st_key.update(cx, |s, cx| s.begin_edit(item, window, cx));
                            cx.stop_propagation();
                        }
                    }
                    "r" => {
                        if key_active.is_some() {
                            st_key.update(cx, |s, cx| {
                                s.mode = ReviewMode::Reject;
                                s.pinned_flag = None;
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }
                    }
                    "s" => {
                        if let Some(item) = &key_active
                            && key_items.len() >= 2
                        {
                            st_key.update(cx, |s, cx| {
                                s.skipped.retain(|id| id != &item.id);
                                s.skipped.push(item.id.clone());
                                s.selected_id = key_next.clone();
                                s.pinned_flag = None;
                                s.hovered_flag = None;
                                cx.notify();
                            });
                            if let Some(cb) = &key_on_skip {
                                cb(item, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    }
                    "j" | "down" => {
                        if let Some(pos) = key_pos
                            && pos + 1 < key_items.len()
                        {
                            let next_id = key_items[pos + 1].id.clone();
                            if !key_controlled_sel {
                                st_key.update(cx, |s, cx| {
                                    s.selected_id = Some(next_id.clone());
                                    s.pinned_flag = None;
                                    s.hovered_flag = None;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &key_on_sel {
                                cb(next_id.as_ref(), window, cx);
                            }
                            cx.stop_propagation();
                        }
                    }
                    "k" | "up" => {
                        if let Some(pos) = key_pos
                            && pos > 0
                        {
                            let prev_id = key_items[pos - 1].id.clone();
                            if !key_controlled_sel {
                                st_key.update(cx, |s, cx| {
                                    s.selected_id = Some(prev_id.clone());
                                    s.pinned_flag = None;
                                    s.hovered_flag = None;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &key_on_sel {
                                cb(prev_id.as_ref(), window, cx);
                            }
                            cx.stop_propagation();
                        }
                    }
                    "f" => {
                        if let Some(item) = &key_active
                            && !item.flags.is_empty()
                        {
                            let total = item.flags.len();
                            st_key.update(cx, |s, cx| {
                                s.pinned_flag = match s.pinned_flag {
                                    None => Some(0),
                                    Some(i) if i + 1 < total => Some(i + 1),
                                    Some(_) => None,
                                };
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }
                    }
                    _ => {}
                }
            });

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(measure_overlay))
            .child(header)
            .child(inner_card)
    }
}

fn collect_edits(state: &Entity<ReviewState>, item: &ReviewItem, cx: &App) -> ReviewEdits {
    let snap = state.read(cx);
    let fields = item
        .fields
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let val = snap
                .draft_fields
                .get(i)
                .cloned()
                .unwrap_or_else(|| f.value.clone());
            ReviewField::new(f.label.clone(), val)
        })
        .collect();
    let body = item.body.as_ref().map(|_| snap.draft_body.clone());
    ReviewEdits { body, fields }
}

fn key_chip(label: &str, on_primary: bool, look: &Look) -> AnyElement {
    let (bg, fg) = if on_primary {
        (
            Hsla {
                a: 0.16,
                ..look.primary_fg
            },
            look.primary_fg,
        )
    } else {
        (look.chip, look.muted)
    };
    div()
        .flex_none()
        .min_w(px(18.))
        .h(px(18.))
        .px(px(5.))
        .rounded(px(5.))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.))
        .line_height(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(label.to_owned())
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_flagged_prose(
    root_id: &ElementId,
    scope: &str,
    text: &str,
    flags: &[ReviewFlag],
    active_flag: Option<usize>,
    font_size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
    color: Hsla,
    look: &Look,
    state: Entity<ReviewState>,
) -> AnyElement {
    let segs = split_flagged_spans(text, flags);
    let has_flag = segs
        .iter()
        .any(|s| matches!(s, TextSegment::Flagged { .. }));
    if !has_flag {
        return div()
            .text_size(font_size)
            .line_height(line_height)
            .font_weight(weight)
            .text_color(color)
            .child(text.to_owned())
            .into_any_element();
    }

    let mut children: Vec<AnyElement> = Vec::new();
    for (s_idx, seg) in segs.into_iter().enumerate() {
        match seg {
            TextSegment::Plain(part) => {
                for word in split_inline_words(part) {
                    children.push(
                        div()
                            .text_size(font_size)
                            .line_height(line_height)
                            .font_weight(weight)
                            .text_color(color)
                            .whitespace_nowrap()
                            .child(word.to_owned())
                            .into_any_element(),
                    );
                }
            }
            TextSegment::Flagged {
                flag_idx,
                text: span_text,
            } => {
                let flag = &flags[flag_idx];
                children.push(render_flag_span(
                    root_id,
                    &format!("{scope}-f-{s_idx}-{flag_idx}"),
                    span_text,
                    flag,
                    flag_idx,
                    active_flag == Some(flag_idx),
                    font_size,
                    line_height,
                    weight,
                    look,
                    state.clone(),
                ));
            }
        }
    }

    div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .children(children)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_flag_span(
    root_id: &ElementId,
    key: &str,
    span_text: &str,
    flag: &ReviewFlag,
    flag_idx: usize,
    is_open: bool,
    font_size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
    look: &Look,
    state: Entity<ReviewState>,
) -> AnyElement {
    let st_hov = state.clone();
    let st_clk = state;
    let hot_bg = look.flag_hot;

    let tooltip = is_open.then(|| {
        let card = div()
            .absolute()
            .top(line_height + px(4.))
            .left_0()
            .w(px(280.))
            .max_w(px(300.))
            .p(px(12.))
            .rounded(px(12.))
            .bg(look.card)
            .border_1()
            .border_color(look.flag_edge)
            .shadow(look.pop_shadow.clone())
            .flex()
            .flex_col()
            .gap(px(6.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon_warn_triangle(look.mid_fg))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.flag_ink)
                            .child("Agent's note"),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(look.ink)
                    .child(flag.note.clone()),
            )
            .when_some(flag.source.clone(), |d, src| {
                d.child(
                    div().pt(px(2.)).flex().child(
                        div()
                            .h(px(20.))
                            .px(px(7.))
                            .rounded(px(6.))
                            .bg(look.chip)
                            .flex()
                            .items_center()
                            .text_size(px(11.5))
                            .line_height(px(14.))
                            .text_color(look.text)
                            .child(src),
                    ),
                )
            });
        deferred(card).with_priority(2)
    });

    div()
        .id(ElementId::from((root_id.clone(), key.to_owned())))
        .role(Role::Button)
        .aria_label(SharedString::from(format!("Flagged: {span_text}")))
        .test_support()
        .relative()
        .px(px(3.))
        .rounded_t(px(4.))
        .bg(if is_open { look.flag_hot } else { look.flag_bg })
        .hover(move |s| s.bg(hot_bg))
        .cursor(CursorStyle::PointingHand)
        .text_size(font_size)
        .line_height(line_height)
        .font_weight(weight)
        .text_color(look.flag_ink)
        .on_hover(move |h, _, cx| {
            st_hov.update(cx, |s, cx| {
                s.hovered_flag = if *h { Some(flag_idx) } else { None };
                cx.notify();
            });
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            st_clk.update(cx, |s, cx| {
                s.pinned_flag = if s.pinned_flag == Some(flag_idx) {
                    None
                } else {
                    Some(flag_idx)
                };
                cx.notify();
            });
        })
        .child(span_text.to_owned())
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(1.5))
                .bg(look.flag_edge),
        )
        .when_some(tooltip, |d, tip| d.child(tip))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_diff_card(
    root_id: &ElementId,
    scope: &str,
    path: Option<&str>,
    added: Option<u32>,
    removed: Option<u32>,
    diff: &str,
    start_line: u32,
    flags: &[ReviewFlag],
    active_flag: Option<usize>,
    font_mono: &SharedString,
    tnum_font: &gpui_kit::Font,
    look: &Look,
    state: Entity<ReviewState>,
) -> AnyElement {
    let rows = parse_unified_diff(diff, start_line);

    let header = path.map(|p| {
        let (dir, name) = split_file_path(p);
        div()
            .w_full()
            .px(px(12.))
            .py(px(8.))
            .bg(look.wash)
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .font_family(font_mono.clone())
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .when(!dir.is_empty(), |d| {
                        d.child(div().text_color(look.muted).child(dir.to_owned()))
                    })
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(name.to_owned()),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .font(tnum_font.clone())
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .when_some(added, |d, n| {
                        d.child(div().text_color(look.diff_add_fg).child(format!("+{n}")))
                    })
                    .when_some(removed, |d, n| {
                        d.child(div().text_color(look.diff_del_fg).child(format!("−{n}")))
                    }),
            )
    });

    let mut code_body = div()
        .w_full()
        .py(px(6.))
        .bg(look.card)
        .font_family(font_mono.clone())
        .text_size(px(12.))
        .line_height(px(19.))
        .flex()
        .flex_col();

    for (r_idx, row) in rows.iter().enumerate() {
        let (row_bg, sign, sign_col) = match row.kind {
            DiffLineKind::Add => (Some(look.diff_add_bg), "+", look.diff_add_fg),
            DiffLineKind::Del => (Some(look.diff_del_bg), "−", look.diff_del_fg),
            DiffLineKind::Hunk => (Some(look.wash), " ", look.muted),
            DiffLineKind::Context => (None, " ", look.faint),
        };

        let line_el: AnyElement = if row.kind == DiffLineKind::Hunk {
            div()
                .flex_1()
                .min_w_0()
                .text_color(look.muted)
                .child(row.text.clone())
                .into_any_element()
        } else {
            let segs = split_flagged_spans(&row.text, flags);
            let mut parts: Vec<AnyElement> = Vec::new();
            for (s_idx, seg) in segs.into_iter().enumerate() {
                match seg {
                    TextSegment::Plain(code_part) => {
                        parts.push(render_syntax_span(code_part, look));
                    }
                    TextSegment::Flagged {
                        flag_idx,
                        text: span_text,
                    } => {
                        parts.push(render_flag_span(
                            root_id,
                            &format!("{scope}-r{r_idx}-s{s_idx}-f{flag_idx}"),
                            span_text,
                            &flags[flag_idx],
                            flag_idx,
                            active_flag == Some(flag_idx),
                            px(12.),
                            px(19.),
                            FontWeight::NORMAL,
                            look,
                            state.clone(),
                        ));
                    }
                }
            }
            if parts.is_empty() {
                parts.push(div().child(" ").into_any_element());
            }
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .children(parts)
                .into_any_element()
        };

        code_body = code_body.child(
            div()
                .w_full()
                .px(px(10.))
                .when_some(row_bg, |d, bg| d.bg(bg))
                .flex()
                .items_start()
                .child(
                    div()
                        .flex_none()
                        .min_w(px(30.))
                        .pr(px(8.))
                        .flex()
                        .justify_end()
                        .font(tnum_font.clone())
                        .text_size(px(11.5))
                        .line_height(px(19.))
                        .text_color(look.faint)
                        .child(row.line_no.map(|n| n.to_string()).unwrap_or_default()),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(14.))
                        .text_color(sign_col)
                        .child(sign),
                )
                .child(line_el),
        );
    }

    div()
        .w_full()
        .rounded(px(12.))
        .border_1()
        .border_color(look.line)
        .overflow_hidden()
        .flex()
        .flex_col()
        .when_some(header, |d, h| d.child(h))
        .when(!rows.is_empty(), |d| d.child(code_body))
        .into_any_element()
}

fn render_syntax_span(code: &str, look: &Look) -> AnyElement {
    let tokens = tokenize_diff_line(code);
    let mut text = String::with_capacity(code.len());
    let mut highlights: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    for (tok, part) in tokens {
        let start = text.len();
        text.push_str(&part);
        let end = text.len();
        let col = match tok {
            DiffTok::Plain => None,
            DiffTok::Kw => Some(look.tok_kw),
            DiffTok::Str => Some(look.tok_str),
            DiffTok::Type => Some(look.tok_type),
            DiffTok::Fn => Some(look.tok_fn),
            DiffTok::Com => Some(look.tok_com),
        };
        if let Some(c) = col {
            highlights.push((
                start..end,
                HighlightStyle {
                    color: Some(c),
                    ..Default::default()
                },
            ));
        }
    }
    let styled = StyledText::new(text).with_highlights(highlights);
    div()
        .text_color(look.ink)
        .whitespace_nowrap()
        .child(styled)
        .into_any_element()
}

/* ---------- Vector Icons ---------- */

fn icon_shield_check(size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 16.;
                    let sy = b.size.height / 16.;
                    let p = |x: f32, y: f32| point(b.left() + sx * x, b.top() + sy * y);
                    let mut shield = PathBuilder::stroke(sx * 1.45);
                    shield.move_to(p(8.0, 1.8));
                    shield.line_to(p(13.2, 3.8));
                    shield.line_to(p(13.2, 7.8));
                    shield.cubic_bezier_to(p(8.0, 14.2), p(13.2, 11.4), p(10.8, 13.2));
                    shield.cubic_bezier_to(p(2.8, 7.8), p(5.2, 13.2), p(2.8, 11.4));
                    shield.line_to(p(2.8, 3.8));
                    shield.close();
                    if let Ok(path) = shield.build() {
                        window.paint_path(path, color);
                    }
                    let mut check = PathBuilder::stroke(sx * 1.5);
                    check.move_to(p(5.5, 8.1));
                    check.line_to(p(7.3, 9.9));
                    check.line_to(p(10.7, 6.2));
                    if let Ok(path) = check.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_undo(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(13.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 16.;
                    let sy = b.size.height / 16.;
                    let p = |x: f32, y: f32| point(b.left() + sx * x, b.top() + sy * y);
                    let mut pb = PathBuilder::stroke(sx * 1.5);
                    pb.move_to(p(5.5, 3.5));
                    pb.line_to(p(2.5, 6.5));
                    pb.line_to(p(5.5, 9.5));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                    let mut arc = PathBuilder::stroke(sx * 1.5);
                    arc.move_to(p(3.0, 6.5));
                    arc.line_to(p(9.8, 6.5));
                    arc.cubic_bezier_to(p(13.0, 9.8), p(12.2, 6.5), p(13.0, 7.8));
                    arc.cubic_bezier_to(p(9.8, 12.8), p(13.0, 11.8), p(11.6, 12.8));
                    arc.line_to(p(7.0, 12.8));
                    if let Ok(path) = arc.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_warn_triangle(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 16.;
                    let sy = b.size.height / 16.;
                    let p = |x: f32, y: f32| point(b.left() + sx * x, b.top() + sy * y);
                    let mut tri = PathBuilder::stroke(sx * 1.4);
                    tri.move_to(p(8.0, 2.2));
                    tri.line_to(p(14.0, 13.0));
                    tri.line_to(p(2.0, 13.0));
                    tri.close();
                    if let Ok(path) = tri.build() {
                        window.paint_path(path, color);
                    }
                    let mut stem = PathBuilder::stroke(sx * 1.4);
                    stem.move_to(p(8.0, 6.0));
                    stem.line_to(p(8.0, 9.2));
                    if let Ok(path) = stem.build() {
                        window.paint_path(path, color);
                    }
                    paint_circle(p(8.0, 11.2), sx * 0.85, color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_link(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 16.;
                    let sy = b.size.height / 16.;
                    let p = |x: f32, y: f32| point(b.left() + sx * x, b.top() + sy * y);
                    let mut a = PathBuilder::stroke(sx * 1.5);
                    a.move_to(p(6.5, 9.5));
                    a.line_to(p(9.5, 6.5));
                    if let Ok(path) = a.build() {
                        window.paint_path(path, color);
                    }
                    let mut b1 = PathBuilder::stroke(sx * 1.5);
                    b1.move_to(p(8.5, 4.5));
                    b1.line_to(p(10.5, 2.5));
                    b1.cubic_bezier_to(p(13.5, 5.5), p(12.2, 1.5), p(14.5, 3.8));
                    b1.line_to(p(11.5, 7.5));
                    if let Ok(path) = b1.build() {
                        window.paint_path(path, color);
                    }
                    let mut b2 = PathBuilder::stroke(sx * 1.5);
                    b2.move_to(p(7.5, 11.5));
                    b2.line_to(p(5.5, 13.5));
                    b2.cubic_bezier_to(p(2.5, 10.5), p(3.8, 14.5), p(1.5, 12.2));
                    b2.line_to(p(4.5, 8.5));
                    if let Ok(path) = b2.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
