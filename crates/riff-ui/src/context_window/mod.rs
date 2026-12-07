//! riff-uiux `ContextWindow`: what fills the model's context, shown as a field
//! of proportional cells — hover a part to light it up, expand attached files
//! to remove items, and compact the conversation to reclaim tokens.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, Corners, CursorStyle, Edges, ElementId, FontWeight, Hsla,
    ImageSource, InteractiveElement as _, IntoElement, MouseButton, MouseMoveEvent, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, Point, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    canvas, div, font, img, point, px, quad, relative, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Fill, Join, Mask, Origin, Stroke, Style, Transform};

use crate::paint::{parse_svg_path, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    CELL_GAP, DEFAULT_CELLS, DEFAULT_COLUMNS, DEFAULT_COMPACT_SHARE, DEFAULT_MAX_WIDTH,
    DEFAULT_WARN_AT, FULL_THRESHOLD, Look, NARROW_BP, SHIMMER_PERIOD_MS,
};

const CLAUDE_RAYS_PATH: &str = "M600 600L1083 515M600 600L1018 752M600 600L912 972M600 600L679 1048M600 600L431 1065M600 600L263 883M600 600L117 685M600 600L177 446M600 600L288 228M600 600L523 162M600 600L769 135M600 600L945 311";
const OPENAI_KNOT_PATH: &str = "M13.47 14.55L16.29 9.68A4.96 4.96 0 0 0 7.76 4.65M10.53 14.55L16.16 14.55A4.96 4.96 0 0 0 16.24 4.65M9.06 12.00L11.87 16.88A4.96 4.96 0 0 0 20.49 12.00M10.53 9.45L7.71 14.33A4.96 4.96 0 0 0 16.24 19.35M13.47 9.45L7.84 9.45A4.96 4.96 0 0 0 7.76 19.35M14.94 12.00L12.13 7.13A4.96 4.96 0 0 0 3.51 12.00";
const GEMINI_STAR_PATH: &str = "M12 1C12 7.075 16.925 12 23 12C16.925 12 12 16.925 12 23C12 16.925 7.075 12 1 12C7.075 12 12 7.075 12 1Z";

pub type RemoveItemHandler = Rc<dyn Fn(&str, &str, &mut Window, &mut App) + 'static>;
pub type CompactHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type ActionHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Optional 12px provider logo rendered inside the header's model pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContextModelIcon {
    Claude,
    OpenAi,
    Gemini,
}

/// Usage threshold level for the context window percentage and footer copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextLevel {
    Ok,
    Warn,
    Full,
}

/// One removable item (e.g. an attached file) inside a [`ContextPart`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextItem {
    pub id: SharedString,
    pub label: SharedString,
    pub tokens: u64,
}

impl ContextItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, tokens: u64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tokens,
        }
    }
}

/// One segment of the context window (e.g. System, Tools, Files, Conversation).
#[derive(Clone, Debug, PartialEq)]
pub struct ContextPart {
    pub id: SharedString,
    pub label: SharedString,
    pub tokens: u64,
    pub items: Option<Vec<ContextItem>>,
    pub locked: bool,
    /// `Some(share)` marks the part as compactable; uncontrolled compaction
    /// shrinks the part to `round(tokens * share)`.
    pub compact: Option<f32>,
    pub color: Option<Hsla>,
}

impl ContextPart {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, tokens: u64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tokens,
            items: None,
            locked: false,
            compact: None,
            color: None,
        }
    }

    pub fn with_items(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        items: impl IntoIterator<Item = ContextItem>,
    ) -> Self {
        let items: Vec<ContextItem> = items.into_iter().collect();
        let tokens = items.iter().map(|i| i.tokens).sum();
        Self {
            id: id.into(),
            label: label.into(),
            tokens,
            items: Some(items),
            locked: false,
            compact: None,
            color: None,
        }
    }

    pub fn items(mut self, items: impl IntoIterator<Item = ContextItem>) -> Self {
        let items: Vec<ContextItem> = items.into_iter().collect();
        self.tokens = items.iter().map(|i| i.tokens).sum();
        self.items = Some(items);
        self
    }

    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn compact(mut self, enabled: bool) -> Self {
        self.compact = enabled.then_some(DEFAULT_COMPACT_SHARE);
        self
    }

    pub fn compact_share(mut self, share: f32) -> Self {
        self.compact = Some(share.clamp(0.0, 1.0));
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// Optional trailing action button in the tray footer.
#[derive(Clone)]
pub struct ContextAction {
    pub label: SharedString,
    pub on_click: ActionHandler,
}

impl ContextAction {
    pub fn new(
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            on_click: Rc::new(on_click),
        }
    }
}

/// Deterministic state overrides for stories and visual regression tests.
#[derive(Clone, Debug, Default)]
pub struct ContextWindowPin {
    pub hovered_part: Option<SharedString>,
    pub open_part: Option<SharedString>,
    pub freeze: Option<Duration>,
}

/// Formats a token count matching upstream `fmt_tokens`:
/// `>= 999_950_000` → `{:.1}B`, `>= 999_950` → `{:.1}M`, `>= 1000` → `{:.1}K`, else integer.
pub fn fmt_tokens(n: u64) -> String {
    let v = n as f64;
    if n >= 999_950_000 {
        format!("{:.1}B", v / 1_000_000_000.0)
    } else if n >= 999_950 {
        format!("{:.1}M", v / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", v / 1_000.0)
    } else {
        format!("{n}")
    }
}

/// Formats a token count with trailing `.0` stripped before `K`/`M`/`B`
/// (e.g. `200_000` → `"200K"`, `24_400` → `"24.4K"`).
pub fn fmt_tokens_clean(n: u64) -> String {
    let raw = fmt_tokens(n);
    if let Some(prefix) = raw.strip_suffix(".0K") {
        format!("{prefix}K")
    } else if let Some(prefix) = raw.strip_suffix(".0M") {
        format!("{prefix}M")
    } else if let Some(prefix) = raw.strip_suffix(".0B") {
        format!("{prefix}B")
    } else {
        raw
    }
}

pub(crate) fn fmt_share_pct(part_tokens: u64, limit: u64) -> String {
    let share = if limit > 0 {
        part_tokens as f64 / limit as f64
    } else {
        0.0
    };
    if share < 0.1 {
        format!("{:.1}", share * 100.0)
    } else {
        format!("{}", (share * 100.0).round() as u64)
    }
}

pub(crate) fn classify_level(used: u64, limit: u64, warn_at: f32) -> ContextLevel {
    let ratio = if limit > 0 {
        used as f64 / limit as f64
    } else if used > 0 {
        1.0
    } else {
        0.0
    };
    if ratio >= FULL_THRESHOLD {
        ContextLevel::Full
    } else if (ratio as f32) >= warn_at {
        ContextLevel::Warn
    } else {
        ContextLevel::Ok
    }
}

pub(crate) fn effective_columns(columns: usize, narrow: bool) -> usize {
    let base = columns.max(1);
    if narrow {
        ((base as f32 * 2.0 / 3.0).round() as usize).max(8)
    } else {
        base
    }
}

/// Assigns each cell in `0..cell_count` to a part index (or `None` when free)
/// using upstream's cumulative rounding with a 1-cell minimum for non-empty parts.
pub(crate) fn allocate_cells(
    part_tokens: &[u64],
    limit: u64,
    cell_count: usize,
) -> Vec<Option<usize>> {
    let total = cell_count.max(1);
    let mut cells = vec![None; total];
    if limit == 0 {
        return cells;
    }
    let per_cell = limit as f64 / total as f64;
    let mut cum = 0.0f64;
    let mut cursor = 0usize;
    for (idx, &tokens) in part_tokens.iter().enumerate() {
        cum += tokens as f64;
        let rounded = (cum / per_cell).round() as usize;
        let min_end = if tokens > 0 { cursor + 1 } else { cursor };
        let end = total.min(min_end.max(rounded));
        for slot in &mut cells[cursor..end] {
            *slot = Some(idx);
        }
        cursor = end;
    }
    cells
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FieldGeom {
    pub cols: usize,
    pub rows: usize,
    pub cell: f32,
    pub gap: f32,
    pub height: f32,
}

impl FieldGeom {
    pub(crate) fn compute(field_w: f32, cell_count: usize, cols: usize) -> Self {
        let cols = cols.max(1);
        let total = cell_count.max(1);
        let rows = total.div_ceil(cols);
        let gap = CELL_GAP;
        let cell = ((field_w - (cols.saturating_sub(1) as f32) * gap) / cols as f32).max(2.0);
        let height = rows as f32 * cell + rows.saturating_sub(1) as f32 * gap;
        Self {
            cols,
            rows,
            cell,
            gap,
            height,
        }
    }

    pub(crate) fn hit_test(&self, local_x: f32, local_y: f32, total_cells: usize) -> Option<usize> {
        if total_cells == 0 || local_x < 0.0 || local_y < 0.0 {
            return None;
        }
        let step = self.cell + self.gap;
        let c = (local_x / step).floor() as usize;
        let r = (local_y / step).floor() as usize;
        if c >= self.cols || r >= self.rows {
            return None;
        }
        let idx = r * self.cols + c;
        (idx < total_cells).then_some(idx)
    }
}

/* ---------- Rasterized provider logos via swash::zeno ---------- */

fn over_pm(dst: &mut [f32; 4], rgb: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = rgb[0] * a + dst[0] * inv;
    dst[1] = rgb[1] * a + dst[1] * inv;
    dst[2] = rgb[2] * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

fn pm_to_image(pm: &[[f32; 4]], size_px: u32) -> Arc<RenderImage> {
    let mut bgra = vec![0u8; pm.len() * 4];
    for (i, &[r, g, b, a]) in pm.iter().enumerate() {
        if a <= 1e-4 {
            continue;
        }
        let inv = 1.0 / a;
        let p = i * 4;
        bgra[p] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    let img = RgbaImage::from_raw(size_px, size_px, bgra).expect("valid raster icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_claude() -> Arc<RenderImage> {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    IMG.get_or_init(|| {
        let sz = 48u32;
        let scale = sz as f32 / 1200.0;
        let mut st = Stroke::new(76.0);
        st.cap(Cap::Round).join(Join::Round);
        let mut mask = vec![0u8; (sz * sz) as usize];
        let cmds = parse_svg_path(CLAUDE_RAYS_PATH);
        Mask::new(cmds.as_slice())
            .size(sz, sz)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Stroke(st))
            .render_into(&mut mask, None);
        let rgb = [0xD9 as f32 / 255., 0x77 as f32 / 255., 0x57 as f32 / 255.];
        let mut pm = vec![[0.0f32; 4]; (sz * sz) as usize];
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
        pm_to_image(&pm, sz)
    })
    .clone()
}

fn raster_openai(dark: bool) -> Arc<RenderImage> {
    static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let slot = if dark { &DARK } else { &LIGHT };
    slot.get_or_init(|| {
        let sz = 48u32;
        let scale = sz as f32 / 24.0;
        let mut st = Stroke::new(1.65);
        st.cap(Cap::Round).join(Join::Round);
        let mut mask = vec![0u8; (sz * sz) as usize];
        let cmds = parse_svg_path(OPENAI_KNOT_PATH);
        Mask::new(cmds.as_slice())
            .size(sz, sz)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Stroke(st))
            .render_into(&mut mask, None);
        let rgb = if dark {
            [0x8b as f32 / 255., 0x8b as f32 / 255., 0x92 as f32 / 255.]
        } else {
            [0x8f as f32 / 255., 0x8f as f32 / 255., 0x8f as f32 / 255.]
        };
        let mut pm = vec![[0.0f32; 4]; (sz * sz) as usize];
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
        pm_to_image(&pm, sz)
    })
    .clone()
}

fn raster_gemini() -> Arc<RenderImage> {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    IMG.get_or_init(|| {
        let sz = 48u32;
        let scale = sz as f32 / 24.0;
        let mut mask = vec![0u8; (sz * sz) as usize];
        let cmds = parse_svg_path(GEMINI_STAR_PATH);
        Mask::new(cmds.as_slice())
            .size(sz, sz)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        let c0 = [0x1C as f32 / 255., 0x7D as f32 / 255., 1.0];
        let c1 = [0x1C as f32 / 255., 0x69 as f32 / 255., 1.0];
        let c2 = [0xB0 as f32 / 255., 0x4D as f32 / 255., 1.0];
        let w = sz as usize;
        let denom = (2.0 * sz as f32).max(1.0);
        let mut pm = vec![[0.0f32; 4]; w * w];
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                let x = (i % w) as f32 + 0.5;
                let y = (i / w) as f32 + 0.5;
                let t = ((x + y) / denom).clamp(0.0, 1.0);
                let rgb = if t <= 0.5 {
                    let f = t * 2.0;
                    [
                        c0[0] + (c1[0] - c0[0]) * f,
                        c0[1] + (c1[1] - c0[1]) * f,
                        c0[2] + (c1[2] - c0[2]) * f,
                    ]
                } else {
                    let f = (t - 0.5) * 2.0;
                    [
                        c1[0] + (c2[0] - c1[0]) * f,
                        c1[1] + (c2[1] - c1[1]) * f,
                        c1[2] + (c2[2] - c1[2]) * f,
                    ]
                };
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
        pm_to_image(&pm, sz)
    })
    .clone()
}

fn model_icon_image(icon: ContextModelIcon, dark: bool) -> Arc<RenderImage> {
    match icon {
        ContextModelIcon::Claude => raster_claude(),
        ContextModelIcon::OpenAi => raster_openai(dark),
        ContextModelIcon::Gemini => raster_gemini(),
    }
}

/* ---------- Vector glyphs ---------- */

fn p_box(b: Bounds<Pixels>, x: f32, y: f32, vb: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / vb),
        b.origin.y + b.size.height * (y / vb),
    )
}

fn icon_chevron(open: bool, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, if open { 12.0 - y } else { y }, 12.0);
                    let sw = b.size.width * (1.35 / 12.0);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(pt(3.0, 4.5));
                    pb.line_to(pt(6.0, 7.5));
                    pb.line_to(pt(9.0, 4.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_compact(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.25 / 12.0);
                    let mut top = PathBuilder::stroke(sw);
                    top.move_to(pt(3.5, 2.5));
                    top.line_to(pt(6.0, 5.0));
                    top.line_to(pt(8.5, 2.5));
                    if let Ok(p) = top.build() {
                        window.paint_path(p, color);
                    }
                    let mut bot = PathBuilder::stroke(sw);
                    bot.move_to(pt(3.5, 9.5));
                    bot.line_to(pt(6.0, 7.0));
                    bot.line_to(pt(8.5, 9.5));
                    if let Ok(p) = bot.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_check(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.4 / 12.0);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(pt(2.5, 6.2));
                    pb.line_to(pt(5.0, 8.7));
                    pb.line_to(pt(9.5, 3.6));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_close(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.3 / 12.0);
                    let mut a = PathBuilder::stroke(sw);
                    a.move_to(pt(3.4, 3.4));
                    a.line_to(pt(8.6, 8.6));
                    if let Ok(p) = a.build() {
                        window.paint_path(p, color);
                    }
                    let mut c = PathBuilder::stroke(sw);
                    c.move_to(pt(8.6, 3.4));
                    c.line_to(pt(3.4, 8.6));
                    if let Ok(p) = c.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_arrow_right(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.3 / 12.0);
                    let mut stem = PathBuilder::stroke(sw);
                    stem.move_to(pt(2.5, 6.0));
                    stem.line_to(pt(9.3, 6.0));
                    if let Ok(p) = stem.build() {
                        window.paint_path(p, color);
                    }
                    let mut head = PathBuilder::stroke(sw);
                    head.move_to(pt(6.4, 3.1));
                    head.line_to(pt(9.3, 6.0));
                    head.line_to(pt(6.4, 8.9));
                    if let Ok(p) = head.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/* ---------- Component state & builder ---------- */

struct CwState {
    hovered_part: Option<SharedString>,
    open_part: Option<SharedString>,
    removed_items: HashSet<(SharedString, SharedString)>,
    compacted_tokens: HashMap<SharedString, u64>,
    compacted_ids: HashSet<SharedString>,
    last_saved: Option<u64>,
    hovered_compact: Option<SharedString>,
    hovered_remove: Option<(SharedString, SharedString)>,
    hovered_action: bool,
    measured_width: Cell<Pixels>,
    field_bounds: Cell<Bounds<Pixels>>,
    started: Instant,
}

impl CwState {
    fn new(init_w: Pixels) -> Self {
        Self {
            hovered_part: None,
            open_part: None,
            removed_items: HashSet::new(),
            compacted_tokens: HashMap::new(),
            compacted_ids: HashSet::new(),
            last_saved: None,
            hovered_compact: None,
            hovered_remove: None,
            hovered_action: false,
            measured_width: Cell::new(init_w),
            field_bounds: Cell::new(Bounds::default()),
            started: Instant::now(),
        }
    }
}

struct ResolvedPart {
    id: SharedString,
    label: SharedString,
    tokens: u64,
    items: Option<Vec<ContextItem>>,
    locked: bool,
    compact: Option<f32>,
    color: Hsla,
}

/// Interactive context-window token visualizer with a proportional cell field,
/// expandable removable file lists, and conversation compaction.
#[derive(IntoElement)]
pub struct ContextWindow {
    id: ElementId,
    limit: u64,
    parts: Vec<ContextPart>,
    title: SharedString,
    model: Option<SharedString>,
    model_icon: Option<ContextModelIcon>,
    on_remove_item: Option<RemoveItemHandler>,
    on_compact: Option<CompactHandler>,
    compacting_part: Option<SharedString>,
    action: Option<ContextAction>,
    warn_at: f32,
    cells: usize,
    columns: usize,
    width: Option<Pixels>,
    pin: ContextWindowPin,
}

impl ContextWindow {
    pub fn new(
        id: impl Into<ElementId>,
        limit: u64,
        parts: impl IntoIterator<Item = ContextPart>,
    ) -> Self {
        Self {
            id: id.into(),
            limit,
            parts: parts.into_iter().collect(),
            title: "Context window".into(),
            model: None,
            model_icon: None,
            on_remove_item: None,
            on_compact: None,
            compacting_part: None,
            action: None,
            warn_at: DEFAULT_WARN_AT,
            cells: DEFAULT_CELLS,
            columns: DEFAULT_COLUMNS,
            width: None,
            pin: ContextWindowPin::default(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn model_icon(mut self, icon: ContextModelIcon) -> Self {
        self.model_icon = Some(icon);
        self
    }

    pub fn on_remove_item(
        mut self,
        handler: impl Fn(&str, &str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_remove_item = Some(Rc::new(handler));
        self
    }

    pub fn on_compact(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_compact = Some(Rc::new(handler));
        self
    }

    pub fn compacting(mut self, part_id: Option<impl Into<SharedString>>) -> Self {
        self.compacting_part = part_id.map(Into::into);
        self
    }

    pub fn action(mut self, action: ContextAction) -> Self {
        self.action = Some(action);
        self
    }

    pub fn action_button(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(ContextAction::new(label, on_click));
        self
    }

    pub fn warn_at(mut self, share: f32) -> Self {
        self.warn_at = share.clamp(0.0, 1.0);
        self
    }

    pub fn cells(mut self, cells: usize) -> Self {
        self.cells = cells.max(1);
        self
    }

    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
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

    #[doc(hidden)]
    pub fn pin(mut self, pin: ContextWindowPin) -> Self {
        self.pin = pin;
        self
    }
}

impl RenderOnce for ContextWindow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let init_w = self.width.unwrap_or(px(DEFAULT_MAX_WIDTH));

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                CwState::new(init_w)
            });

        let (
            hovered_part_st,
            open_part_st,
            removed_items,
            compacted_tokens,
            compacted_ids,
            last_saved,
            hovered_compact,
            hovered_remove,
            hovered_action,
            measured_w,
            started,
        ) = {
            let s = state.read(cx);
            (
                s.hovered_part.clone(),
                s.open_part.clone(),
                s.removed_items.clone(),
                s.compacted_tokens.clone(),
                s.compacted_ids.clone(),
                s.last_saved,
                s.hovered_compact.clone(),
                s.hovered_remove.clone(),
                s.hovered_action,
                s.measured_width.get(),
                s.started,
            )
        };

        let width_now = self.width.unwrap_or(measured_w).as_f32();
        let narrow = width_now <= NARROW_BP;
        let eff_cols = effective_columns(self.columns, narrow);
        let cell_count = self.cells.max(1);

        let resolved: Vec<ResolvedPart> = self
            .parts
            .iter()
            .enumerate()
            .map(|(idx, part)| {
                let color = part.color.unwrap_or(look.palette[idx % look.palette.len()]);
                let remaining_items = part.items.as_ref().map(|items| {
                    items
                        .iter()
                        .filter(|item| !removed_items.contains(&(part.id.clone(), item.id.clone())))
                        .cloned()
                        .collect::<Vec<_>>()
                });
                let tokens = if let Some(&ov) = compacted_tokens.get(&part.id) {
                    ov
                } else if let Some(rem) = &remaining_items {
                    rem.iter().map(|i| i.tokens).sum()
                } else {
                    part.tokens
                };
                ResolvedPart {
                    id: part.id.clone(),
                    label: part.label.clone(),
                    tokens,
                    items: remaining_items,
                    locked: part.locked,
                    compact: part.compact,
                    color,
                }
            })
            .collect();

        let used: u64 = resolved.iter().map(|p| p.tokens).sum();
        let free: u64 = self.limit.saturating_sub(used);
        let level = classify_level(used, self.limit, self.warn_at);
        let pct_total: u64 = if self.limit > 0 {
            ((used as f64 / self.limit as f64) * 100.0).round() as u64
        } else {
            0
        };

        let hovered_part_id = self
            .pin
            .hovered_part
            .clone()
            .or(hovered_part_st)
            .filter(|hid| resolved.iter().any(|p| &p.id == hid));
        let hovered_part_idx = hovered_part_id
            .as_ref()
            .and_then(|hid| resolved.iter().position(|p| &p.id == hid));
        let hovered_part = hovered_part_idx.map(|i| &resolved[i]);

        let open_part_id = self.pin.open_part.clone().or(open_part_st);

        let compacting_idx = self
            .compacting_part
            .as_ref()
            .and_then(|cid| resolved.iter().position(|p| &p.id == cid));
        let is_compacting = self.compacting_part.is_some();

        let anim_ms = if let Some(dur) = self.pin.freeze {
            dur.as_secs_f32() * 1000.0
        } else if reduce_motion {
            0.0
        } else {
            if is_compacting {
                let st_raf = state.clone();
                window.on_next_frame(move |_, cx| {
                    st_raf.update(cx, |_, cx| cx.notify());
                });
            }
            started.elapsed().as_secs_f32() * 1000.0
        };

        let part_tokens: Vec<u64> = resolved.iter().map(|p| p.tokens).collect();
        let alloc = Rc::new(allocate_cells(&part_tokens, self.limit, cell_count));

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mono_font = font(theme.font_mono.clone());

        // ---- Card header ----
        let model_pill = self.model.clone().map(|model_name| {
            let icon_el = self.model_icon.map(|kind| {
                let img_arc = model_icon_image(kind, look.dark);
                img(ImageSource::Render(img_arc))
                    .flex_none()
                    .size(px(12.))
                    .object_fit(ObjectFit::Contain)
            });
            div()
                .flex_none()
                .max_w(if narrow {
                    relative(0.42)
                } else {
                    relative(0.62)
                })
                .h(px(20.))
                .pl(px(6.))
                .pr(px(7.))
                .rounded(px(5.))
                .bg(look.well)
                .flex()
                .items_center()
                .gap(px(5.))
                .when_some(icon_el, |d, ic| d.child(ic))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font(mono_font.clone())
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(look.muted)
                        .child(model_name),
                )
        });

        let head = div()
            .w_full()
            .min_h(px(22.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.text)
                    .child(self.title.clone()),
            )
            .when_some(model_pill, |d, p| d.child(p));

        // ---- Big figure row ----
        let figure_tokens = hovered_part.map(|p| p.tokens).unwrap_or(used);
        let figure_sub = match hovered_part {
            Some(p) => p.label.to_string(),
            None => format!("of {} tokens", fmt_tokens_clean(self.limit)),
        };
        let pct_color = match level {
            ContextLevel::Ok => look.muted,
            ContextLevel::Warn => look.warn,
            ContextLevel::Full => look.full,
        };

        let figure = div()
            .w_full()
            .mt(px(8.))
            .flex()
            .items_baseline()
            .gap(px(7.))
            .child(
                div()
                    .flex_none()
                    .font(tnum_font.clone())
                    .text_size(px(24.))
                    .line_height(px(30.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child(fmt_tokens(figure_tokens)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(figure_sub),
            )
            .child(
                div()
                    .flex_none()
                    .font(tnum_font.clone())
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(pct_color)
                    .child(format!("{pct_total}%")),
            );

        // ---- Cell field canvas ----
        let est_field_w = (width_now - 8.0 - 28.0).max(40.0);
        let est_geom = FieldGeom::compute(est_field_w, cell_count, eff_cols);

        let alloc_paint = alloc.clone();
        let part_colors: Vec<Hsla> = resolved.iter().map(|p| p.color).collect();
        let free_color = look.free;
        let st_field_bounds = state.clone();

        let field_canvas = canvas(
            move |bounds: Bounds<Pixels>, _, cx| {
                st_field_bounds.read(cx).field_bounds.set(bounds);
            },
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                let geom = FieldGeom::compute(bounds.size.width.as_f32(), cell_count, eff_cols);
                let step = geom.cell + geom.gap;
                let base_r = px(geom.cell * 0.26);

                let paint_one = |idx: usize,
                                 owner: Option<usize>,
                                 elevated: bool,
                                 window: &mut Window| {
                    let row = idx / geom.cols;
                    let col = idx % geom.cols;
                    let x = bounds.origin.x + px(col as f32 * step);
                    let y = bounds.origin.y + px(row as f32 * step);
                    let mut color = match owner {
                        Some(pidx) => part_colors[pidx],
                        None => free_color,
                    };
                    if hovered_part_idx.is_some() && owner.is_some() && !elevated {
                        color.a *= 0.22;
                    }
                    if let Some(cidx) = compacting_idx
                        && owner == Some(cidx)
                    {
                        let wave =
                            ((anim_ms / SHIMMER_PERIOD_MS) * TAU - (col as f32) * 0.25).sin() * 0.5
                                + 0.5;
                        color.a *= 0.42 + 0.58 * wave;
                    }
                    let base_rect = Bounds::new(point(x, y), size(px(geom.cell), px(geom.cell)));
                    let (rect, radius) = if elevated {
                        let grow = px(geom.cell * 0.06);
                        (base_rect.dilate(grow), px(geom.cell * 1.12 * 0.26))
                    } else {
                        (base_rect, base_r)
                    };
                    window.paint_quad(quad(
                        rect,
                        Corners::all(radius),
                        color,
                        Edges::all(px(0.)),
                        Hsla::transparent_black(),
                        BorderStyle::Solid,
                    ));
                };

                for (idx, &owner) in alloc_paint.iter().enumerate() {
                    if hovered_part_idx.is_some() && owner == hovered_part_idx {
                        continue;
                    }
                    paint_one(idx, owner, false, window);
                }
                if let Some(hidx) = hovered_part_idx {
                    for (idx, &owner) in alloc_paint.iter().enumerate() {
                        if owner == Some(hidx) {
                            paint_one(idx, owner, true, window);
                        }
                    }
                }
            },
        )
        .size_full();

        let part_ids_rc: Rc<Vec<SharedString>> =
            Rc::new(resolved.iter().map(|p| p.id.clone()).collect());
        let alloc_move = alloc.clone();
        let ids_move = part_ids_rc.clone();
        let st_fmove = state.clone();
        let st_fleave = state.clone();

        let field = div()
            .id(ElementId::from((self.id.clone(), "field")))
            .role(Role::Group)
            .aria_label("Context usage cells")
            .w_full()
            .h(px(est_geom.height))
            .mt(px(10.))
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                let bounds = st_fmove.read(cx).field_bounds.get();
                let geom = FieldGeom::compute(bounds.size.width.as_f32(), cell_count, eff_cols);
                let hit = geom.hit_test(
                    (ev.position.x - bounds.origin.x).as_f32(),
                    (ev.position.y - bounds.origin.y).as_f32(),
                    cell_count,
                );
                let next = hit
                    .and_then(|i| alloc_move.get(i).copied().flatten())
                    .and_then(|pidx| ids_move.get(pidx).cloned());
                st_fmove.update(cx, |s, cx| {
                    if s.hovered_part != next {
                        s.hovered_part = next;
                        cx.notify();
                    }
                });
            })
            .on_hover(move |over, _, cx| {
                if !*over {
                    st_fleave.update(cx, |s, cx| {
                        if s.hovered_part.is_some() {
                            s.hovered_part = None;
                            cx.notify();
                        }
                    });
                }
            })
            .child(field_canvas);

        // ---- Parts list ----
        let mut parts_list = div()
            .id(ElementId::from((self.id.clone(), "parts-list")))
            .role(Role::List)
            .w_full()
            .mt(px(8.))
            .flex()
            .flex_col();

        for part in &resolved {
            let is_hovered = hovered_part_id.as_ref() == Some(&part.id);
            let dimmed = hovered_part_id.is_some() && !is_hovered;
            let has_items = part.items.is_some();
            let is_open = has_items && open_part_id.as_ref() == Some(&part.id);
            let is_compacted = compacted_ids.contains(&part.id);
            let is_part_compacting = self.compacting_part.as_ref() == Some(&part.id);

            let compact_control: Option<AnyElement> = if let Some(share) = part.compact
                && !part.locked
            {
                if is_compacted {
                    Some(
                        div()
                            .flex_none()
                            .h(px(22.))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.ok)
                            .child(icon_check(look.ok))
                            .when(!narrow, |d| d.child("Compacted"))
                            .into_any_element(),
                    )
                } else if is_part_compacting {
                    Some(
                        div()
                            .flex_none()
                            .h(px(22.))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .child("Compacting…")
                            .into_any_element(),
                    )
                } else {
                    let cmp_hov = hovered_compact.as_ref() == Some(&part.id);
                    let pid_h = part.id.clone();
                    let pid_c = part.id.clone();
                    let st_ch = state.clone();
                    let st_cc = state.clone();
                    let on_compact = self.on_compact.clone();
                    let cur_tokens = part.tokens;
                    let fg = if cmp_hov { look.ink } else { look.muted };

                    Some(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("compact-{}", part.id),
                            )))
                            .role(Role::Button)
                            .aria_label(SharedString::from(format!("Compact {}", part.label)))
                            .flex_none()
                            .h(px(22.))
                            .pl(px(5.))
                            .pr(px(if narrow { 5. } else { 6. }))
                            .rounded(px(7.))
                            .when(cmp_hov, |d| d.bg(look.card))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(fg)
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |over, _, cx| {
                                st_ch.update(cx, |s, cx| {
                                    let next = if *over {
                                        Some(pid_h.clone())
                                    } else if s.hovered_compact.as_ref() == Some(&pid_h) {
                                        None
                                    } else {
                                        s.hovered_compact.clone()
                                    };
                                    if s.hovered_compact != next {
                                        s.hovered_compact = next;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(move |_, window, cx| {
                                if let Some(cb) = &on_compact {
                                    cb(&pid_c, window, cx);
                                } else {
                                    let target =
                                        (cur_tokens as f64 * f64::from(share)).round() as u64;
                                    let saved = cur_tokens.saturating_sub(target);
                                    let key = pid_c.clone();
                                    st_cc.update(cx, |s, cx| {
                                        s.compacted_tokens.insert(key.clone(), target);
                                        s.compacted_ids.insert(key);
                                        s.last_saved = Some(saved);
                                        s.hovered_compact = None;
                                        cx.notify();
                                    });
                                }
                            })
                            .child(icon_compact(fg))
                            .when(!narrow, |d| d.child("Compact"))
                            .test_support()
                            .into_any_element(),
                    )
                }
            } else {
                None
            };

            let label_row = div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.text)
                        .child(part.label.clone()),
                )
                .when(has_items, |d| d.child(icon_chevron(is_open, look.muted)));

            let pid_toggle = part.id.clone();
            let st_toggle = state.clone();

            let main_row = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("part-row-{}", part.id),
                )))
                .when(has_items, |d| {
                    d.role(Role::Button)
                        .aria_label(part.label.clone())
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_toggle.update(cx, |s, cx| {
                                if s.open_part.as_ref() == Some(&pid_toggle) {
                                    s.open_part = None;
                                } else {
                                    s.open_part = Some(pid_toggle.clone());
                                }
                                cx.notify();
                            });
                        })
                })
                .w_full()
                .h(px(30.))
                .flex()
                .items_center()
                .gap(px(9.))
                .child(
                    div()
                        .flex_none()
                        .size(px(7.))
                        .rounded(px(2.))
                        .bg(part.color),
                )
                .child(label_row)
                .when_some(compact_control, |d, c| d.child(c))
                .child(
                    div()
                        .flex_none()
                        .min_w(px(52.))
                        .flex()
                        .justify_end()
                        .font(tnum_font.clone())
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.ink)
                        .child(fmt_tokens_clean(part.tokens)),
                )
                .test_support();

            let items_section = (is_open).then(|| {
                let items = part.items.as_deref().unwrap_or(&[]);
                let mut box_el = div().w_full().pl(px(17.)).pb(px(8.)).flex().flex_col();

                if items.is_empty() {
                    box_el = box_el.child(
                        div()
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .child("Nothing attached"),
                    );
                } else {
                    for item in items {
                        let key_pair = (part.id.clone(), item.id.clone());
                        let rem_hov = hovered_remove.as_ref() == Some(&key_pair);
                        let st_rh = state.clone();
                        let st_rc = state.clone();
                        let pair_h = key_pair.clone();
                        let pair_c = key_pair;
                        let on_remove = self.on_remove_item.clone();

                        let remove_btn = (!part.locked).then(|| {
                            div()
                                .id(ElementId::from((
                                    self.id.clone(),
                                    format!("rm-{}-{}", part.id, item.id),
                                )))
                                .role(Role::Button)
                                .aria_label(SharedString::from(format!("Remove {}", item.label)))
                                .flex_none()
                                .size(px(22.))
                                .rounded(px(6.))
                                .when(rem_hov, |d| d.bg(look.full_bg))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor(CursorStyle::PointingHand)
                                .on_hover(move |over, _, cx| {
                                    st_rh.update(cx, |s, cx| {
                                        let next = if *over {
                                            Some(pair_h.clone())
                                        } else if s.hovered_remove.as_ref() == Some(&pair_h) {
                                            None
                                        } else {
                                            s.hovered_remove.clone()
                                        };
                                        if s.hovered_remove != next {
                                            s.hovered_remove = next;
                                            cx.notify();
                                        }
                                    });
                                })
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(move |_, window, cx| {
                                    if let Some(cb) = &on_remove {
                                        cb(&pair_c.0, &pair_c.1, window, cx);
                                    } else {
                                        let pair = pair_c.clone();
                                        st_rc.update(cx, |s, cx| {
                                            s.removed_items.insert(pair);
                                            s.hovered_remove = None;
                                            cx.notify();
                                        });
                                    }
                                })
                                .child(icon_close(if rem_hov { look.full } else { look.muted }))
                                .test_support()
                        });

                        box_el = box_el.child(
                            div()
                                .w_full()
                                .h(px(28.))
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .font(mono_font.clone())
                                        .text_size(px(11.5))
                                        .line_height(px(16.))
                                        .text_color(look.text)
                                        .child(item.label.clone()),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .font(tnum_font.clone())
                                        .text_size(px(12.5))
                                        .line_height(px(16.))
                                        .text_color(look.muted)
                                        .child(fmt_tokens_clean(item.tokens)),
                                )
                                .when_some(remove_btn, |d, b| d.child(b)),
                        );
                    }
                }
                box_el
            });

            let pid_hov = part.id.clone();
            let st_phov = state.clone();

            parts_list = parts_list.child(
                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("part-{}", part.id),
                    )))
                    .role(Role::ListItem)
                    .mx(px(-8.))
                    .px(px(8.))
                    .rounded(px(10.))
                    .min_h(px(30.))
                    .when(is_hovered, |d| d.bg(look.well))
                    .when(dimmed, |d| d.opacity(0.55))
                    .flex()
                    .flex_col()
                    .on_hover(move |over, _, cx| {
                        st_phov.update(cx, |s, cx| {
                            let next = if *over {
                                Some(pid_hov.clone())
                            } else if s.hovered_part.as_ref() == Some(&pid_hov) {
                                None
                            } else {
                                s.hovered_part.clone()
                            };
                            if s.hovered_part != next {
                                s.hovered_part = next;
                                cx.notify();
                            }
                        });
                    })
                    .child(main_row)
                    .when_some(items_section, |d, sec| d.child(sec)),
            );
        }

        let card = div()
            .w_full()
            .pt(px(12.))
            .px(px(14.))
            .pb(px(8.))
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .child(head)
            .child(figure)
            .child(field)
            .child(parts_list);

        // ---- Tray footer ----
        let (caption_text, caption_ok) = if is_compacting {
            ("Compacting…".to_owned(), false)
        } else if let Some(hp) = hovered_part {
            (
                format!(
                    "{} · {}% of the window",
                    hp.label,
                    fmt_share_pct(hp.tokens, self.limit)
                ),
                false,
            )
        } else if let Some(saved) = last_saved {
            (format!("Saved {} tokens", fmt_tokens_clean(saved)), true)
        } else {
            match level {
                ContextLevel::Full => {
                    if used > self.limit {
                        (
                            format!("{} over the limit", fmt_tokens_clean(used - self.limit)),
                            false,
                        )
                    } else {
                        ("Window is full".to_owned(), false)
                    }
                }
                ContextLevel::Warn => (format!("{} left", fmt_tokens_clean(free)), false),
                ContextLevel::Ok => (format!("{} free", fmt_tokens_clean(free)), false),
            }
        };

        let action_btn = self.action.map(|act| {
            let st_ah = state.clone();
            let fg = if hovered_action { look.ink } else { look.text };
            div()
                .id(ElementId::from((self.id.clone(), "action")))
                .role(Role::Button)
                .aria_label(act.label.clone())
                .flex_none()
                .h(px(26.))
                .pl(px(8.))
                .pr(px(6.))
                .rounded(px(10.))
                .when(hovered_action, |d| d.bg(look.card))
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.5))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |over, _, cx| {
                    st_ah.update(cx, |s, cx| {
                        if s.hovered_action != *over {
                            s.hovered_action = *over;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    (act.on_click)(window, cx);
                })
                .child(act.label)
                .child(icon_arrow_right(fg))
                .test_support()
        });

        let foot = div()
            .w_full()
            .min_h(px(38.))
            .pt(px(4.))
            .pr(px(4.))
            .pb(px(0.))
            .pl(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font(tnum_font)
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(if caption_ok { look.ok } else { look.muted })
                    .child(caption_text),
            )
            .when_some(action_btn, |d, b| d.child(b));

        let st_measure = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .relative()
            .w_full()
            .max_w(self.width.unwrap_or(px(DEFAULT_MAX_WIDTH)))
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.text)
            .flex()
            .flex_col()
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b, _, cx| {
                            if b.size.width > px(0.) {
                                st_measure.read(cx).measured_width.set(b.size.width);
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(card)
            .child(foot)
            .test_support()
    }
}
