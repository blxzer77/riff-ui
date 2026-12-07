//! riff-uiux `AgentCursors`: multiplayer document surface where AI agents edit
//! inline with live carets, named gradient-edged flags, inline diff suggestions
//! with accept/reject popovers, resizable image frames, tables, code blocks,
//! tabs, following focus, and expandable comment pins.

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, BorderStyle, Bounds, BoxShadow, Corners, CursorStyle, Edges,
    ElementId, Entity, Font, FontWeight, Hsla, ImageSource, InteractiveElement as _, IntoElement,
    MouseButton, ObjectFit, ParentElement as _, Pixels, Point, RenderImage, RenderOnce, Role,
    ShapedLine, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    Subscription, TestSupportExt as _, TextRun, Window, canvas, div, font, img, linear_color_stop,
    linear_gradient, point, prelude::FluentBuilder as _, px, quad, relative, size,
};

use crate::paint::{
    drop_shadows, format_grouped, mix, paint_circle, tabular_figures, tracked_offset,
};
use crate::theme::RiffTheme;
use style::{
    BAR_HEIGHT, BLOCK_GAP, CARET_BLINK_MS, DEFAULT_WIDTH, HEADING_EXTRA_TOP, HEADING_NEXT_GAP,
    LIST_INDENT, LIST_ITEM_GAP, Look, NARROW_480, NARROW_520, POPOVER_W, SHIMMER_PERIOD_MS,
    SPIN_PERIOD_MS, TABLE_ADD_ROW_H, TABLE_ROW_H, TITLE_NEXT_GAP, color_key, contrast_on,
    icon_check, icon_doc, icon_plus, paint_agent_icon, paint_conic_ring, paint_flag_edge_gradient,
    paint_shimmer_rect, rasterize_pointer_arrow,
};
pub use style::{CursorAgentIcon, TableCellTone, sample_diagram_image};

pub type SuggestionHandler = Rc<dyn Fn(&DocSuggestion, &mut Window, &mut App) + 'static>;
pub type VoidHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
pub type FollowingHandler = Rc<dyn Fn(Option<&str>, &mut Window, &mut App) + 'static>;
pub type TabHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type ResolveCommentHandler = Rc<dyn Fn(&DocComment, &mut Window, &mut App) + 'static>;
pub type ReplyCommentHandler = Rc<dyn Fn(&DocComment, &str, &mut Window, &mut App) + 'static>;
pub type CostFormatter = Rc<dyn Fn(f64) -> String + 'static>;
pub type AddRowHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Avatar mark rendered inside an agent's header face, comment pin, and popover.
#[derive(Clone)]
pub enum CursorAvatar {
    Icon(CursorAgentIcon),
    Monogram(SharedString),
    Image(ImageSource),
}

/// An AI agent collaborating in [`AgentCursors`].
#[derive(Clone)]
pub struct CursorAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub color: Option<Hsla>,
    pub avatar: Option<CursorAvatar>,
    pub tint: Option<Hsla>,
    pub cost: Option<f64>,
}

impl CursorAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            color: None,
            avatar: None,
            tint: None,
            cost: None,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn avatar(mut self, avatar: CursorAvatar) -> Self {
        self.avatar = Some(avatar);
        self
    }

    pub fn icon(mut self, icon: CursorAgentIcon) -> Self {
        self.avatar = Some(CursorAvatar::Icon(icon));
        self
    }

    pub fn tint(mut self, tint: Hsla) -> Self {
        self.tint = Some(tint);
        self
    }

    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = Some(cost);
        self
    }

    fn initial(&self) -> String {
        self.name
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "A".to_owned())
    }
}

/// Block kind inside [`AgentCursors`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocBlockKind {
    Title,
    Heading,
    #[default]
    Paragraph,
    Item,
    Code,
    Image,
    Table,
}

/// Horizontal float direction for an image [`DocBlock`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocFloat {
    Left,
    Right,
}

/// One cell inside a [`DocBlockKind::Table`] row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocTableCell {
    pub id: SharedString,
    pub text: SharedString,
    pub tone: Option<TableCellTone>,
}

impl DocTableCell {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            tone: None,
        }
    }

    pub fn tone(mut self, tone: TableCellTone) -> Self {
        self.tone = Some(tone);
        self
    }
}

/// One block in an [`AgentCursors`] document.
#[derive(Clone)]
pub struct DocBlock {
    pub id: SharedString,
    pub kind: DocBlockKind,
    pub text: SharedString,
    pub width: Option<f32>,
    pub ratio: Option<f32>,
    pub float: Option<DocFloat>,
    pub loading: bool,
    pub src: Option<ImageSource>,
    pub alt: Option<SharedString>,
    pub rows: Vec<Vec<DocTableCell>>,
    pub add_row: bool,
}

impl DocBlock {
    pub fn new(id: impl Into<SharedString>, kind: DocBlockKind) -> Self {
        Self {
            id: id.into(),
            kind,
            text: SharedString::default(),
            width: None,
            ratio: None,
            float: None,
            loading: false,
            src: None,
            alt: None,
            rows: Vec::new(),
            add_row: false,
        }
    }

    pub fn title(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, DocBlockKind::Title).text(text)
    }

    pub fn heading(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, DocBlockKind::Heading).text(text)
    }

    pub fn paragraph(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, DocBlockKind::Paragraph).text(text)
    }

    pub fn item(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, DocBlockKind::Item).text(text)
    }

    pub fn code(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, DocBlockKind::Code).text(text)
    }

    pub fn image(id: impl Into<SharedString>) -> Self {
        Self::new(id, DocBlockKind::Image)
    }

    pub fn table(
        id: impl Into<SharedString>,
        rows: impl IntoIterator<Item = Vec<DocTableCell>>,
    ) -> Self {
        Self::new(id, DocBlockKind::Table).rows(rows)
    }

    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = text.into();
        self
    }

    pub fn width(mut self, fraction: f32) -> Self {
        self.width = Some(fraction);
        self
    }

    pub fn ratio(mut self, ratio: f32) -> Self {
        self.ratio = Some(ratio);
        self
    }

    pub fn float(mut self, float: DocFloat) -> Self {
        self.float = Some(float);
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn src(mut self, src: impl Into<ImageSource>) -> Self {
        self.src = Some(src.into());
        self
    }

    pub fn alt(mut self, alt: impl Into<SharedString>) -> Self {
        let a = alt.into();
        self.alt = (!a.is_empty()).then_some(a);
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = Vec<DocTableCell>>) -> Self {
        self.rows = rows.into_iter().collect();
        self
    }

    pub fn add_row(mut self, add_row: bool) -> Self {
        self.add_row = add_row;
        self
    }
}

/// An inline edit suggestion proposed by an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocSuggestion {
    pub id: SharedString,
    pub agent: SharedString,
    pub block: SharedString,
    pub at: usize,
    pub remove: usize,
    pub insert: SharedString,
    pub note: Option<SharedString>,
}

impl DocSuggestion {
    pub fn new(
        id: impl Into<SharedString>,
        agent: impl Into<SharedString>,
        block: impl Into<SharedString>,
        at: usize,
    ) -> Self {
        Self {
            id: id.into(),
            agent: agent.into(),
            block: block.into(),
            at,
            remove: 0,
            insert: SharedString::default(),
            note: None,
        }
    }

    pub fn remove(mut self, count: usize) -> Self {
        self.remove = count;
        self
    }

    pub fn insert(mut self, text: impl Into<SharedString>) -> Self {
        self.insert = text.into();
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        let n = note.into();
        self.note = (!n.is_empty()).then_some(n);
        self
    }

    fn action_label(&self) -> &'static str {
        if self.remove > 0 && !self.insert.is_empty() {
            "suggests a rewrite"
        } else if self.remove > 0 {
            "suggests removing"
        } else {
            "suggests adding"
        }
    }
}

/// A comment pin anchored to a document block or character position.
#[derive(Clone, Debug, PartialEq)]
pub struct DocComment {
    pub id: SharedString,
    pub agent: SharedString,
    pub block: SharedString,
    pub at: Option<usize>,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub text: SharedString,
    pub open: bool,
}

impl DocComment {
    pub fn new(
        id: impl Into<SharedString>,
        agent: impl Into<SharedString>,
        block: impl Into<SharedString>,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            agent: agent.into(),
            block: block.into(),
            at: None,
            x: None,
            y: None,
            text: text.into(),
            open: false,
        }
    }

    pub fn at(mut self, offset: usize) -> Self {
        self.at = Some(offset);
        self
    }

    pub fn pos(mut self, x: f32, y: f32) -> Self {
        self.x = Some(x);
        self.y = Some(y);
        self
    }

    pub fn x(mut self, x: f32) -> Self {
        self.x = Some(x);
        self
    }

    pub fn y(mut self, y: f32) -> Self {
        self.y = Some(y);
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
}

/// Pointer anchor position on an image block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorPoint {
    Corner,
    Middle,
}

/// Live cursor state for one agent in [`AgentCursors`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentCursor {
    pub block: SharedString,
    pub at: Option<usize>,
    pub in_target: Option<SharedString>,
    pub select: Option<(usize, usize)>,
    pub point: Option<CursorPoint>,
    pub doing: Option<SharedString>,
    pub typing: bool,
    pub press: bool,
}

impl AgentCursor {
    pub fn new(block: impl Into<SharedString>) -> Self {
        Self {
            block: block.into(),
            at: None,
            in_target: None,
            select: None,
            point: None,
            doing: None,
            typing: false,
            press: false,
        }
    }

    pub fn at(mut self, offset: usize) -> Self {
        self.at = Some(offset);
        self
    }

    pub fn in_target(mut self, target: impl Into<SharedString>) -> Self {
        let t = target.into();
        self.in_target = (!t.is_empty()).then_some(t);
        self
    }

    pub fn select(mut self, start: usize, end: usize) -> Self {
        self.select = Some((start.min(end), start.max(end)));
        self
    }

    pub fn point(mut self, point: CursorPoint) -> Self {
        self.point = Some(point);
        self
    }

    pub fn doing(mut self, doing: impl Into<SharedString>) -> Self {
        let d = doing.into();
        self.doing = (!d.is_empty()).then_some(d);
        self
    }

    pub fn typing(mut self, typing: bool) -> Self {
        self.typing = typing;
        self
    }

    pub fn press(mut self, press: bool) -> Self {
        self.press = press;
        self
    }
}

/// One tab shown above the [`AgentCursors`] sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocTab {
    pub id: SharedString,
    pub label: SharedString,
}

impl DocTab {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// Deterministic overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct AgentCursorsPin {
    pub open_suggestion: Option<SharedString>,
    pub open_comments: Vec<SharedString>,
    pub freeze: Option<Duration>,
}

/// Default USD cost formatter matching upstream `formatCost`:
/// `$0.00`, or `<$0.01` when `0 < |amount| < 0.005`.
pub fn format_cost(amount: f64) -> String {
    if !amount.is_finite() {
        return "$0.00".to_owned();
    }
    let sign = if amount < 0.0 { "-" } else { "" };
    let abs = amount.abs();
    if abs > 0.0 && abs < 0.005 {
        return format!("{sign}<$0.01");
    }
    let cents = (abs * 100.0).round() as u64;
    let whole = cents / 100;
    let frac = cents % 100;
    format!("{sign}${}.{frac:02}", format_grouped(whole))
}

fn splice_chars(source: &str, at: usize, remove: usize, insert: &str) -> (String, usize, usize) {
    let chars: Vec<char> = source.chars().collect();
    let start = at.min(chars.len());
    let end = start.saturating_add(remove).min(chars.len());
    let removed = end - start;
    let mut out = String::with_capacity(source.len() + insert.len());
    for &c in &chars[..start] {
        out.push(c);
    }
    out.push_str(insert);
    for &c in &chars[end..] {
        out.push(c);
    }
    (out, start, removed)
}

/// Applies `id` from `suggestions` into the matching [`DocBlock`] (including
/// nested [`DocTableCell`]s), removes the accepted suggestion, and shifts later
/// suggestions in the same block by `insert.chars().count() - removed`.
pub fn accept_suggestion(
    blocks: &[DocBlock],
    suggestions: &[DocSuggestion],
    id: &str,
) -> (Vec<DocBlock>, Vec<DocSuggestion>) {
    let Some(target) = suggestions.iter().find(|s| s.id.as_ref() == id) else {
        return (blocks.to_vec(), suggestions.to_vec());
    };

    let mut next_blocks = blocks.to_vec();
    let insert_len = target.insert.chars().count();
    let mut splice_info: Option<(usize, usize)> = None;

    for block in &mut next_blocks {
        if block.id == target.block {
            let (updated, start, removed) = splice_chars(
                block.text.as_ref(),
                target.at,
                target.remove,
                target.insert.as_ref(),
            );
            block.text = updated.into();
            splice_info = Some((start, removed));
            break;
        }
        if block.kind == DocBlockKind::Table {
            'rows: for row in &mut block.rows {
                for cell in row {
                    if cell.id == target.block {
                        let (updated, start, removed) = splice_chars(
                            cell.text.as_ref(),
                            target.at,
                            target.remove,
                            target.insert.as_ref(),
                        );
                        cell.text = updated.into();
                        splice_info = Some((start, removed));
                        break 'rows;
                    }
                }
            }
            if splice_info.is_some() {
                break;
            }
        }
    }

    let (start, removed) = splice_info.unwrap_or((target.at, target.remove));
    let old_end = start + removed;
    let new_end = start + insert_len;
    let delta = insert_len as isize - removed as isize;

    let next_suggestions = suggestions
        .iter()
        .filter(|s| s.id.as_ref() != id)
        .cloned()
        .map(|mut s| {
            if s.block == target.block {
                if s.at >= old_end {
                    s.at = (s.at as isize + delta).max(0) as usize;
                } else if s.at > start {
                    s.at = new_end;
                }
            }
            s
        })
        .collect();

    (next_blocks, next_suggestions)
}

struct CommentInputEntry {
    input: Entity<InputState>,
    draft: SharedString,
    suppress: Rc<Cell<bool>>,
    _sub: Subscription,
}

struct CursorsState {
    following: Option<SharedString>,
    active_tab: Option<SharedString>,
    open_suggestion: Option<SharedString>,
    comment_open_overrides: HashMap<SharedString, bool>,
    reply_inputs: HashMap<SharedString, CommentInputEntry>,
    on_reply: Option<ReplyCommentHandler>,
    latest_comments: HashMap<SharedString, DocComment>,
    arrow_cache: HashMap<([u8; 4], [u8; 4]), Arc<RenderImage>>,
    root_width: Cell<Pixels>,
    started: Instant,
}

impl CursorsState {
    fn new(
        default_following: Option<SharedString>,
        default_tab: Option<SharedString>,
        init_width: Pixels,
    ) -> Self {
        Self {
            following: default_following,
            active_tab: default_tab,
            open_suggestion: None,
            comment_open_overrides: HashMap::new(),
            reply_inputs: HashMap::new(),
            on_reply: None,
            latest_comments: HashMap::new(),
            arrow_cache: HashMap::new(),
            root_width: Cell::new(init_width),
            started: Instant::now(),
        }
    }

    fn ensure_arrow(&mut self, fill: Hsla, stroke: Hsla) -> Arc<RenderImage> {
        let key = (color_key(fill), color_key(stroke));
        self.arrow_cache
            .entry(key)
            .or_insert_with(|| rasterize_pointer_arrow(fill, stroke))
            .clone()
    }
}

/// Interactive multiplayer document with live agent cursors, inline suggestions,
/// comment pins, images, code blocks, tables, and optional tabs.
#[derive(IntoElement)]
pub struct AgentCursors {
    id: ElementId,
    title: SharedString,
    agents: Vec<CursorAgent>,
    blocks: Vec<DocBlock>,
    suggestions: Vec<DocSuggestion>,
    comments: Vec<DocComment>,
    cursors: HashMap<SharedString, Option<AgentCursor>>,
    following: Option<Option<SharedString>>,
    default_following: Option<SharedString>,
    height: Option<Pixels>,
    tabs: Vec<DocTab>,
    tab: Option<SharedString>,
    default_tab: Option<SharedString>,
    width: Option<Pixels>,
    format_cost: Option<CostFormatter>,
    on_accept: Option<SuggestionHandler>,
    on_reject: Option<SuggestionHandler>,
    on_accept_all: Option<VoidHandler>,
    on_following_change: Option<FollowingHandler>,
    on_tab_change: Option<TabHandler>,
    on_resolve_comment: Option<ResolveCommentHandler>,
    on_reply: Option<ReplyCommentHandler>,
    on_add_row: Option<AddRowHandler>,
    pin: Option<AgentCursorsPin>,
}

impl AgentCursors {
    pub fn new(
        id: impl Into<ElementId>,
        agents: impl IntoIterator<Item = CursorAgent>,
        blocks: impl IntoIterator<Item = DocBlock>,
    ) -> Self {
        Self {
            id: id.into(),
            title: "Untitled".into(),
            agents: agents.into_iter().collect(),
            blocks: blocks.into_iter().collect(),
            suggestions: Vec::new(),
            comments: Vec::new(),
            cursors: HashMap::new(),
            following: None,
            default_following: None,
            height: None,
            tabs: Vec::new(),
            tab: None,
            default_tab: None,
            width: None,
            format_cost: None,
            on_accept: None,
            on_reject: None,
            on_accept_all: None,
            on_following_change: None,
            on_tab_change: None,
            on_resolve_comment: None,
            on_reply: None,
            on_add_row: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn suggestions(mut self, suggestions: impl IntoIterator<Item = DocSuggestion>) -> Self {
        self.suggestions = suggestions.into_iter().collect();
        self
    }

    pub fn comments(mut self, comments: impl IntoIterator<Item = DocComment>) -> Self {
        self.comments = comments.into_iter().collect();
        self
    }

    pub fn cursors(
        mut self,
        cursors: impl IntoIterator<Item = (impl Into<SharedString>, Option<AgentCursor>)>,
    ) -> Self {
        for (k, v) in cursors {
            self.cursors.insert(k.into(), v);
        }
        self
    }

    pub fn cursor(mut self, agent_id: impl Into<SharedString>, cursor: AgentCursor) -> Self {
        self.cursors.insert(agent_id.into(), Some(cursor));
        self
    }

    pub fn following(mut self, agent_id: Option<impl Into<SharedString>>) -> Self {
        self.following = Some(agent_id.map(Into::into));
        self
    }

    pub fn default_following(mut self, agent_id: impl Into<SharedString>) -> Self {
        self.default_following = Some(agent_id.into());
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    pub fn tabs(mut self, tabs: impl IntoIterator<Item = DocTab>) -> Self {
        self.tabs = tabs.into_iter().collect();
        self
    }

    pub fn tab(mut self, tab_id: impl Into<SharedString>) -> Self {
        self.tab = Some(tab_id.into());
        self
    }

    pub fn default_tab(mut self, tab_id: impl Into<SharedString>) -> Self {
        self.default_tab = Some(tab_id.into());
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn format_cost(mut self, formatter: impl Fn(f64) -> String + 'static) -> Self {
        self.format_cost = Some(Rc::new(formatter));
        self
    }

    pub fn on_accept(
        mut self,
        handler: impl Fn(&DocSuggestion, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_accept = Some(Rc::new(handler));
        self
    }

    pub fn on_reject(
        mut self,
        handler: impl Fn(&DocSuggestion, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reject = Some(Rc::new(handler));
        self
    }

    pub fn on_accept_all(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_accept_all = Some(Rc::new(handler));
        self
    }

    pub fn on_following_change(
        mut self,
        handler: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_following_change = Some(Rc::new(handler));
        self
    }

    pub fn on_tab_change(
        mut self,
        handler: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_tab_change = Some(Rc::new(handler));
        self
    }

    pub fn on_resolve_comment(
        mut self,
        handler: impl Fn(&DocComment, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_resolve_comment = Some(Rc::new(handler));
        self
    }

    pub fn on_reply(
        mut self,
        handler: impl Fn(&DocComment, &str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reply = Some(Rc::new(handler));
        self
    }

    pub fn on_add_row(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_add_row = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentCursorsPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

// --- Inline rich-text layout engine -----------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpanKind {
    Normal,
    Del,
    Ins,
}

#[derive(Clone, Debug)]
struct LogicalSpan {
    kind: SpanKind,
    text: String,
    orig_start: usize,
    sug_id: Option<SharedString>,
    agent_color: Option<Hsla>,
    select_bg: Option<Hsla>,
    mark_opacity: f32,
}

#[derive(Clone)]
struct PlacedRun {
    kind: SpanKind,
    text: String,
    orig_start: usize,
    ins_start: usize,
    line_idx: usize,
    x: f32,
    width: f32,
    line: Arc<ShapedLine>,
    color: Hsla,
    sug_id: Option<SharedString>,
    agent_color: Option<Hsla>,
    select_bg: Option<Hsla>,
    mark_opacity: f32,
}

#[derive(Clone, Copy, Debug)]
struct SugHitRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

struct TextLayout {
    runs: Vec<PlacedRun>,
    line_count: usize,
    line_height: f32,
    font_size: Pixels,
    letter_spacing: Pixels,
    font_spec: Font,
    sug_rects: HashMap<SharedString, Vec<SugHitRect>>,
}

struct TextStyleSpec {
    font_spec: Font,
    font_size: Pixels,
    line_height: f32,
    letter_spacing: Pixels,
    base_color: Hsla,
    muted_color: Hsla,
    ink_color: Hsla,
    preserve_newlines: bool,
}

fn shape_tracked(
    text: &str,
    font_spec: &Font,
    font_size: Pixels,
    letter_spacing: Pixels,
    color: Hsla,
    window: &mut Window,
) -> (Arc<ShapedLine>, f32) {
    let shared: SharedString = text.to_owned().into();
    let run = TextRun {
        len: shared.len(),
        font: font_spec.clone(),
        color,
        ..Default::default()
    };
    let line = window
        .text_system()
        .shape_line(shared, font_size, &[run], None);
    let glyph_count: usize = line.runs.iter().map(|r| r.glyphs.len()).sum();
    let width = (f32::from(line.width) + f32::from(letter_spacing) * glyph_count as f32).max(0.0);
    (Arc::new(line), width)
}

fn emit_normal_with_selections(
    out: &mut Vec<LogicalSpan>,
    chars: &[char],
    range_start: usize,
    range_end: usize,
    selections: &[(usize, usize, Hsla)],
) {
    if range_start >= range_end {
        return;
    }
    let mut cuts = vec![range_start, range_end];
    for &(s0, s1, _) in selections {
        if s0 > range_start && s0 < range_end {
            cuts.push(s0);
        }
        if s1 > range_start && s1 < range_end {
            cuts.push(s1);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();

    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a >= b {
            continue;
        }
        let select_bg = selections
            .iter()
            .find(|&&(s0, s1, _)| a >= s0 && b <= s1)
            .map(|&(_, _, col)| col);
        out.push(LogicalSpan {
            kind: SpanKind::Normal,
            text: chars[a..b].iter().collect(),
            orig_start: a,
            sug_id: None,
            agent_color: None,
            select_bg,
            mark_opacity: 1.0,
        });
    }
}

fn tokenize_span(span: &LogicalSpan, preserve_newlines: bool) -> Vec<(String, usize, usize, bool)> {
    // Returns (chunk_text, char_offset_from_span_start, char_len, is_newline)
    let mut tokens = Vec::new();
    let chars: Vec<char> = span.text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\n' {
            tokens.push((String::new(), i, 1, true));
            i += 1;
            continue;
        }
        if preserve_newlines {
            let start = i;
            if chars[i] == ' ' || chars[i] == '\t' {
                while i < chars.len() && (chars[i] == ' ' || chars[i] == '\t') {
                    i += 1;
                }
            } else {
                while i < chars.len() && chars[i] != ' ' && chars[i] != '\t' && chars[i] != '\n' {
                    i += 1;
                }
            }
            let s: String = chars[start..i].iter().collect();
            tokens.push((s, start, i - start, false));
        } else {
            let start = i;
            // Leading spaces attach to the following word if any, or stand alone.
            while i < chars.len() && chars[i] != '\n' && chars[i].is_whitespace() {
                i += 1;
            }
            while i < chars.len() && chars[i] != '\n' && !chars[i].is_whitespace() {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            tokens.push((s, start, i - start, false));
        }
    }
    tokens
}

fn layout_text_block(
    text: &str,
    suggestions: &[(&DocSuggestion, Hsla, f32)],
    selections: &[(usize, usize, Hsla)],
    max_width: f32,
    spec: &TextStyleSpec,
    window: &mut Window,
) -> TextLayout {
    let chars: Vec<char> = text.chars().collect();
    let mut sorted_sugs: Vec<(&DocSuggestion, Hsla, f32)> = suggestions.to_vec();
    sorted_sugs.sort_by_key(|(s, _, _)| s.at);

    let mut logical = Vec::new();
    let mut pos = 0usize;
    for &(sug, agent_col, mark_op) in &sorted_sugs {
        let at = sug.at.min(chars.len());
        if at > pos {
            emit_normal_with_selections(&mut logical, &chars, pos, at, selections);
        }
        let del_end = at.saturating_add(sug.remove).min(chars.len());
        if del_end > at {
            logical.push(LogicalSpan {
                kind: SpanKind::Del,
                text: chars[at..del_end].iter().collect(),
                orig_start: at,
                sug_id: Some(sug.id.clone()),
                agent_color: Some(agent_col),
                select_bg: None,
                mark_opacity: mark_op,
            });
        }
        if !sug.insert.is_empty() {
            logical.push(LogicalSpan {
                kind: SpanKind::Ins,
                text: sug.insert.to_string(),
                orig_start: at,
                sug_id: Some(sug.id.clone()),
                agent_color: Some(agent_col),
                select_bg: None,
                mark_opacity: mark_op,
            });
        }
        pos = pos.max(del_end);
    }
    if pos < chars.len() {
        emit_normal_with_selections(&mut logical, &chars, pos, chars.len(), selections);
    }

    let mut runs = Vec::new();
    let mut line_idx = 0usize;
    let mut cur_x = 0.0f32;
    let wrap_w = max_width.max(40.0);

    for span in &logical {
        let col = match span.kind {
            SpanKind::Normal => spec.base_color,
            SpanKind::Del => spec.muted_color.opacity(span.mark_opacity.max(0.45)),
            SpanKind::Ins => spec.ink_color,
        };
        let tokens = tokenize_span(span, spec.preserve_newlines);
        for (mut tok_text, char_off, _char_len, is_nl) in tokens {
            if is_nl {
                line_idx += 1;
                cur_x = 0.0;
                continue;
            }
            if tok_text.is_empty() {
                continue;
            }
            let (mut shaped, mut tok_w) = shape_tracked(
                &tok_text,
                &spec.font_spec,
                spec.font_size,
                spec.letter_spacing,
                col,
                window,
            );
            let mut adj_off = char_off;
            if cur_x > 0.0 && cur_x + tok_w > wrap_w && !tok_text.trim().is_empty() {
                line_idx += 1;
                cur_x = 0.0;
                if !spec.preserve_newlines && tok_text.starts_with(' ') {
                    let trimmed = tok_text.trim_start_matches(' ');
                    let dropped = tok_text.chars().count() - trimmed.chars().count();
                    tok_text = trimmed.to_owned();
                    adj_off += dropped;
                    let (re_shaped, re_w) = shape_tracked(
                        &tok_text,
                        &spec.font_spec,
                        spec.font_size,
                        spec.letter_spacing,
                        col,
                        window,
                    );
                    shaped = re_shaped;
                    tok_w = re_w;
                }
            }
            runs.push(PlacedRun {
                kind: span.kind,
                text: tok_text,
                orig_start: if span.kind == SpanKind::Ins {
                    span.orig_start
                } else {
                    span.orig_start + adj_off
                },
                ins_start: if span.kind == SpanKind::Ins {
                    adj_off
                } else {
                    0
                },
                line_idx,
                x: cur_x,
                width: tok_w,
                line: shaped,
                color: col,
                sug_id: span.sug_id.clone(),
                agent_color: span.agent_color,
                select_bg: span.select_bg,
                mark_opacity: span.mark_opacity,
            });
            cur_x += tok_w;
        }
    }

    let mut sug_rects: HashMap<SharedString, Vec<SugHitRect>> = HashMap::new();
    for run in &runs {
        let Some(ref sid) = run.sug_id else {
            continue;
        };
        let rect = SugHitRect {
            x: run.x,
            y: run.line_idx as f32 * spec.line_height,
            w: run.width.max(4.0),
            h: spec.line_height,
        };
        let list = sug_rects.entry(sid.clone()).or_default();
        if let Some(last) = list.last_mut()
            && (last.y - rect.y).abs() < 0.5
            && (last.x + last.w - rect.x).abs() <= 2.5
        {
            last.w = (rect.x + rect.w) - last.x;
        } else {
            list.push(rect);
        }
    }

    TextLayout {
        runs,
        line_count: line_idx + 1,
        line_height: spec.line_height,
        font_size: spec.font_size,
        letter_spacing: spec.letter_spacing,
        font_spec: spec.font_spec.clone(),
        sug_rects,
    }
}

impl TextLayout {
    fn total_height(&self) -> f32 {
        self.line_count.max(1) as f32 * self.line_height
    }

    fn prefix_width(&self, text: &str, char_count: usize, window: &mut Window) -> f32 {
        if char_count == 0 {
            return 0.0;
        }
        let prefix: String = text.chars().take(char_count).collect();
        shape_tracked(
            &prefix,
            &self.font_spec,
            self.font_size,
            self.letter_spacing,
            Hsla::black(),
            window,
        )
        .1
    }

    fn ins_caret_pos(
        &self,
        sug_id: &str,
        offset: Option<usize>,
        window: &mut Window,
    ) -> Option<(f32, f32)> {
        let ins_runs: Vec<&PlacedRun> = self
            .runs
            .iter()
            .filter(|r| r.kind == SpanKind::Ins && r.sug_id.as_deref() == Some(sug_id))
            .collect();
        if ins_runs.is_empty() {
            return None;
        }
        if let Some(off) = offset {
            for r in &ins_runs {
                let len = r.text.chars().count();
                if off >= r.ins_start && off <= r.ins_start + len {
                    let dx = self.prefix_width(&r.text, off - r.ins_start, window);
                    return Some((r.x + dx, r.line_idx as f32 * self.line_height));
                }
            }
        }
        let last = ins_runs.last()?;
        Some((last.x + last.width, last.line_idx as f32 * self.line_height))
    }

    fn orig_caret_pos(&self, target_char: usize, window: &mut Window) -> (f32, f32) {
        let mut boundary_hit: Option<(f32, f32)> = None;
        for r in &self.runs {
            if r.kind == SpanKind::Ins {
                continue;
            }
            let len = r.text.chars().count();
            if target_char >= r.orig_start && target_char < r.orig_start + len {
                let dx = self.prefix_width(&r.text, target_char - r.orig_start, window);
                return (r.x + dx, r.line_idx as f32 * self.line_height);
            }
            if target_char == r.orig_start + len && boundary_hit.is_none() {
                boundary_hit = Some((r.x + r.width, r.line_idx as f32 * self.line_height));
            }
        }
        if let Some(hit) = boundary_hit {
            return hit;
        }
        if let Some(last) = self.runs.last() {
            (last.x + last.width, last.line_idx as f32 * self.line_height)
        } else {
            (0.0, 0.0)
        }
    }
}

fn paint_text_layout(layout: &TextLayout, origin: Point<Pixels>, window: &mut Window) {
    let lh = px(layout.line_height);
    let sf = window.scale_factor();

    // 1. Background tints (selections & <ins> tint)
    for run in &layout.runs {
        let top = origin.y + px(run.line_idx as f32 * layout.line_height);
        if let Some(sel_bg) = run.select_bg {
            let b = Bounds::new(
                point(origin.x + px(run.x), top + px(1.)),
                size(px(run.width), (lh - px(2.)).max(px(4.))),
            );
            window.paint_quad(quad(
                b,
                Corners::all(px(2.)),
                sel_bg,
                Edges::all(px(0.)),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));
        }
        if run.kind == SpanKind::Ins
            && let Some(ac) = run.agent_color
        {
            let b = Bounds::new(
                point(origin.x + px(run.x), top + px(1.)),
                size(px(run.width), (lh - px(2.)).max(px(4.))),
            );
            window.paint_quad(quad(
                b,
                Corners::all(px(3.)),
                ac.opacity(0.12 * run.mark_opacity),
                Edges::all(px(0.)),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));
        }
    }

    // 2. Shaped glyphs + <del> strikethrough & <ins> underline
    for run in &layout.runs {
        let top = origin.y + px(run.line_idx as f32 * layout.line_height);
        let ascent = run.line.ascent.round();
        let descent = run.line.descent.round();
        let box_h = ascent + descent;
        let baseline = top + (lh - box_h) * 0.5 + ascent;
        let snapped = px((f32::from(baseline) * sf + 0.5).floor() / sf);
        let glyph_origin = point(origin.x + px(run.x), snapped);

        let mut idx = 0usize;
        for tr in &run.line.runs {
            for glyph in &tr.glyphs {
                let pos = glyph_origin
                    + glyph.position
                    + point(tracked_offset(layout.letter_spacing, idx), px(0.));
                if glyph.is_emoji {
                    let _ = window.paint_emoji(pos, tr.font_id, glyph.id, layout.font_size);
                } else {
                    let _ =
                        window.paint_glyph(pos, tr.font_id, glyph.id, layout.font_size, run.color);
                }
                idx += 1;
            }
        }

        if let Some(ac) = run.agent_color {
            let dec_col = ac.opacity(run.mark_opacity);
            match run.kind {
                SpanKind::Del => {
                    let strike_y = top + lh * 0.52;
                    window.paint_quad(quad(
                        Bounds::new(
                            point(origin.x + px(run.x), strike_y),
                            size(px(run.width), px(1.5)),
                        ),
                        Corners::all(px(0.5)),
                        dec_col,
                        Edges::all(px(0.)),
                        Hsla::transparent_black(),
                        BorderStyle::Solid,
                    ));
                }
                SpanKind::Ins => {
                    let under_y = (snapped + px(3.5)).min(top + lh - px(1.5));
                    window.paint_quad(quad(
                        Bounds::new(
                            point(origin.x + px(run.x), under_y),
                            size(px(run.width), px(1.5)),
                        ),
                        Corners::all(px(0.5)),
                        dec_col,
                        Edges::all(px(0.)),
                        Hsla::transparent_black(),
                        BorderStyle::Solid,
                    ));
                }
                SpanKind::Normal => {}
            }
        }
    }
}

// --- Frame anchor collection (exact Frame-1 cursor placement) ----------------

#[derive(Default)]
struct FrameAnchors {
    sheet: Option<Bounds<Pixels>>,
    blocks: HashMap<SharedString, Bounds<Pixels>>,
    add_rows: HashMap<SharedString, Bounds<Pixels>>,
}

#[derive(Clone)]
struct CursorDrawItem {
    target_id: SharedString,
    is_add_row: bool,
    is_free: bool,
    point_mode: Option<CursorPoint>,
    local_offset: (f32, f32),
    line_height: f32,
    agent_color: Hsla,
    arrow_img: Arc<RenderImage>,
    name: SharedString,
    cost_text: Option<SharedString>,
    doing: Option<SharedString>,
    alpha: f32,
    caret_alpha: f32,
}

#[derive(Clone, Copy)]
struct BlockRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

fn is_add_row_target(t: &str) -> bool {
    matches!(t, "add" | "addRow" | "add-row")
}

fn render_avatar_mark(
    agent: &CursorAgent,
    size_px: Pixels,
    color: Hsla,
    font_size: Pixels,
) -> AnyElement {
    match &agent.avatar {
        Some(CursorAvatar::Icon(icon)) => {
            let ic = *icon;
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, (), window, _| {
                    paint_agent_icon(ic, b, color, window);
                },
            )
            .flex_none()
            .size(size_px)
            .into_any_element()
        }
        Some(CursorAvatar::Image(src)) => img(src.clone())
            .flex_none()
            .size(size_px)
            .rounded_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        Some(CursorAvatar::Monogram(text)) => div()
            .flex_none()
            .size(size_px)
            .flex()
            .items_center()
            .justify_center()
            .text_size(font_size)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(text.clone())
            .into_any_element(),
        None => div()
            .flex_none()
            .size(size_px)
            .flex()
            .items_center()
            .justify_center()
            .text_size(font_size)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(agent.initial())
            .into_any_element(),
    }
}

struct BlockRenderContext<'a> {
    root_id: &'a ElementId,
    theme: &'a RiffTheme,
    look: &'a Look,
    agents_by_id: &'a HashMap<SharedString, &'a CursorAgent>,
    suggestions: &'a [DocSuggestion],
    cursors: &'a HashMap<SharedString, Option<AgentCursor>>,
    following: Option<&'a str>,
    anchors: Rc<RefCell<FrameAnchors>>,
    state: Entity<CursorsState>,
    on_add_row: Option<AddRowHandler>,
    shimmer_phase: f32,
    sug_popover_anchors: HashMap<SharedString, (f32, f32, f32)>,
    block_rects: HashMap<SharedString, BlockRect>,
    text_caret_positions: HashMap<SharedString, (f32, f32, f32)>,
    comment_text_positions: HashMap<SharedString, (f32, f32)>,
    comments: &'a [DocComment],
}

impl<'a> BlockRenderContext<'a> {
    fn agent_color(&self, agent_id: &str) -> Hsla {
        self.agents_by_id
            .get(agent_id)
            .and_then(|a| a.color)
            .unwrap_or(self.look.agent)
    }

    fn dim_opacity(&self, agent_id: &str, dimmed: f32) -> f32 {
        match self.following {
            Some(f) if f != agent_id => dimmed,
            _ => 1.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_text_element(
        &mut self,
        target_id: &SharedString,
        text: &str,
        width: f32,
        sheet_x: f32,
        sheet_y: f32,
        spec: &TextStyleSpec,
        window: &mut Window,
    ) -> (AnyElement, f32) {
        let block_sugs: Vec<(&DocSuggestion, Hsla, f32)> = self
            .suggestions
            .iter()
            .filter(|s| &s.block == target_id)
            .map(|s| {
                let col = self.agent_color(s.agent.as_ref());
                let op = self.dim_opacity(s.agent.as_ref(), 0.25);
                (s, col, op)
            })
            .collect();

        let selections: Vec<(usize, usize, Hsla)> = self
            .cursors
            .iter()
            .filter_map(|(aid, opt)| {
                let cur = opt.as_ref()?;
                let matches = &cur.block == target_id || cur.in_target.as_ref() == Some(target_id);
                if !matches {
                    return None;
                }
                let (s0, s1) = cur.select?;
                if s0 >= s1 {
                    return None;
                }
                let col = self.agent_color(aid.as_ref());
                let op = self.dim_opacity(aid.as_ref(), 0.22);
                Some((s0, s1, col.opacity(0.20 * op)))
            })
            .collect();

        let layout = Rc::new(layout_text_block(
            text,
            &block_sugs,
            &selections,
            width,
            spec,
            window,
        ));
        let total_h = layout.total_height();

        // Record caret offsets for every cursor targeting this text block/cell
        for (aid, opt) in self.cursors {
            let Some(cur) = opt.as_ref() else {
                continue;
            };
            let matches_block = &cur.block == target_id;
            let matches_cell = cur.in_target.as_ref() == Some(target_id);
            if !matches_block && !matches_cell {
                continue;
            }
            if let Some(ref in_t) = cur.in_target
                && is_add_row_target(in_t.as_ref())
            {
                continue;
            }
            let pos = if let Some(ref in_t) = cur.in_target
                && let Some(p) = layout.ins_caret_pos(in_t.as_ref(), cur.at, window)
            {
                p
            } else if let Some(at) = cur.at {
                layout.orig_caret_pos(at, window)
            } else {
                layout.orig_caret_pos(text.chars().count(), window)
            };
            self.text_caret_positions
                .insert(aid.clone(), (pos.0, pos.1, spec.line_height));
        }

        // Record comment character anchors in this block
        for comment in self.comments {
            if &comment.block == target_id
                && let Some(at) = comment.at
            {
                let (cx, cy) = layout.orig_caret_pos(at, window);
                self.comment_text_positions
                    .insert(comment.id.clone(), (sheet_x + cx, sheet_y + cy));
            }
        }

        // Record suggestion popover anchors & build clickable suggestion overlays
        let mut hit_els: Vec<AnyElement> = Vec::new();
        for (sug, _, _) in &block_sugs {
            if let Some(rects) = layout.sug_rects.get(&sug.id) {
                if let Some(first) = rects.first() {
                    self.sug_popover_anchors.insert(
                        sug.id.clone(),
                        (sheet_x + first.x, sheet_y + first.y, first.h),
                    );
                }
                for (r_idx, rect) in rects.iter().enumerate() {
                    let st_click = self.state.clone();
                    let sid = sug.id.clone();
                    let label = if r_idx == 0 {
                        format!("Suggestion {}", sug.id)
                    } else {
                        format!("Suggestion {} part {}", sug.id, r_idx + 1)
                    };
                    hit_els.push(
                        div()
                            .id(ElementId::from((
                                self.root_id.clone(),
                                format!("sug-{}-{r_idx}", sug.id),
                            )))
                            .role(Role::Button)
                            .aria_label(label)
                            .test_support()
                            .absolute()
                            .left(px(rect.x))
                            .top(px(rect.y))
                            .w(px(rect.w))
                            .h(px(rect.h))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_click.update(cx, |s, cx| {
                                    if s.open_suggestion.as_ref() == Some(&sid) {
                                        s.open_suggestion = None;
                                    } else {
                                        s.open_suggestion = Some(sid.clone());
                                    }
                                    cx.notify();
                                });
                            })
                            .into_any_element(),
                    );
                }
            }
        }

        let anchors = self.anchors.clone();
        let tid = target_id.clone();
        let lay_paint = layout;
        let el = div()
            .relative()
            .w_full()
            .h(px(total_h))
            .child(
                canvas(
                    move |b: Bounds<Pixels>, _, _| {
                        anchors.borrow_mut().blocks.insert(tid.clone(), b);
                    },
                    move |b: Bounds<Pixels>, (), window, _| {
                        paint_text_layout(&lay_paint, b.origin, window);
                    },
                )
                .size_full(),
            )
            .children(hit_els)
            .into_any_element();

        (el, total_h)
    }

    fn text_spec(&self, kind: DocBlockKind) -> TextStyleSpec {
        match kind {
            DocBlockKind::Title => {
                let mut f = font(self.theme.font_family.clone());
                f.weight = FontWeight(650.0);
                TextStyleSpec {
                    font_spec: f,
                    font_size: px(22.),
                    line_height: 28.0,
                    letter_spacing: px(22.0 * -0.022),
                    base_color: self.look.ink,
                    muted_color: self.look.muted,
                    ink_color: self.look.ink,
                    preserve_newlines: false,
                }
            }
            DocBlockKind::Heading => {
                let mut f = font(self.theme.font_family.clone());
                f.weight = FontWeight::SEMIBOLD;
                TextStyleSpec {
                    font_spec: f,
                    font_size: px(15.5),
                    line_height: 24.0,
                    letter_spacing: px(15.5 * -0.012),
                    base_color: self.look.ink,
                    muted_color: self.look.muted,
                    ink_color: self.look.ink,
                    preserve_newlines: false,
                }
            }
            DocBlockKind::Code => {
                let f = font(self.theme.font_mono.clone());
                TextStyleSpec {
                    font_spec: f,
                    font_size: px(12.5),
                    line_height: 20.0,
                    letter_spacing: px(0.),
                    base_color: self.look.ink,
                    muted_color: self.look.muted,
                    ink_color: self.look.ink,
                    preserve_newlines: true,
                }
            }
            _ => {
                let f = font(self.theme.font_family.clone());
                TextStyleSpec {
                    font_spec: f,
                    font_size: px(14.),
                    line_height: 23.0,
                    letter_spacing: px(0.),
                    base_color: self.look.text,
                    muted_color: self.look.muted,
                    ink_color: self.look.ink,
                    preserve_newlines: false,
                }
            }
        }
    }

    fn render_image_block(
        &mut self,
        block: &DocBlock,
        avail_w: f32,
        sheet_x: f32,
        sheet_y: f32,
        use_fraction: bool,
        window: &mut Window,
    ) -> (AnyElement, f32, f32) {
        let w_frac = block.width.unwrap_or(1.0).clamp(0.15, 1.0);
        let ratio = block.ratio.unwrap_or(16.0 / 9.0).max(0.25);
        let img_w = if use_fraction {
            (avail_w * w_frac).round()
        } else {
            avail_w.round()
        };
        let img_h = (img_w / ratio).round();

        // Check if any agent cursor holds this image block
        let holder: Option<(SharedString, Hsla, f32)> = {
            let mut found: Option<(SharedString, Hsla, f32)> = None;
            for (aid, opt) in self.cursors {
                if let Some(cur) = opt.as_ref()
                    && cur.block == block.id
                {
                    let col = self.agent_color(aid.as_ref());
                    let op = self.dim_opacity(aid.as_ref(), 0.22);
                    let is_followed = self.following == Some(aid.as_ref());
                    if found.is_none() || is_followed {
                        found = Some((aid.clone(), col, op));
                    }
                }
            }
            found
        };

        let shimmer_base = self.look.shimmer;
        let shimmer_shine = self.look.shine;
        let shimmer_phase = self.shimmer_phase;
        let frame_inner: AnyElement = if block.loading {
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, (), window, _| {
                    paint_shimmer_rect(
                        b,
                        px(12.),
                        shimmer_base,
                        shimmer_shine,
                        shimmer_phase,
                        window,
                    );
                },
            )
            .size_full()
            .into_any_element()
        } else if let Some(ref src) = block.src {
            img(src.clone())
                .size_full()
                .rounded(px(12.))
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else {
            div()
                .size_full()
                .rounded(px(12.))
                .bg(self.look.shimmer)
                .into_any_element()
        };

        let anchors = self.anchors.clone();
        let bid = block.id.clone();
        let frame_probe = canvas(
            move |b: Bounds<Pixels>, _, _| {
                anchors.borrow_mut().blocks.insert(bid.clone(), b);
            },
            |_, _, _, _| {},
        )
        .size_full();

        let held_overlay = holder.map(|(_, col, op)| {
            let ring_col = col.opacity(op);
            let handle_fill = self.look.handle_fill;
            let pill_fg = contrast_on(col);
            let px_w = (1200.0 * w_frac).round() as u32;
            let px_h = (1200.0 * w_frac / ratio).round() as u32;
            let mut tnum_semi = font(self.theme.font_family.clone());
            tnum_semi.features = tabular_figures();
            tnum_semi.weight = FontWeight::SEMIBOLD;

            let handle = |left: bool, top: bool| {
                let mut h = div()
                    .absolute()
                    .size(px(10.))
                    .rounded(px(3.))
                    .bg(handle_fill)
                    .border_2()
                    .border_color(ring_col);
                h = if left {
                    h.left(px(-5.))
                } else {
                    h.right(px(-5.))
                };
                if top {
                    h.top(px(-5.))
                } else {
                    h.bottom(px(-5.))
                }
            };

            div()
                .absolute()
                .inset_0()
                .rounded(px(12.))
                .border_2()
                .border_color(ring_col)
                .child(handle(true, true))
                .child(handle(false, true))
                .child(handle(true, false))
                .child(handle(false, false))
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px(10.))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .h(px(20.))
                                .px(px(7.))
                                .rounded(px(6.))
                                .bg(ring_col)
                                .flex()
                                .items_center()
                                .font(tnum_semi)
                                .text_size(px(11.5))
                                .line_height(px(20.))
                                .text_color(pill_fg.opacity(op))
                                .whitespace_nowrap()
                                .child(format!("{px_w} × {px_h}")),
                        ),
                )
        });

        let caption_el_and_h: Option<(AnyElement, f32)> = block.alt.as_ref().map(|alt| {
            let cap_spec = TextStyleSpec {
                font_spec: font(self.theme.font_family.clone()),
                font_size: px(12.5),
                line_height: 18.0,
                letter_spacing: px(0.),
                base_color: self.look.muted,
                muted_color: self.look.muted,
                ink_color: self.look.ink,
                preserve_newlines: false,
            };
            let lay = Rc::new(layout_text_block(
                alt.as_ref(),
                &[],
                &[],
                img_w,
                &cap_spec,
                window,
            ));
            let ch = lay.total_height();
            let el = div()
                .mt(px(8.))
                .w(px(img_w))
                .h(px(ch))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |b: Bounds<Pixels>, (), window, _| {
                            paint_text_layout(&lay, b.origin, window);
                        },
                    )
                    .size_full(),
                )
                .into_any_element();
            (el, 8.0 + ch)
        });

        let total_h = img_h + caption_el_and_h.as_ref().map_or(0.0, |(_, h)| *h);
        self.block_rects.insert(
            block.id.clone(),
            BlockRect {
                x: sheet_x,
                y: sheet_y,
                w: img_w,
                h: img_h,
            },
        );

        let frame = div()
            .relative()
            .w(px(img_w))
            .h(px(img_h))
            .rounded(px(12.))
            .bg(self.look.shimmer)
            .child(
                div()
                    .size_full()
                    .rounded(px(12.))
                    .overflow_hidden()
                    .child(frame_inner),
            )
            .child(div().absolute().inset_0().child(frame_probe))
            .when_some(held_overlay, |d, ov| d.child(ov));

        let container = div()
            .w(px(img_w))
            .flex()
            .flex_col()
            .child(frame)
            .when_some(caption_el_and_h, |d, (cap, _)| d.child(cap))
            .into_any_element();

        (container, img_w, total_h)
    }

    fn render_table_block(
        &mut self,
        block: &DocBlock,
        content_w: f32,
        sheet_x: f32,
        sheet_y: f32,
        window: &mut Window,
    ) -> (AnyElement, f32) {
        let mut row_els: Vec<AnyElement> = Vec::with_capacity(block.rows.len());
        let mut cur_y = 0.0f32;

        for (r_idx, row) in block.rows.iter().enumerate() {
            let is_header = r_idx == 0;
            let ncols = row.len().max(1);
            let col0_w = if ncols == 1 {
                content_w
            } else {
                (content_w * 0.38).round()
            };
            let other_w = if ncols > 1 {
                (content_w - col0_w) / (ncols - 1) as f32
            } else {
                content_w
            };

            let mut cell_els: Vec<AnyElement> = Vec::with_capacity(row.len());
            let mut cur_x = 0.0f32;
            for (c_idx, cell) in row.iter().enumerate() {
                let cw = if c_idx == 0 { col0_w } else { other_w };
                let cell_sheet_x = sheet_x + cur_x;
                let cell_sheet_y = sheet_y + cur_y;

                let cell_content: AnyElement = if let Some(tone) = cell.tone {
                    let (pill_bg, pill_fg) = self.look.tone_colors(tone);
                    let anchors = self.anchors.clone();
                    let cid = cell.id.clone();
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .h(px(22.))
                                .px(px(8.))
                                .rounded_full()
                                .bg(pill_bg)
                                .flex()
                                .items_center()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(pill_fg)
                                .whitespace_nowrap()
                                .child(cell.text.clone()),
                        )
                        .child(
                            div().absolute().inset_0().child(
                                canvas(
                                    move |b: Bounds<Pixels>, _, _| {
                                        anchors.borrow_mut().blocks.insert(cid.clone(), b);
                                    },
                                    |_, _, _, _| {},
                                )
                                .size_full(),
                            ),
                        )
                        .into_any_element()
                } else {
                    let mut f = font(self.theme.font_family.clone());
                    f.weight = if is_header {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    };
                    let spec = TextStyleSpec {
                        font_spec: f,
                        font_size: if is_header { px(12.5) } else { px(13.5) },
                        line_height: 20.0,
                        letter_spacing: px(0.),
                        base_color: if is_header {
                            self.look.muted
                        } else {
                            self.look.ink
                        },
                        muted_color: self.look.muted,
                        ink_color: self.look.ink,
                        preserve_newlines: false,
                    };
                    let (el, _) = self.build_text_element(
                        &cell.id,
                        cell.text.as_ref(),
                        (cw - 24.0).max(24.0),
                        cell_sheet_x + 12.0,
                        cell_sheet_y + 10.0,
                        &spec,
                        window,
                    );
                    el
                };

                self.block_rects.insert(
                    cell.id.clone(),
                    BlockRect {
                        x: cell_sheet_x,
                        y: cell_sheet_y,
                        w: cw,
                        h: TABLE_ROW_H,
                    },
                );

                let mut cell_div = div()
                    .h(px(TABLE_ROW_H))
                    .px(px(12.))
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .when(c_idx > 0, |d| d.border_l_1().border_color(self.look.grid))
                    .child(cell_content);

                if c_idx == 0 && ncols > 1 {
                    cell_div = cell_div.flex_none().w(relative(0.38));
                } else {
                    cell_div = cell_div.flex_1().min_w_0();
                }

                cell_els.push(cell_div.into_any_element());
                cur_x += cw;
            }

            row_els.push(
                div()
                    .w_full()
                    .h(px(TABLE_ROW_H))
                    .flex()
                    .items_center()
                    .when(r_idx > 0, |d| d.border_t_1().border_color(self.look.grid))
                    .children(cell_els)
                    .into_any_element(),
            );
            cur_y += TABLE_ROW_H;
        }

        let add_row_el = block.add_row.then(|| {
            let mut cursor_over = false;
            let mut cursor_press = false;
            for opt in self.cursors.values() {
                if let Some(cur) = opt.as_ref()
                    && cur.block == block.id
                    && cur.in_target.as_deref().is_some_and(is_add_row_target)
                {
                    cursor_over = true;
                    if cur.press {
                        cursor_press = true;
                    }
                }
            }

            let chip_bg = self.look.chip;
            let press_bg = mix(self.look.chip, self.look.ink, 0.08);
            let ink_col = self.look.ink;
            let muted_col = self.look.muted;
            let anchors = self.anchors.clone();
            let bid_anchor = block.id.clone();
            let bid_cb = block.id.clone();
            let on_add = self.on_add_row.clone();

            let btn_bg = if cursor_press {
                press_bg
            } else if cursor_over {
                chip_bg
            } else {
                Hsla::transparent_black()
            };
            let btn_fg = if cursor_over { ink_col } else { muted_col };

            let mut btn = div()
                .id(ElementId::from((
                    self.root_id.clone(),
                    format!("add-row-{}", block.id),
                )))
                .role(Role::Button)
                .aria_label("Add row")
                .test_support()
                .relative()
                .h(px(if cursor_press { 29.0 } else { 30.0 }))
                .px(px(if cursor_press { 9.5 } else { 10.0 }))
                .rounded(px(6.))
                .bg(btn_bg)
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(13.5))
                .line_height(px(20.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(btn_fg)
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| s.bg(chip_bg).text_color(ink_col))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    if let Some(cb) = &on_add {
                        cb(bid_cb.as_ref(), window, cx);
                    }
                })
                .child(icon_plus(btn_fg))
                .child("Add row")
                .child(
                    div().absolute().inset_0().child(
                        canvas(
                            move |b: Bounds<Pixels>, _, _| {
                                anchors.borrow_mut().add_rows.insert(bid_anchor.clone(), b);
                            },
                            |_, _, _, _| {},
                        )
                        .size_full(),
                    ),
                );
            if cursor_press {
                btn = btn.ml(px(0.5));
            }

            div()
                .w_full()
                .h(px(TABLE_ADD_ROW_H))
                .px(px(8.))
                .border_t_1()
                .border_color(self.look.grid)
                .flex()
                .items_center()
                .child(btn)
        });

        let total_h = cur_y + if block.add_row { TABLE_ADD_ROW_H } else { 0.0 };
        self.block_rects.insert(
            block.id.clone(),
            BlockRect {
                x: sheet_x,
                y: sheet_y,
                w: content_w,
                h: total_h,
            },
        );

        let anchors = self.anchors.clone();
        let bid = block.id.clone();
        let table_card = div()
            .relative()
            .w_full()
            .rounded(self.look.code_radius)
            .bg(self.look.paper)
            .shadow(self.look.card_shadow.clone())
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b: Bounds<Pixels>, _, _| {
                            anchors.borrow_mut().blocks.insert(bid.clone(), b);
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .children(row_els)
            .when_some(add_row_el, |d, el| d.child(el))
            .into_any_element();

        (table_card, total_h)
    }

    fn render_code_block(
        &mut self,
        block: &DocBlock,
        content_w: f32,
        sheet_x: f32,
        sheet_y: f32,
        window: &mut Window,
    ) -> (AnyElement, f32) {
        let spec = self.text_spec(DocBlockKind::Code);
        let (inner, inner_h) = self.build_text_element(
            &block.id,
            block.text.as_ref(),
            (content_w - 34.0).max(40.0),
            sheet_x + 17.0,
            sheet_y + 15.0,
            &spec,
            window,
        );
        let total_h = inner_h + 30.0;
        self.block_rects.insert(
            block.id.clone(),
            BlockRect {
                x: sheet_x,
                y: sheet_y,
                w: content_w,
                h: total_h,
            },
        );
        let el = div()
            .w_full()
            .py(px(14.))
            .px(px(16.))
            .rounded(self.look.code_radius)
            .bg(self.look.code)
            .border_1()
            .border_color(self.look.stroke)
            .child(inner)
            .into_any_element();
        (el, total_h)
    }
}

fn gap_before_block(prev: Option<DocBlockKind>, cur: DocBlockKind) -> f32 {
    let Some(p) = prev else {
        return 0.0;
    };
    let base = match p {
        DocBlockKind::Title => TITLE_NEXT_GAP,
        DocBlockKind::Heading => HEADING_NEXT_GAP,
        _ => BLOCK_GAP,
    };
    if cur == DocBlockKind::Heading {
        base + HEADING_EXTRA_TOP
    } else {
        base
    }
}

fn paint_cursor_flag(
    item: &CursorDrawItem,
    origin: Point<Pixels>,
    sheet_bounds: Bounds<Pixels>,
    font_family: &SharedString,
    look: &Look,
    window: &mut Window,
) {
    let mut f_name = font(font_family.clone());
    f_name.weight = FontWeight::SEMIBOLD;
    let (name_line, name_w) = shape_tracked(
        item.name.as_ref(),
        &f_name,
        px(12.),
        px(0.),
        look.flag_ink.opacity(item.alpha),
        window,
    );

    let cost_shaped = item.cost_text.as_ref().map(|ct| {
        let mut f_cost = font(font_family.clone());
        f_cost.weight = FontWeight::SEMIBOLD;
        f_cost.features = tabular_figures();
        shape_tracked(
            ct.as_ref(),
            &f_cost,
            px(10.5),
            px(0.),
            look.flag_ink.opacity(item.alpha),
            window,
        )
    });

    let doing_shaped = item.doing.as_ref().map(|d| {
        let mut f_doing = font(font_family.clone());
        f_doing.weight = FontWeight::MEDIUM;
        shape_tracked(
            d.as_ref(),
            &f_doing,
            px(11.5),
            px(0.),
            look.flag_ink.opacity(0.9 * item.alpha),
            window,
        )
    });

    let top_row_w = if let Some((_, cw)) = &cost_shaped {
        name_w + 12.0 + cw + 10.0
    } else {
        name_w
    };
    let doing_w = doing_shaped.as_ref().map_or(0.0, |(_, w)| *w);
    let inner_w = top_row_w.max(doing_w);
    let flag_w = (inner_w + 20.0).ceil();
    let flag_h = if doing_shaped.is_some() { 44.0 } else { 28.0 };

    // Clamp horizontally within sheet so flags never overflow off-card
    let min_x = f32::from(sheet_bounds.left()) + 8.0;
    let max_x = (f32::from(sheet_bounds.right()) - flag_w - 8.0).max(min_x);
    let clamped_x = f32::from(origin.x).clamp(min_x, max_x);
    let flag_bounds = Bounds::new(point(px(clamped_x), origin.y), size(px(flag_w), px(flag_h)));

    // Drop shadow + pill surface
    if item.alpha >= 0.9 {
        drop_shadows(flag_bounds, px(10.), &look.flag_shadow, window);
    }
    window.paint_quad(quad(
        flag_bounds,
        Corners::all(px(10.)),
        look.flag.opacity(item.alpha),
        Edges::all(px(0.)),
        Hsla::transparent_black(),
        BorderStyle::Solid,
    ));

    // Pink -> purple -> blue bottom gradient rim
    paint_flag_edge_gradient(flag_bounds, px(10.), look.edge, item.alpha, window);

    let sf = window.scale_factor();
    let paint_line_at = |line: &ShapedLine,
                         x: Pixels,
                         row_top: Pixels,
                         row_h: Pixels,
                         fs: Pixels,
                         col: Hsla,
                         win: &mut Window| {
        let ascent = line.ascent.round();
        let descent = line.descent.round();
        let box_h = ascent + descent;
        let baseline = row_top + (row_h - box_h) * 0.5 + ascent;
        let snapped = px((f32::from(baseline) * sf + 0.5).floor() / sf);
        let pos0 = point(x, snapped);
        for tr in &line.runs {
            for g in &tr.glyphs {
                if !g.is_emoji {
                    let _ = win.paint_glyph(pos0 + g.position, tr.font_id, g.id, fs, col);
                }
            }
        }
    };

    let text_x = flag_bounds.left() + px(10.);
    let row0_top = flag_bounds.top() + px(6.);
    paint_line_at(
        &name_line,
        text_x,
        row0_top,
        px(16.),
        px(12.),
        look.flag_ink.opacity(item.alpha),
        window,
    );

    if let Some((cost_line, cw)) = cost_shaped {
        let pill_x = flag_bounds.right() - px(10.) - px(cw + 10.0);
        let pill_bounds = Bounds::new(point(pill_x, row0_top), size(px(cw + 10.0), px(16.)));
        window.paint_quad(quad(
            pill_bounds,
            Corners::all(px(5.)),
            look.flag_soft.opacity(item.alpha),
            Edges::all(px(0.)),
            Hsla::transparent_black(),
            BorderStyle::Solid,
        ));
        paint_line_at(
            &cost_line,
            pill_x + px(5.),
            row0_top,
            px(16.),
            px(10.5),
            look.flag_ink.opacity(item.alpha),
            window,
        );
    }

    if let Some((doing_line, _)) = doing_shaped {
        paint_line_at(
            &doing_line,
            text_x,
            row0_top + px(17.),
            px(15.),
            px(11.5),
            look.flag_ink.opacity(0.9 * item.alpha),
            window,
        );
    }
}

impl RenderOnce for AgentCursors {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_frozen = pin.freeze.is_some();

        let init_tab = self
            .default_tab
            .clone()
            .or_else(|| self.tabs.first().map(|t| t.id.clone()));
        let init_follow = self.default_following.clone();
        let init_w = self.width.unwrap_or(DEFAULT_WIDTH);

        let state: Entity<CursorsState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                CursorsState::new(init_follow, init_tab, init_w)
            });

        let controlled_following = self.following.is_some();
        let controlled_tab = self.tab.is_some();

        let (
            state_following,
            state_tab,
            open_suggestion_state,
            comment_overrides,
            measured_w,
            started,
        ) = {
            let snap = state.read(cx);
            (
                snap.following.clone(),
                snap.active_tab.clone(),
                snap.open_suggestion.clone(),
                snap.comment_open_overrides.clone(),
                self.width.unwrap_or_else(|| snap.root_width.get()),
                snap.started,
            )
        };

        let active_following: Option<SharedString> = match &self.following {
            Some(opt) => opt.clone(),
            None => state_following,
        };
        let active_tab: Option<SharedString> = self
            .tab
            .clone()
            .or(state_tab)
            .or_else(|| self.tabs.first().map(|t| t.id.clone()));
        let active_open_sug: Option<SharedString> =
            pin.open_suggestion.clone().or(open_suggestion_state);

        // Determine open state for every comment and lazily initialize reply inputs
        let comment_is_open = |c: &DocComment| -> bool {
            if pin.open_comments.iter().any(|id| id == &c.id) {
                return true;
            }
            comment_overrides.get(&c.id).copied().unwrap_or(c.open)
        };

        let comments_for_state = self.comments.clone();
        let on_reply_for_state = self.on_reply.clone();
        let reply_input_map: HashMap<SharedString, Entity<InputState>> =
            state.update(cx, |s, cx| {
                s.on_reply = on_reply_for_state;
                s.latest_comments.clear();
                for c in &comments_for_state {
                    s.latest_comments.insert(c.id.clone(), c.clone());
                }

                let mut out = HashMap::new();
                for c in &comments_for_state {
                    if !comment_is_open(c) {
                        continue;
                    }
                    if !s.reply_inputs.contains_key(&c.id) {
                        let cid = c.id.clone();
                        let input = cx.new(|cx| {
                            let mut st = InputState::new(window, cx).placeholder("Reply…");
                            st.set_accessibility(
                                InputAccessibility::new(Some(Role::TextInput))
                                    .with_label(Some(format!("Reply to {cid}").into()))
                                    .with_value_exposed(true),
                            );
                            st
                        });
                        let suppress = Rc::new(Cell::new(false));
                        let suppress_cb = suppress.clone();
                        let cid_cb = cid.clone();
                        let sub = cx.subscribe_in(
                            &input,
                            window,
                            move |this, inp, event: &InputEvent, window, cx| match event {
                                InputEvent::Change => {
                                    if suppress_cb.get() {
                                        return;
                                    }
                                    let val = inp.read(cx).value();
                                    if let Some(entry) = this.reply_inputs.get_mut(&cid_cb) {
                                        entry.draft = val;
                                    }
                                    cx.notify();
                                }
                                InputEvent::PressEnter { .. } => {
                                    let trimmed = this
                                        .reply_inputs
                                        .get(&cid_cb)
                                        .map(|e| e.draft.trim().to_owned())
                                        .unwrap_or_default();
                                    if trimmed.is_empty() {
                                        return;
                                    }
                                    if let Some(entry) = this.reply_inputs.get_mut(&cid_cb) {
                                        entry.draft = SharedString::default();
                                        entry.suppress.set(true);
                                        entry.input.update(cx, |st, cx| {
                                            st.set_value(SharedString::default(), window, cx);
                                        });
                                        entry.suppress.set(false);
                                    }
                                    if let Some(cb) = this.on_reply.clone()
                                        && let Some(comment) =
                                            this.latest_comments.get(&cid_cb).cloned()
                                    {
                                        cb(&comment, &trimmed, window, cx);
                                    }
                                    cx.notify();
                                }
                                InputEvent::Focus | InputEvent::Blur => {
                                    cx.notify();
                                }
                            },
                        );
                        s.reply_inputs.insert(
                            cid,
                            CommentInputEntry {
                                input,
                                draft: SharedString::default(),
                                suppress,
                                _sub: sub,
                            },
                        );
                    }

                    if let Some(entry) = s.reply_inputs.get(&c.id) {
                        entry.input.update(cx, |inp, _| {
                            inp.set_editor_paddings(Edges {
                                top: px(5.),
                                right: px(0.),
                                bottom: px(5.),
                                left: px(0.),
                            });
                            inp.set_editor_style(InputEditorStyle {
                                foreground: look.flag_ink,
                                muted_foreground: look.flag_ink.opacity(0.45),
                                caret: look.flag_ink,
                                selection: look.focus.opacity(0.3),
                                ..Default::default()
                            });
                        });
                        out.insert(c.id.clone(), entry.input.clone());
                    }
                }
                out
            });

        let sheet_w = f32::from(measured_w).max(200.0);
        let narrow_480 = measured_w < NARROW_480;
        let narrow_520 = measured_w <= NARROW_520;

        let any_active_cursor = self.cursors.values().any(Option::is_some);
        let any_loading_image = self
            .blocks
            .iter()
            .any(|b| b.kind == DocBlockKind::Image && b.loading);
        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.0);

        if !is_frozen && (any_active_cursor || any_loading_image) {
            window.request_animation_frame();
        }

        let spin_angle = if is_frozen {
            0.0
        } else {
            ((anim_ms % SPIN_PERIOD_MS) / SPIN_PERIOD_MS) * TAU
        };
        let shimmer_phase = if is_frozen {
            0.35
        } else {
            (anim_ms % SHIMMER_PERIOD_MS) / SHIMMER_PERIOD_MS
        };
        let caret_blink = if is_frozen {
            1.0
        } else {
            let p = (anim_ms % CARET_BLINK_MS) / CARET_BLINK_MS;
            if p < 0.55 { 1.0 } else { 0.25 }
        };

        let cost_fmt = |v: f64| -> String {
            match &self.format_cost {
                Some(f) => f(v),
                None => format_cost(v),
            }
        };

        // --- Optional Tabs Bar (.ui-acu__tabs) ---
        let tabs_el = (!self.tabs.is_empty()).then(|| {
            let mut row = div()
                .id(ElementId::from((self.id.clone(), "tabs")))
                .role(Role::TabList)
                .aria_label("Document tabs")
                .test_support()
                .mb(px(6.))
                .flex()
                .items_center()
                .gap(px(6.));
            for tab in &self.tabs {
                let selected = active_tab.as_ref() == Some(&tab.id);
                let tid = tab.id.clone();
                let st_tab = state.clone();
                let on_tab = self.on_tab_change.clone();
                let tab_btn = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("tab-{}", tab.id),
                    )))
                    .role(Role::Tab)
                    .aria_label(tab.label.clone())
                    .test_support()
                    .h(px(30.))
                    .px(px(12.))
                    .rounded(look.tab_radius)
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor(CursorStyle::PointingHand)
                    .when(selected, |d| {
                        d.bg(look.paper)
                            .border_1()
                            .border_color(look.stroke)
                            .shadow(look.tab_shadow.clone())
                            .text_color(look.ink)
                    })
                    .when(!selected, |d| d.bg(look.tab_bg).text_color(look.muted))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if !controlled_tab {
                            st_tab.update(cx, |s, cx| {
                                s.active_tab = Some(tid.clone());
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_tab {
                            cb(tid.as_ref(), window, cx);
                        }
                    })
                    .child(tab.label.clone());
                row = row.child(tab_btn);
            }
            row
        });

        // --- Header Bar (.ui-acu__bar) ---
        let max_faces = if narrow_480 { 3 } else { 6 };
        let face_sz = if narrow_480 { px(26.) } else { px(28.) };
        let face_ml = if narrow_480 { px(2.) } else { px(4.) };

        let mut people_row = div().flex_none().flex().items_center();
        for (idx, agent) in self.agents.iter().take(max_faces).enumerate() {
            let is_active = self
                .cursors
                .get(&agent.id)
                .and_then(|c| c.as_ref())
                .is_some();
            let is_followed = active_following.as_ref() == Some(&agent.id);
            let agent_col = agent.color.unwrap_or(look.agent);
            let face_bg = if is_followed {
                mix(look.card, agent_col, 0.16)
            } else if let Some(t) = agent.tint {
                t
            } else {
                look.card
            };
            let icon_col = if is_followed {
                agent_col
            } else {
                agent.color.unwrap_or(look.ink)
            };

            let aid = agent.id.clone();
            let st_follow = state.clone();
            let on_follow = self.on_following_change.clone();
            let cur_following = active_following.clone();

            let face_shadows = vec![
                BoxShadow {
                    color: look.tray,
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(2.),
                    inset: false,
                },
                BoxShadow {
                    color: look.line,
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.5),
                    inset: true,
                },
            ];

            let conic_ring = is_active.then(|| {
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, (), window, _| {
                        paint_conic_ring(b, agent_col, spin_angle, window);
                    },
                )
                .size_full()
            });

            let face = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("face-{}", agent.id),
                )))
                .role(Role::Button)
                .aria_label(format!("Follow {}", agent.name))
                .test_support()
                .relative()
                .flex_none()
                .size(face_sz)
                .when(idx > 0, |d| d.ml(face_ml))
                .when(is_followed, |d| d.mt(px(-1.)).mb(px(1.)))
                .when(!is_active, |d| d.opacity(0.4))
                .rounded_full()
                .bg(face_bg)
                .shadow(face_shadows)
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let next = if cur_following.as_ref() == Some(&aid) {
                        None
                    } else {
                        Some(aid.clone())
                    };
                    if !controlled_following {
                        st_follow.update(cx, |s, cx| {
                            s.following = next.clone();
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_follow {
                        cb(next.as_deref(), window, cx);
                    }
                })
                .child(render_avatar_mark(agent, px(14.), icon_col, px(11.5)))
                .when_some(conic_ring, |d, ring| {
                    d.child(div().absolute().inset_0().child(ring))
                });

            people_row = people_row.child(face);
        }

        if self.agents.len() > max_faces {
            let overflow = self.agents.len() - max_faces;
            let mut tnum_semi = font(theme.font_family.clone());
            tnum_semi.features = tabular_figures();
            tnum_semi.weight = FontWeight::SEMIBOLD;
            people_row = people_row.child(
                div()
                    .flex_none()
                    .min_w(px(24.))
                    .h(face_sz)
                    .px(px(5.))
                    .ml(face_ml)
                    .rounded_full()
                    .bg(look.card)
                    .shadow(vec![
                        BoxShadow {
                            color: look.tray,
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(0.),
                            spread_radius: px(2.),
                            inset: false,
                        },
                        BoxShadow {
                            color: look.line,
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(0.),
                            spread_radius: px(1.5),
                            inset: true,
                        },
                    ])
                    .flex()
                    .items_center()
                    .justify_center()
                    .font(tnum_semi)
                    .text_size(px(10.5))
                    .text_color(look.muted)
                    .child(format!("+{overflow}")),
            );
        }

        // Summary text + spent total
        let sug_count = self.suggestions.len();
        let typing_count = self
            .cursors
            .values()
            .filter(|c| c.as_ref().is_some_and(|cur| cur.typing))
            .count();
        let here_count = self.cursors.values().filter(|c| c.is_some()).count();

        let summary_label = if sug_count > 0 {
            if sug_count == 1 {
                "1 suggestion".to_owned()
            } else {
                format!("{sug_count} suggestions")
            }
        } else if typing_count > 0 {
            format!("{typing_count} typing")
        } else {
            format!("{here_count} here")
        };

        let any_cost = self.agents.iter().any(|a| a.cost.is_some());
        let total_cost: f64 = self.agents.iter().filter_map(|a| a.cost).sum();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_semi = tnum_font.clone();
        tnum_semi.weight = FontWeight::SEMIBOLD;

        let summary_el = div()
            .flex_none()
            .flex()
            .items_center()
            .font(tnum_font)
            .text_size(px(12.5))
            .line_height(px(18.))
            .text_color(look.muted)
            .whitespace_nowrap()
            .child(summary_label)
            .when(any_cost, |d| {
                d.child(
                    div()
                        .ml(px(8.))
                        .font(tnum_semi.clone())
                        .text_color(look.ink)
                        .when(total_cost == 0.0, |s| s.opacity(0.35))
                        .child(cost_fmt(total_cost)),
                )
            });

        let accept_all_btn = self.on_accept_all.clone().map(|on_all| {
            let disabled = sug_count == 0;
            let st_clear = state.clone();
            div()
                .id(ElementId::from((self.id.clone(), "accept-all")))
                .role(Role::Button)
                .aria_label("Accept all")
                .test_support()
                .flex_none()
                .h(px(28.))
                .px(px(11.))
                .rounded(look.tab_radius)
                .bg(look.primary)
                .text_color(look.on_primary)
                .text_size(px(12.5))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .flex()
                .items_center()
                .justify_center()
                .when(disabled, |d| d.opacity(0.2))
                .when(!disabled, |d| d.cursor(CursorStyle::PointingHand))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    if disabled {
                        return;
                    }
                    st_clear.update(cx, |s, cx| {
                        s.open_suggestion = None;
                        cx.notify();
                    });
                    on_all(window, cx);
                })
                .child("Accept all")
        });

        let header_bar = div()
            .w_full()
            .h(px(BAR_HEIGHT))
            .pl(px(16.))
            .pr(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon_doc(look.muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.5))
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(self.title.clone()),
            )
            .child(people_row)
            .when(!narrow_480, |d| d.child(summary_el))
            .when_some(accept_all_btn, |d, btn| d.child(btn));

        // --- Document Body (.ui-acu__text) ---
        let (pad_top, pad_x, pad_bottom) = if narrow_480 {
            (24.0, 20.0, 32.0)
        } else if narrow_520 {
            (26.0, 22.0, 36.0)
        } else {
            (36.0, 48.0, 48.0)
        };
        let content_w = (sheet_w - 8.0 - 2.0 * pad_x).max(80.0);
        let content_left = 4.0 + pad_x;
        let content_top = BAR_HEIGHT + pad_top;

        let agents_by_id: HashMap<SharedString, &CursorAgent> =
            self.agents.iter().map(|a| (a.id.clone(), a)).collect();
        let frame_anchors = Rc::new(RefCell::new(FrameAnchors::default()));

        let mut bctx = BlockRenderContext {
            root_id: &self.id,
            theme: &theme,
            look: &look,
            agents_by_id: &agents_by_id,
            suggestions: &self.suggestions,
            cursors: &self.cursors,
            following: active_following.as_deref(),
            anchors: frame_anchors.clone(),
            state: state.clone(),
            on_add_row: self.on_add_row.clone(),
            shimmer_phase,
            sug_popover_anchors: HashMap::new(),
            block_rects: HashMap::new(),
            text_caret_positions: HashMap::new(),
            comment_text_positions: HashMap::new(),
            comments: &self.comments,
        };

        let mut body_els: Vec<AnyElement> = Vec::new();
        let mut cur_y = 0.0f32;
        let mut prev_kind: Option<DocBlockKind> = None;
        let mut i = 0usize;

        while i < self.blocks.len() {
            let block = &self.blocks[i];
            let gap = gap_before_block(prev_kind, block.kind);
            cur_y += gap;

            // Group consecutive `Item` blocks into one bulleted list
            if block.kind == DocBlockKind::Item {
                let mut list_items: Vec<AnyElement> = Vec::new();
                let mut list_y = 0.0f32;
                let mut item_idx = 0usize;
                while i < self.blocks.len() && self.blocks[i].kind == DocBlockKind::Item {
                    let it = &self.blocks[i];
                    if item_idx > 0 {
                        list_y += LIST_ITEM_GAP;
                    }
                    let spec = bctx.text_spec(DocBlockKind::Item);
                    let item_w = (content_w - LIST_INDENT).max(40.0);
                    let (text_el, h) = bctx.build_text_element(
                        &it.id,
                        it.text.as_ref(),
                        item_w,
                        content_left + LIST_INDENT,
                        content_top + cur_y + list_y,
                        &spec,
                        window,
                    );
                    bctx.block_rects.insert(
                        it.id.clone(),
                        BlockRect {
                            x: content_left + LIST_INDENT,
                            y: content_top + cur_y + list_y,
                            w: item_w,
                            h,
                        },
                    );
                    let bullet_col = look.muted;
                    let row = div()
                        .relative()
                        .w_full()
                        .pl(px(LIST_INDENT))
                        .when(item_idx > 0, |d| d.mt(px(LIST_ITEM_GAP)))
                        .child(
                            div()
                                .absolute()
                                .left(px(6.))
                                .top(px(9.5))
                                .size(px(4.5))
                                .child(
                                    canvas(
                                        |_, _, _| {},
                                        move |b: Bounds<Pixels>, (), window, _| {
                                            paint_circle(
                                                b.center(),
                                                b.size.width * 0.5,
                                                bullet_col,
                                                window,
                                            );
                                        },
                                    )
                                    .size_full(),
                                ),
                        )
                        .child(text_el)
                        .into_any_element();
                    list_items.push(row);
                    list_y += h;
                    item_idx += 1;
                    i += 1;
                }
                body_els.push(
                    div()
                        .w_full()
                        .when(gap > 0.0, |d| d.mt(px(gap)))
                        .flex()
                        .flex_col()
                        .children(list_items)
                        .into_any_element(),
                );
                cur_y += list_y;
                prev_kind = Some(DocBlockKind::Item);
                continue;
            }

            // Floated image paired side-by-side with following text block when wide enough
            if block.kind == DocBlockKind::Image
                && let Some(float_dir) = block.float
                && !narrow_520
                && block.width.unwrap_or(1.0) < 0.85
                && i + 1 < self.blocks.len()
                && matches!(
                    self.blocks[i + 1].kind,
                    DocBlockKind::Paragraph | DocBlockKind::Heading | DocBlockKind::Title
                )
            {
                let next_block = &self.blocks[i + 1];
                let w_frac = block.width.unwrap_or(0.5).clamp(0.2, 0.8);
                let img_col_w = (content_w * w_frac).round();
                let float_gap = 20.0f32;
                let text_col_w = (content_w - img_col_w - float_gap).max(100.0);

                let (img_x, text_x) = match float_dir {
                    DocFloat::Left => (content_left, content_left + img_col_w + float_gap),
                    DocFloat::Right => (content_left + text_col_w + float_gap, content_left),
                };
                let row_y = content_top + cur_y;

                let (img_el, _, img_h) =
                    bctx.render_image_block(block, img_col_w, img_x, row_y, false, window);
                let next_spec = bctx.text_spec(next_block.kind);
                let (text_el, text_h) = bctx.build_text_element(
                    &next_block.id,
                    next_block.text.as_ref(),
                    text_col_w,
                    text_x,
                    row_y,
                    &next_spec,
                    window,
                );
                bctx.block_rects.insert(
                    next_block.id.clone(),
                    BlockRect {
                        x: text_x,
                        y: row_y,
                        w: text_col_w,
                        h: text_h,
                    },
                );

                let text_wrap = div().flex_1().min_w_0().child(text_el);
                let row = match float_dir {
                    DocFloat::Left => div()
                        .w_full()
                        .when(gap > 0.0, |d| d.mt(px(gap)))
                        .flex()
                        .items_start()
                        .gap(px(float_gap))
                        .child(img_el)
                        .child(text_wrap),
                    DocFloat::Right => div()
                        .w_full()
                        .when(gap > 0.0, |d| d.mt(px(gap)))
                        .flex()
                        .items_start()
                        .gap(px(float_gap))
                        .child(text_wrap)
                        .child(img_el),
                };
                body_els.push(row.into_any_element());
                cur_y += img_h.max(text_h);
                prev_kind = Some(next_block.kind);
                i += 2;
                continue;
            }

            let block_y = content_top + cur_y;
            let (el, h) = match block.kind {
                DocBlockKind::Title | DocBlockKind::Heading | DocBlockKind::Paragraph => {
                    let spec = bctx.text_spec(block.kind);
                    let (el, h) = bctx.build_text_element(
                        &block.id,
                        block.text.as_ref(),
                        content_w,
                        content_left,
                        block_y,
                        &spec,
                        window,
                    );
                    bctx.block_rects.insert(
                        block.id.clone(),
                        BlockRect {
                            x: content_left,
                            y: block_y,
                            w: content_w,
                            h,
                        },
                    );
                    (el, h)
                }
                DocBlockKind::Code => {
                    bctx.render_code_block(block, content_w, content_left, block_y, window)
                }
                DocBlockKind::Image => {
                    let (el, _, h) = bctx.render_image_block(
                        block,
                        content_w,
                        content_left,
                        block_y,
                        true,
                        window,
                    );
                    (el, h)
                }
                DocBlockKind::Table => {
                    bctx.render_table_block(block, content_w, content_left, block_y, window)
                }
                DocBlockKind::Item => unreachable!(),
            };

            body_els.push(
                div()
                    .w_full()
                    .when(gap > 0.0, |d| d.mt(px(gap)))
                    .child(el)
                    .into_any_element(),
            );
            cur_y += h;
            prev_kind = Some(block.kind);
            i += 1;
        }

        let sug_popover_anchors = bctx.sug_popover_anchors;
        let block_rects = bctx.block_rects;
        let text_caret_positions = bctx.text_caret_positions;
        let comment_text_positions = bctx.comment_text_positions;

        let doc_body = div()
            .mx(px(4.))
            .mb(px(4.))
            .pt(px(pad_top))
            .px(px(pad_x))
            .pb(px(pad_bottom))
            .flex()
            .flex_col()
            .children(body_els);

        // --- Visual Cursor Overlay (Layer 4: carets, rounded pointer arrows, flags) ---
        let mut cursor_items: Vec<CursorDrawItem> = Vec::new();
        for agent in &self.agents {
            let Some(Some(cur)) = self.cursors.get(&agent.id) else {
                continue;
            };
            let dim = active_following
                .as_deref()
                .is_some_and(|f| f != agent.id.as_ref());
            let alpha = if dim { 0.22 } else { 1.0 };
            let agent_col = agent.color.unwrap_or(look.agent);
            let arrow_img = state.update(cx, |s, _| {
                s.ensure_arrow(agent_col.opacity(alpha), look.arrow_stroke.opacity(alpha))
            });

            let is_add = cur.in_target.as_deref().is_some_and(is_add_row_target);
            let target_block_kind = self
                .blocks
                .iter()
                .find(|b| b.id == cur.block)
                .map(|b| b.kind);
            let is_image = target_block_kind == Some(DocBlockKind::Image);
            let is_free = is_image || is_add || cur.point.is_some();

            let target_id = if is_add || is_image {
                cur.block.clone()
            } else if let Some(ref in_t) = cur.in_target
                && !self.suggestions.iter().any(|s| &s.id == in_t)
            {
                in_t.clone()
            } else {
                cur.block.clone()
            };

            let (local_offset, line_height) = text_caret_positions
                .get(&agent.id)
                .map(|&(x, y, lh)| ((x, y), lh))
                .unwrap_or(((0.0, 0.0), 23.0));

            let caret_alpha = if cur.typing { caret_blink } else { 1.0 };

            cursor_items.push(CursorDrawItem {
                target_id,
                is_add_row: is_add,
                is_free,
                point_mode: cur.point,
                local_offset,
                line_height,
                agent_color: agent_col,
                arrow_img,
                name: agent.name.clone(),
                cost_text: agent.cost.map(cost_fmt).map(SharedString::from),
                doing: cur.doing.clone(),
                alpha,
                caret_alpha,
            });
        }

        let anchors_overlay = frame_anchors.clone();
        let look_overlay = look.clone();
        let ff_overlay = theme.font_family.clone();
        let cursor_overlay = canvas(
            |_, _, _| {},
            move |overlay_bounds: Bounds<Pixels>, (), window, _| {
                let anchors = anchors_overlay.borrow();
                let sheet_b = anchors.sheet.unwrap_or(overlay_bounds);

                for item in &cursor_items {
                    let target_bounds = if item.is_add_row {
                        anchors.add_rows.get(&item.target_id).copied()
                    } else {
                        anchors.blocks.get(&item.target_id).copied()
                    };
                    let Some(tb) = target_bounds else {
                        continue;
                    };

                    let anchor_pt = if item.is_add_row {
                        point(
                            tb.left() + tb.size.width * 0.65,
                            tb.top() + tb.size.height * 0.6,
                        )
                    } else if item.is_free {
                        match item.point_mode.unwrap_or(CursorPoint::Corner) {
                            CursorPoint::Corner => tb.bottom_right(),
                            CursorPoint::Middle => tb.center(),
                        }
                    } else {
                        point(
                            tb.left() + px(item.local_offset.0),
                            tb.top() + px(item.local_offset.1),
                        )
                    };

                    // 1. Caret (2px wide, height = line_height, radius 1px; hidden when free)
                    if !item.is_free {
                        let caret_b = Bounds::new(anchor_pt, size(px(2.0), px(item.line_height)));
                        window.paint_quad(quad(
                            caret_b,
                            Corners::all(px(1.0)),
                            item.agent_color.opacity(item.caret_alpha * item.alpha),
                            Edges::all(px(0.)),
                            Hsla::transparent_black(),
                            BorderStyle::Solid,
                        ));
                    }

                    // 2. Rounded pointer arrow (19×23)
                    let arrow_origin = if item.is_free {
                        point(anchor_pt.x - px(2.3), anchor_pt.y - px(0.6))
                    } else {
                        point(anchor_pt.x, anchor_pt.y + px(item.line_height - 6.0))
                    };
                    let arrow_bounds = Bounds::new(arrow_origin, size(px(19.), px(23.)));
                    let _ = window.paint_image(
                        arrow_bounds,
                        arrow_bounds,
                        Corners::all(px(0.)),
                        item.arrow_img.clone(),
                        0,
                        false,
                    );

                    // 3. Flag pill with gradient bottom rim
                    let flag_origin = if item.is_free {
                        point(anchor_pt.x + px(14.0), anchor_pt.y + px(21.0))
                    } else {
                        point(
                            anchor_pt.x + px(16.0),
                            anchor_pt.y + px(item.line_height + 15.0),
                        )
                    };
                    paint_cursor_flag(
                        item,
                        flag_origin,
                        sheet_b,
                        &ff_overlay,
                        &look_overlay,
                        window,
                    );
                }
            },
        )
        .size_full();

        // --- Interactive Comment Pins (Layer 5) ---
        let mut comment_els: Vec<AnyElement> = Vec::with_capacity(self.comments.len());
        for comment in &self.comments {
            let Some(agent) = agents_by_id.get(&comment.agent).copied() else {
                continue;
            };
            let is_open = comment_is_open(comment);
            let dim = active_following
                .as_deref()
                .is_some_and(|f| f != comment.agent.as_ref());
            let pin_op = if dim { 0.25 } else { 1.0 };

            let (anchor_x, anchor_y) = if let (Some(xf), Some(yf)) = (comment.x, comment.y)
                && let Some(rect) = block_rects.get(&comment.block)
            {
                (
                    rect.x + rect.w * xf.clamp(0.0, 1.0),
                    rect.y + rect.h * yf.clamp(0.0, 1.0),
                )
            } else if let Some(&(cx_p, cy_p)) = comment_text_positions.get(&comment.id) {
                let x = if let Some(xf) = comment.x
                    && let Some(rect) = block_rects.get(&comment.block)
                {
                    rect.x + rect.w * xf.clamp(0.0, 1.0)
                } else {
                    (cx_p + 10.0).min(sheet_w - 38.0)
                };
                (x, cy_p + 12.0)
            } else if let Some(rect) = block_rects.get(&comment.block) {
                let x = match comment.x {
                    Some(xf) => rect.x + rect.w * xf.clamp(0.0, 1.0),
                    None => (rect.x + rect.w - 8.0).min(sheet_w - 38.0),
                };
                let y = match comment.y {
                    Some(yf) => rect.y + rect.h * yf.clamp(0.0, 1.0),
                    None => rect.y + 14.0,
                };
                (x, y)
            } else {
                (sheet_w - 42.0, BAR_HEIGHT + pad_top + 14.0)
            };

            if !is_open {
                let pin_left = anchor_x.clamp(8.0, (sheet_w - 38.0).max(8.0));
                let pin_top = (anchor_y - 26.0).max(BAR_HEIGHT + 4.0);
                let cid = comment.id.clone();
                let st_open = state.clone();

                let teardrop = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("comment-pin-{}", comment.id),
                    )))
                    .role(Role::Button)
                    .aria_label(format!("Comment by {}", agent.name))
                    .test_support()
                    .absolute()
                    .left(px(pin_left))
                    .top(px(pin_top))
                    .size(px(30.))
                    .rounded_tl(px(15.))
                    .rounded_tr(px(15.))
                    .rounded_br(px(15.))
                    .rounded_bl(px(3.))
                    .bg(look.flag)
                    .shadow(look.flag_shadow.clone())
                    .when(dim, |d| d.opacity(pin_op))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_open.update(cx, |s, cx| {
                            s.comment_open_overrides.insert(cid.clone(), true);
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .absolute()
                            .left(px(7.))
                            .top(px(7.))
                            .size(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(render_avatar_mark(agent, px(16.), look.flag_ink, px(10.5))),
                    )
                    .into_any_element();
                comment_els.push(teardrop);
            } else {
                let card_w = (sheet_w - 16.0).clamp(160.0, 248.0);
                let card_left =
                    (anchor_x - card_w + 30.0).clamp(8.0, (sheet_w - card_w - 8.0).max(8.0));
                let sheet_h = cur_y + pad_bottom;
                let has_actions =
                    reply_input_map.contains_key(&comment.id) || self.on_resolve_comment.is_some();
                let approx_lines = ((comment.text.len() as f32) / 30.0).ceil().clamp(1.0, 5.0);
                let est_card_h = 44.0 + approx_lines * 18.0 + if has_actions { 40.0 } else { 0.0 };
                let card_top = if sheet_h > 0.0 && anchor_y + 190.0 > sheet_h {
                    (anchor_y - est_card_h).max(BAR_HEIGHT + 4.0)
                } else {
                    (anchor_y - 20.0).max(BAR_HEIGHT + 4.0)
                };
                let cid_close = comment.id.clone();
                let st_close = state.clone();
                let comment_resolve = comment.clone();
                let on_resolve = self.on_resolve_comment.clone();
                let reply_entity = reply_input_map.get(&comment.id).cloned();

                let actions_row = (reply_entity.is_some() || on_resolve.is_some()).then(|| {
                    let reply_box = reply_entity.map(|inp| {
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("reply-box-{}", comment.id),
                            )))
                            .role(Role::Group)
                            .aria_label(format!("Reply box {}", comment.id))
                            .test_support()
                            .flex_1()
                            .min_w_0()
                            .h(px(30.))
                            .px(px(9.))
                            .rounded(px(9.))
                            .bg(look.flag_soft)
                            .font_family(theme.font_family.clone())
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.flag_ink)
                            .child(Input::new(&inp))
                    });

                    let resolve_btn = on_resolve.map(|cb| {
                        let c_clone = comment_resolve.clone();
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("resolve-{}", comment.id),
                            )))
                            .role(Role::Button)
                            .aria_label(format!("Resolve comment {}", comment.id))
                            .test_support()
                            .flex_none()
                            .size(px(30.))
                            .rounded(px(9.))
                            .bg(look.flag_ink)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                cb(&c_clone, window, cx);
                            })
                            .child(icon_check(look.flag))
                    });

                    div()
                        .mt(px(10.))
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .when_some(reply_box, |d, rb| d.child(rb))
                        .when_some(resolve_btn, |d, btn| d.child(btn))
                });

                let open_card = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("comment-card-{}", comment.id),
                    )))
                    .role(Role::Dialog)
                    .aria_label(format!("Comment from {}", agent.name))
                    .test_support()
                    .absolute()
                    .left(px(card_left))
                    .top(px(card_top))
                    .w(px(card_w))
                    .pt(px(10.))
                    .pr(px(10.))
                    .pb(px(10.))
                    .pl(px(12.))
                    .rounded(px(14.))
                    .bg(look.flag)
                    .shadow(look.pop_shadow.clone())
                    .when(dim, |d| d.opacity(pin_op))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .absolute()
                            .left(px(12.))
                            .top(px(11.))
                            .size(px(14.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(render_avatar_mark(agent, px(14.), look.flag_ink, px(9.5))),
                    )
                    .child(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("comment-head-{}", comment.id),
                            )))
                            .role(Role::Button)
                            .aria_label(format!("Collapse comment {}", comment.id))
                            .test_support()
                            .w_full()
                            .pl(px(22.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_close.update(cx, |s, cx| {
                                    s.comment_open_overrides.insert(cid_close.clone(), false);
                                    cx.notify();
                                });
                            })
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(look.flag_ink)
                                    .child(agent.name.clone()),
                            )
                            .child(
                                div()
                                    .ml_auto()
                                    .text_size(px(11.5))
                                    .line_height(px(16.))
                                    .text_color(look.flag_ink.opacity(0.5))
                                    .child("now"),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(6.))
                            .w_full()
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .text_color(look.flag_ink.opacity(0.86))
                            .child(comment.text.clone()),
                    )
                    .when_some(actions_row, |d, row| d.child(row))
                    .into_any_element();

                comment_els.push(open_card);
            }
        }

        // --- Interactive Suggestion Popover (Layer 6) ---
        let popover_el = active_open_sug.as_ref().and_then(|sid| {
            let sug = self.suggestions.iter().find(|s| &s.id == sid)?;
            let agent = agents_by_id.get(&sug.agent).copied();
            let agent_name: SharedString = agent
                .map(|a| a.name.clone())
                .unwrap_or_else(|| sug.agent.clone());
            let agent_col = agent.and_then(|a| a.color).unwrap_or(look.agent);
            let &(sx, sy, sh) = sug_popover_anchors.get(sid)?;

            let pop_w = POPOVER_W.min((sheet_w - 16.0).max(180.0));
            let pop_left = sx.clamp(8.0, (sheet_w - pop_w - 8.0).max(8.0));
            let pop_top = sy + sh + 6.0;

            let sug_rej = sug.clone();
            let sug_acc = sug.clone();
            let on_rej = self.on_reject.clone();
            let on_acc = self.on_accept.clone();
            let st_rej = state.clone();
            let st_acc = state.clone();
            let chip_hover = look.chip;
            let ink_hover = look.ink;

            let mark_el = agent.map(|a| render_avatar_mark(a, px(14.), agent_col, px(9.5)));

            Some(
                div()
                    .id(ElementId::from((self.id.clone(), "sug-popover")))
                    .role(Role::Dialog)
                    .aria_label("Suggestion")
                    .test_support()
                    .absolute()
                    .left(px(pop_left))
                    .top(px(pop_top))
                    .w(px(pop_w))
                    .p(px(10.))
                    .rounded(look.pop_radius)
                    .bg(look.overlay)
                    .shadow(look.pop_shadow.clone())
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .when_some(mark_el, |d, m| d.child(m))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(look.ink)
                                    .child(agent_name),
                            )
                            .child(div().text_color(look.muted).child(sug.action_label())),
                    )
                    .when_some(sug.note.clone(), |d, note| {
                        d.child(
                            div()
                                .mt(px(6.))
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.text)
                                .child(note),
                        )
                    })
                    .child(
                        div()
                            .mt(px(10.))
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id(ElementId::from((self.id.clone(), "sug-reject")))
                                    .role(Role::Button)
                                    .aria_label("Reject suggestion")
                                    .test_support()
                                    .h(px(30.))
                                    .px(px(12.))
                                    .rounded(px(6.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.muted)
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(move |s| s.bg(chip_hover).text_color(ink_hover))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(move |_, window, cx| {
                                        st_rej.update(cx, |s, cx| {
                                            s.open_suggestion = None;
                                            cx.notify();
                                        });
                                        if let Some(cb) = &on_rej {
                                            cb(&sug_rej, window, cx);
                                        }
                                    })
                                    .child("Reject"),
                            )
                            .child(
                                div()
                                    .id(ElementId::from((self.id.clone(), "sug-accept")))
                                    .role(Role::Button)
                                    .aria_label("Accept suggestion")
                                    .test_support()
                                    .h(px(30.))
                                    .px(px(12.))
                                    .rounded(px(6.))
                                    .bg(look.primary)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.on_primary)
                                    .cursor(CursorStyle::PointingHand)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(move |_, window, cx| {
                                        st_acc.update(cx, |s, cx| {
                                            s.open_suggestion = None;
                                            cx.notify();
                                        });
                                        if let Some(cb) = &on_acc {
                                            cb(&sug_acc, window, cx);
                                        }
                                    })
                                    .child("Accept"),
                            ),
                    ),
            )
        });

        // --- Fixed-height bottom fade mask (Layer 7: 50% -> 97% into page surface) ---
        let fade_overlay = self.height.map(|_| {
            let fade_col = theme.surface;
            let clear = Hsla { a: 0.0, ..fade_col };
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, (), window, _| {
                    let h = b.size.height;
                    let y50 = b.top() + h * 0.50;
                    let y97 = b.top() + h * 0.97;
                    let grad_bounds =
                        Bounds::from_corners(point(b.left(), y50), point(b.right(), y97));
                    window.paint_quad(quad(
                        grad_bounds,
                        Corners::all(px(0.)),
                        linear_gradient(
                            180.,
                            linear_color_stop(clear, 0.),
                            linear_color_stop(fade_col, 1.),
                        ),
                        Edges::all(px(0.)),
                        Hsla::transparent_black(),
                        BorderStyle::Solid,
                    ));
                    let solid_bounds = Bounds::from_corners(point(b.left(), y97), b.bottom_right());
                    window.paint_quad(quad(
                        solid_bounds,
                        Corners::all(px(0.)),
                        fade_col,
                        Edges::all(px(0.)),
                        Hsla::transparent_black(),
                        BorderStyle::Solid,
                    ));
                },
            )
            .size_full()
        });

        // --- Sheet width + bounds probe ---
        let st_measure = state.clone();
        let anchors_sheet = frame_anchors;
        let sheet_probe = canvas(
            move |b: Bounds<Pixels>, window, cx| {
                anchors_sheet.borrow_mut().sheet = Some(b);
                if b.size.width > px(0.) {
                    let prev = st_measure.read(cx).root_width.get();
                    if (prev - b.size.width).abs() > px(1.) {
                        st_measure.read(cx).root_width.set(b.size.width);
                        let st_next = st_measure.clone();
                        window.on_next_frame(move |_, cx| {
                            st_next.update(cx, |_, cx| cx.notify());
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let mut sheet = div()
            .relative()
            .w_full()
            .rounded(look.sheet_radius)
            .bg(look.tray)
            .flex()
            .flex_col()
            .when_some(self.height, |d, h| d.h(h).overflow_hidden())
            // Layer 0: Sheet bounds probe
            .child(div().absolute().inset_0().child(sheet_probe))
            // Layer 1: Inner paper card (`inset: 48px 4px 4px`)
            .child(
                div()
                    .absolute()
                    .top(px(BAR_HEIGHT))
                    .left(px(4.))
                    .right(px(4.))
                    .bottom(px(4.))
                    .rounded(look.paper_radius)
                    .bg(look.paper)
                    .shadow(look.card_shadow.clone()),
            )
            // Layer 2: Header bar
            .child(header_bar)
            // Layer 3: Document blocks
            .child(doc_body)
            // Layer 4: Visual cursors (carets, rounded arrows, gradient flags)
            .child(div().absolute().inset_0().child(cursor_overlay))
            // Layer 5: Interactive comment pins / cards
            .children(comment_els)
            // Layer 6: Interactive suggestion popover
            .when_some(popover_el, |d, pop| d.child(pop))
            // Layer 7: Bottom fade mask when `height` is set
            .when_some(fade_overlay, |d, ov| {
                d.child(div().absolute().inset_0().child(ov))
            });

        if self.height.is_none() {
            sheet = sheet.min_h(px(BAR_HEIGHT + 80.0));
        }

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .test_support()
            .w_full()
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(23.))
            .text_color(look.text)
            .flex()
            .flex_col()
            .when_some(tabs_el, |d, t| d.child(t))
            .child(sheet);

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root
    }
}
