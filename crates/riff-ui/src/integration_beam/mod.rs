//! riff-uiux `IntegrationBeam`: hub-and-spoke integration diagram with curved
//! cubic Bezier beams, animated light pulses, click-to-pause tool tiles, hover
//! & focus tooltips, live status chip, and responsive wide / stacked layouts.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::BTreeSet;
use std::f32::consts::PI;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, CursorStyle, ElementId, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ObjectFit, ParentElement as _,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, TestSupportExt as _, Window, canvas, div, img, point,
    prelude::FluentBuilder as _, px,
};

use crate::paint::{drop_shadows, mix, paint_rounded, rgba};
use crate::theme::RiffTheme;
pub use style::BeamLogo;
use style::{
    BEAM_STROKE_W, CHIP_DOT_SIZE, CHIP_HEIGHT, CHIP_OFFSET_Y, DIM_OPACITY, HUB_MARK_SIZE,
    INITIAL_DELAY_MS, Look, NARROW_BP, NARROW_HUB_RADIUS, NARROW_HUB_SIZE, NARROW_PAD_BOTTOM,
    NARROW_ROW_GAP, NARROW_TILE_MAX, NARROW_TILE_MIN, NARROW_TILE_RADIUS, PAUSED_BEAM_OPACITY,
    PAUSED_LOGO_OPACITY, PULSE_CORE_W, PULSE_GLOW_ALPHA, PULSE_GLOW_W, PULSE_LEN_RATIO,
    PULSE_MAX_DASH, REST_MS, STAGGER_MS, TIP_GAP, TIP_HEIGHT, TIP_RADIUS, TRAVEL_MS,
    WIDE_GROUP_GAP, WIDE_HUB_RADIUS, WIDE_HUB_SIZE, WIDE_LOGO_SIZE, WIDE_MIN_SPACER, WIDE_PAD_Y,
    WIDE_TILE_RADIUS, WIDE_TILE_SIZE, beam_logo_image, product_mark_image,
};

/// One connected tool tile on the left (input) or right (output) side of
/// [`IntegrationBeam`].
#[derive(Clone, Debug, PartialEq)]
pub struct BeamTool {
    pub name: SharedString,
    pub logo: BeamLogo,
}

impl BeamTool {
    pub fn new(name: impl Into<SharedString>, logo: BeamLogo) -> Self {
        Self {
            name: name.into(),
            logo,
        }
    }
}

/// Center hub configuration for [`IntegrationBeam`].
#[derive(Clone, Debug, PartialEq)]
pub struct BeamCenter {
    pub name: SharedString,
    pub logo: Option<BeamLogo>,
}

impl Default for BeamCenter {
    fn default() -> Self {
        Self {
            name: "Acme".into(),
            logo: None,
        }
    }
}

impl BeamCenter {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            logo: None,
        }
    }

    pub fn logo(mut self, logo: BeamLogo) -> Self {
        self.logo = Some(logo);
        self
    }
}

/// Built-in default left tools matching `integration-beam.tsx` (`Slack`, `Notion`, `Gmail`).
pub fn default_left_tools() -> Vec<BeamTool> {
    vec![
        BeamTool::new("Slack", BeamLogo::Slack),
        BeamTool::new("Notion", BeamLogo::Notion),
        BeamTool::new("Gmail", BeamLogo::Gmail),
    ]
}

/// Built-in default right tools matching `integration-beam.tsx` (`HubSpot`, `Linear`, `Google Drive`).
pub fn default_right_tools() -> Vec<BeamTool> {
    vec![
        BeamTool::new("HubSpot", BeamLogo::HubSpot),
        BeamTool::new("Linear", BeamLogo::Linear),
        BeamTool::new("Google Drive", BeamLogo::GoogleDrive),
    ]
}

/// Deterministic overrides for stories and visual regression tests.
#[derive(Clone, Debug, Default)]
pub struct IntegrationBeamPin {
    pub freeze: Option<Duration>,
    pub hovered: Option<usize>,
    pub focused: Option<usize>,
    pub paused: Vec<usize>,
}

/* ---------- Pure geometry, curve & timing helpers ---------- */

pub(crate) fn resolve_tools(
    left: Option<Vec<BeamTool>>,
    right: Option<Vec<BeamTool>>,
) -> (Vec<BeamTool>, Vec<BeamTool>) {
    let l = left.unwrap_or_else(default_left_tools);
    let r = right.unwrap_or_else(default_right_tools);
    if l.is_empty() && r.is_empty() {
        (default_left_tools(), default_right_tools())
    } else {
        (l, r)
    }
}

pub(crate) fn default_aria_label(
    center_name: &str,
    left: &[BeamTool],
    right: &[BeamTool],
) -> String {
    let names: Vec<&str> = left
        .iter()
        .chain(right.iter())
        .map(|t| t.name.as_ref())
        .collect();
    format!("{center_name} connected to {}", names.join(", "))
}

pub(crate) fn status_label(connected: usize, syncing: bool) -> String {
    if connected == 0 {
        "All paused".to_owned()
    } else if syncing {
        "Syncing…".to_owned()
    } else {
        format!("{connected} connected")
    }
}

pub(crate) fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    -((PI * t).cos() - 1.0) * 0.5
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CubicBezier {
    pub p0: (f32, f32),
    pub c1: (f32, f32),
    pub c2: (f32, f32),
    pub p3: (f32, f32),
}

/// Builds the cubic Bezier S-curve connecting `a` to `b`.
///
/// - Side-by-side (`!stacked`): `M a.x a.y C mx a.y, mx b.y, b.x b.y`
/// - Stacked (`stacked`): `M a.x a.y C a.x my, b.x my, b.x b.y`
pub(crate) fn beam_curve(a: (f32, f32), b: (f32, f32), stacked: bool) -> CubicBezier {
    if stacked {
        let my = (a.1 + b.1) * 0.5;
        CubicBezier {
            p0: a,
            c1: (a.0, my),
            c2: (b.0, my),
            p3: b,
        }
    } else {
        let mx = (a.0 + b.0) * 0.5;
        CubicBezier {
            p0: a,
            c1: (mx, a.1),
            c2: (mx, b.1),
            p3: b,
        }
    }
}

/// Evaluates `c` into an arc-length parameterized polyline `(x, y, cum_len)`.
pub(crate) fn sample_cubic(c: CubicBezier, steps: usize) -> Vec<(f32, f32, f32)> {
    let steps = steps.max(4);
    let mut out = Vec::with_capacity(steps + 1);
    let mut acc = 0.0f32;
    let mut prev = c.p0;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let u = 1.0 - t;
        let u2 = u * u;
        let u3 = u2 * u;
        let t2 = t * t;
        let t3 = t2 * t;
        let x = u3 * c.p0.0 + 3.0 * u2 * t * c.c1.0 + 3.0 * u * t2 * c.c2.0 + t3 * c.p3.0;
        let y = u3 * c.p0.1 + 3.0 * u2 * t * c.c1.1 + 3.0 * u * t2 * c.c2.1 + t3 * c.p3.1;
        if k > 0 {
            acc += (x - prev.0).hypot(y - prev.1);
        }
        out.push((x, y, acc));
        prev = (x, y);
    }
    out
}

/// Extracts the sub-polyline covering arc-length interval `[s0, s1]`.
pub(crate) fn slice_polyline(pts: &[(f32, f32, f32)], s0: f32, s1: f32) -> Vec<(f32, f32)> {
    if pts.len() < 2 || s1 <= s0 {
        return Vec::new();
    }
    let total = pts.last().map_or(0.0, |p| p.2);
    let a = s0.clamp(0.0, total);
    let b = s1.clamp(0.0, total);
    if b - a < 0.2 {
        return Vec::new();
    }

    let sample_at = |target: f32| -> (f32, f32) {
        for win in pts.windows(2) {
            let (x0, y0, l0) = win[0];
            let (x1, y1, l1) = win[1];
            if target <= l1 || (l1 - total).abs() < 1e-4 {
                let span = (l1 - l0).max(1e-5);
                let t = ((target - l0) / span).clamp(0.0, 1.0);
                return (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
            }
        }
        let last = pts[pts.len() - 1];
        (last.0, last.1)
    };

    let mut seg = Vec::new();
    seg.push(sample_at(a));
    for &(x, y, l) in pts {
        if l > a && l < b {
            seg.push((x, y));
        }
    }
    seg.push(sample_at(b));
    seg
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TileGeom {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub cx: f32,
    pub cy: f32,
    pub is_left: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BeamLayout {
    pub stacked: bool,
    pub width: f32,
    pub height: f32,
    pub tile_radius: f32,
    pub hub_x: f32,
    pub hub_y: f32,
    pub hub_size: f32,
    pub hub_radius: f32,
    pub hub_cx: f32,
    pub hub_cy: f32,
    pub tiles: Vec<TileGeom>,
}

pub(crate) fn compute_layout(width: f32, left_count: usize, right_count: usize) -> BeamLayout {
    let stacked = width < NARROW_BP;
    let mut tiles = Vec::with_capacity(left_count + right_count);

    if !stacked {
        let tile_s = WIDE_TILE_SIZE;
        let hub_s = WIDE_HUB_SIZE;
        let col_h = |n: usize| -> f32 {
            if n == 0 {
                0.0
            } else {
                n as f32 * tile_s + (n - 1) as f32 * WIDE_GROUP_GAP
            }
        };
        let left_h = col_h(left_count);
        let right_h = col_h(right_count);
        let inner_h = left_h.max(right_h).max(hub_s);
        let height = inner_h + WIDE_PAD_Y * 2.0;

        let left_w = if left_count == 0 { 0.0 } else { tile_s };
        let right_w = if right_count == 0 { 0.0 } else { tile_s };
        let spacer = ((width - left_w - hub_s - right_w) * 0.5).max(WIDE_MIN_SPACER);
        let actual_w = left_w + spacer + hub_s + spacer + right_w;

        let hub_x = left_w + spacer;
        let hub_y = WIDE_PAD_Y + (inner_h - hub_s) * 0.5;

        let left_y0 = WIDE_PAD_Y + (inner_h - left_h) * 0.5;
        for i in 0..left_count {
            let y = left_y0 + i as f32 * (tile_s + WIDE_GROUP_GAP);
            tiles.push(TileGeom {
                x: 0.0,
                y,
                size: tile_s,
                cx: tile_s * 0.5,
                cy: y + tile_s * 0.5,
                is_left: true,
            });
        }

        let right_x = actual_w - tile_s;
        let right_y0 = WIDE_PAD_Y + (inner_h - right_h) * 0.5;
        for j in 0..right_count {
            let y = right_y0 + j as f32 * (tile_s + WIDE_GROUP_GAP);
            tiles.push(TileGeom {
                x: right_x,
                y,
                size: tile_s,
                cx: right_x + tile_s * 0.5,
                cy: y + tile_s * 0.5,
                is_left: false,
            });
        }

        BeamLayout {
            stacked: false,
            width: actual_w,
            height,
            tile_radius: WIDE_TILE_RADIUS,
            hub_x,
            hub_y,
            hub_size: hub_s,
            hub_radius: WIDE_HUB_RADIUS,
            hub_cx: hub_x + hub_s * 0.5,
            hub_cy: hub_y + hub_s * 0.5,
            tiles,
        }
    } else {
        let eff_w = width.max(NARROW_HUB_SIZE);
        let gap = (eff_w * 0.04).clamp(8.0, 34.0);
        let max_n = left_count.max(right_count).max(1);
        let tile_s = ((eff_w - (max_n - 1) as f32 * gap) / max_n as f32)
            .clamp(NARROW_TILE_MIN, NARROW_TILE_MAX);
        let tile_r = NARROW_TILE_RADIUS.min(tile_s * 0.34);
        let hub_s = NARROW_HUB_SIZE;

        let mut cur_y = 0.0f32;
        if left_count > 0 {
            let row_w = left_count as f32 * tile_s + (left_count - 1) as f32 * gap;
            let x0 = (eff_w - row_w) * 0.5;
            for i in 0..left_count {
                let x = x0 + i as f32 * (tile_s + gap);
                tiles.push(TileGeom {
                    x,
                    y: cur_y,
                    size: tile_s,
                    cx: x + tile_s * 0.5,
                    cy: cur_y + tile_s * 0.5,
                    is_left: true,
                });
            }
            cur_y += tile_s + NARROW_ROW_GAP;
        }

        let hub_x = (eff_w - hub_s) * 0.5;
        let hub_y = cur_y;
        cur_y += hub_s;

        if right_count > 0 {
            cur_y += NARROW_ROW_GAP;
            let row_w = right_count as f32 * tile_s + (right_count - 1) as f32 * gap;
            let x0 = (eff_w - row_w) * 0.5;
            for j in 0..right_count {
                let x = x0 + j as f32 * (tile_s + gap);
                tiles.push(TileGeom {
                    x,
                    y: cur_y,
                    size: tile_s,
                    cx: x + tile_s * 0.5,
                    cy: cur_y + tile_s * 0.5,
                    is_left: false,
                });
            }
            cur_y += tile_s;
        }

        BeamLayout {
            stacked: true,
            width: eff_w,
            height: cur_y + NARROW_PAD_BOTTOM,
            tile_radius: tile_r,
            hub_x,
            hub_y,
            hub_size: hub_s,
            hub_radius: NARROW_HUB_RADIUS,
            hub_cx: hub_x + hub_s * 0.5,
            hub_cy: hub_y + hub_s * 0.5,
            tiles,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ActivePulse {
    pub tool_idx: usize,
    pub progress: f32,
}

/// Computes active pulses in flight and whether a sync wave is currently active.
pub(crate) fn active_pulses(
    elapsed_ms: f32,
    left_count: usize,
    right_count: usize,
    paused: &BTreeSet<usize>,
) -> (Vec<ActivePulse>, bool) {
    let active_left: Vec<usize> = (0..left_count).filter(|i| !paused.contains(i)).collect();
    let active_right: Vec<usize> = (left_count..left_count + right_count)
        .filter(|i| !paused.contains(i))
        .collect();
    if (active_left.is_empty() && active_right.is_empty()) || elapsed_ms < INITIAL_DELAY_MS {
        return (Vec::new(), false);
    }

    let mut schedule: Vec<(usize, f32)> =
        Vec::with_capacity(active_left.len() + active_right.len());
    for (k, &idx) in active_left.iter().enumerate() {
        schedule.push((idx, k as f32 * STAGGER_MS));
    }
    let right_base = if active_left.is_empty() {
        0.0
    } else {
        (active_left.len() - 1) as f32 * STAGGER_MS + TRAVEL_MS * 0.6
    };
    for (m, &idx) in active_right.iter().enumerate() {
        schedule.push((idx, right_base + m as f32 * STAGGER_MS));
    }

    let wave_ms = schedule
        .iter()
        .map(|&(_, start)| start + TRAVEL_MS)
        .fold(0.0f32, f32::max);
    let cycle_ms = wave_ms + REST_MS;
    let cycle_t = (elapsed_ms - INITIAL_DELAY_MS).rem_euclid(cycle_ms);

    let mut pulses = Vec::new();
    for &(tool_idx, start_ms) in &schedule {
        if cycle_t >= start_ms && cycle_t <= start_ms + TRAVEL_MS {
            let u = ((cycle_t - start_ms) / TRAVEL_MS).clamp(0.0, 1.0);
            pulses.push(ActivePulse {
                tool_idx,
                progress: ease_in_out(u),
            });
        }
    }

    let syncing = !pulses.is_empty();
    (pulses, syncing)
}

/* ---------- Component state & RenderOnce ---------- */

struct BeamState {
    started: Instant,
    paused: BTreeSet<usize>,
    hovered: Option<usize>,
    focus_handles: Vec<FocusHandle>,
    root_width: Cell<Pixels>,
}

/// Hub-and-spoke integration diagram with curved Bezier beams, animated light
/// pulses, click-to-pause toggles, hover tooltips, and responsive stacked mode.
#[derive(IntoElement)]
pub struct IntegrationBeam {
    id: ElementId,
    left: Option<Vec<BeamTool>>,
    right: Option<Vec<BeamTool>>,
    center: BeamCenter,
    label: Option<SharedString>,
    width: Option<Pixels>,
    pin: Option<IntegrationBeamPin>,
}

impl IntegrationBeam {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            left: None,
            right: None,
            center: BeamCenter::default(),
            label: None,
            width: None,
            pin: None,
        }
    }

    pub fn left(mut self, tools: impl IntoIterator<Item = BeamTool>) -> Self {
        self.left = Some(tools.into_iter().collect());
        self
    }

    pub fn right(mut self, tools: impl IntoIterator<Item = BeamTool>) -> Self {
        self.right = Some(tools.into_iter().collect());
        self
    }

    pub fn center(mut self, center: BeamCenter) -> Self {
        self.center = center;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: IntegrationBeamPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_HIGHLIGHTED_BEAM: Cell<Option<usize>> = const { Cell::new(None) };
}

fn render_logo(
    logo: &BeamLogo,
    size_px: f32,
    dark: bool,
    grayscale: bool,
    fallback_fg: Hsla,
) -> AnyElement {
    if let Some(im) = beam_logo_image(logo, dark, grayscale) {
        img(im)
            .flex_none()
            .w(px(size_px))
            .h(px(size_px))
            .object_fit(ObjectFit::Contain)
            .into_any_element()
    } else if let BeamLogo::Initial(text) = logo {
        div()
            .flex_none()
            .w(px(size_px))
            .h(px(size_px))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(size_px * 0.62))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fallback_fg)
            .child(text.clone())
            .into_any_element()
    } else {
        div().w(px(size_px)).h(px(size_px)).into_any_element()
    }
}

fn stroke_polyline(
    pts: &[(f32, f32)],
    origin: gpui_kit::Point<Pixels>,
    width: f32,
    color: Hsla,
    window: &mut Window,
) {
    if pts.len() < 2 || color.a <= 1e-4 {
        return;
    }
    let mut pb = PathBuilder::stroke(px(width));
    pb.move_to(point(origin.x + px(pts[0].0), origin.y + px(pts[0].1)));
    for &(x, y) in &pts[1..] {
        pb.line_to(point(origin.x + px(x), origin.y + px(y)));
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

impl RenderOnce for IntegrationBeam {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();

        let (left_tools, right_tools) = resolve_tools(self.left, self.right);
        let left_count = left_tools.len();
        let right_count = right_tools.len();
        let total_count = left_count + right_count;

        let aria_label = self.label.unwrap_or_else(|| {
            SharedString::from(default_aria_label(
                self.center.name.as_ref(),
                &left_tools,
                &right_tools,
            ))
        });

        let all_tools: Vec<BeamTool> = left_tools.into_iter().chain(right_tools).collect();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                BeamState {
                    started: Instant::now(),
                    paused: BTreeSet::new(),
                    hovered: None,
                    focus_handles: Vec::new(),
                    root_width: Cell::new(px(0.)),
                }
            });

        let focus_handles: Vec<FocusHandle> = state.update(cx, |s, cx| {
            while s.focus_handles.len() < total_count {
                s.focus_handles.push(cx.focus_handle());
            }
            s.focus_handles[..total_count].to_vec()
        });

        let (started, state_paused, state_hovered, measured_w) = {
            let s = state.read(cx);
            (
                s.started,
                s.paused.clone(),
                s.hovered,
                s.root_width.get().as_f32(),
            )
        };

        let mut effective_paused = state_paused;
        if let Some(pin) = &self.pin {
            for &idx in &pin.paused {
                if idx < total_count {
                    effective_paused.insert(idx);
                }
            }
        }
        effective_paused.retain(|&idx| idx < total_count);

        let focused_idx = self
            .pin
            .as_ref()
            .and_then(|p| p.focused)
            .filter(|&i| i < total_count)
            .or_else(|| {
                if window.last_input_was_keyboard() {
                    focus_handles.iter().position(|fh| fh.is_focused(window))
                } else {
                    None
                }
            });

        let hovered_idx = self
            .pin
            .as_ref()
            .and_then(|p| p.hovered)
            .or(state_hovered)
            .filter(|&i| i < total_count);

        let active_tool = hovered_idx.or(focused_idx);

        #[cfg(test)]
        LAST_HIGHLIGHTED_BEAM.set(active_tool);

        let eff_w = self
            .width
            .map(|w| w.as_f32())
            .unwrap_or_else(|| if measured_w > 1.0 { measured_w } else { 600.0 });
        let layout = compute_layout(eff_w, left_count, right_count);

        let connected_count = total_count.saturating_sub(effective_paused.len());
        let frozen = self.pin.as_ref().and_then(|p| p.freeze);

        let (pulses, syncing) = if reduce_motion || connected_count == 0 {
            (Vec::new(), false)
        } else if let Some(at) = frozen {
            active_pulses(
                at.as_secs_f32() * 1000.0,
                left_count,
                right_count,
                &effective_paused,
            )
        } else {
            window.request_animation_frame();
            active_pulses(
                started.elapsed().as_secs_f32() * 1000.0,
                left_count,
                right_count,
                &effective_paused,
            )
        };

        let status_text = SharedString::from(status_label(connected_count, syncing));

        // --- 1. Curved beams & animated light pulses layer ---
        struct BeamDesc {
            curve: CubicBezier,
            paused: bool,
            highlighted: bool,
            dimmed: bool,
            pulse: Option<f32>,
        }

        let hub_pt = (layout.hub_cx, layout.hub_cy);
        let mut beams = Vec::with_capacity(total_count);
        for (idx, tg) in layout.tiles.iter().enumerate() {
            let tool_pt = (tg.cx, tg.cy);
            let (a, b) = if tg.is_left {
                (tool_pt, hub_pt)
            } else {
                (hub_pt, tool_pt)
            };
            let is_paused = effective_paused.contains(&idx);
            let is_hi = active_tool == Some(idx);
            let is_dim = active_tool.is_some() && !is_hi;
            let pulse = pulses
                .iter()
                .find(|p| p.tool_idx == idx)
                .map(|p| p.progress);
            beams.push(BeamDesc {
                curve: beam_curve(a, b, layout.stacked),
                paused: is_paused,
                highlighted: is_hi,
                dimmed: is_dim,
                pulse,
            });
        }

        let line_col = look.line;
        let line_hi_col = look.line_hi;
        let faint_col = look.faint;
        let pulse_col = look.pulse;
        let tip_col = look.tip_color;

        let beams_canvas = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                let origin = bounds.origin;

                for beam in &beams {
                    let poly = sample_cubic(beam.curve, 48);
                    let total_len = poly.last().map_or(0.0, |p| p.2);
                    let dim_mult = if beam.dimmed { DIM_OPACITY } else { 1.0 };

                    if beam.paused {
                        let base_a = if beam.highlighted {
                            1.0
                        } else {
                            PAUSED_BEAM_OPACITY
                        };
                        let col = faint_col.opacity(base_a * dim_mult);
                        let mut s = 0.0f32;
                        while s < total_len {
                            let seg = slice_polyline(&poly, s, (s + 2.0).min(total_len));
                            stroke_polyline(&seg, origin, BEAM_STROKE_W, col, window);
                            s += 7.0;
                        }
                    } else {
                        let base_col = if beam.highlighted {
                            line_hi_col
                        } else {
                            line_col
                        };
                        let raw: Vec<(f32, f32)> = poly.iter().map(|&(x, y, _)| (x, y)).collect();
                        stroke_polyline(
                            &raw,
                            origin,
                            BEAM_STROKE_W,
                            base_col.opacity(dim_mult),
                            window,
                        );

                        if let Some(progress) = beam.pulse {
                            let dash = (total_len * PULSE_LEN_RATIO).min(PULSE_MAX_DASH);
                            let head = progress * (total_len + dash);
                            let tail = head - dash;
                            let s0 = tail.max(0.0);
                            let s1 = head.min(total_len);
                            if s1 - s0 > 0.5 && dash > 1.0 {
                                const SUB_SEGS: usize = 10;
                                let step = (s1 - s0) / SUB_SEGS as f32;
                                for k in 0..SUB_SEGS {
                                    let a = s0 + k as f32 * step;
                                    let b = a + step;
                                    let mid_f = (((a + b) * 0.5 - tail) / dash).clamp(0.0, 1.0);
                                    let seg = slice_polyline(&poly, a, b);

                                    // Soft outer glow (6px at up to 0.45 opacity)
                                    let glow_env = if mid_f < 0.75 {
                                        mid_f / 0.75
                                    } else {
                                        1.0 - ((mid_f - 0.75) / 0.25) * 0.25
                                    };
                                    let glow_c =
                                        pulse_col.opacity(PULSE_GLOW_ALPHA * glow_env * dim_mult);
                                    stroke_polyline(&seg, origin, PULSE_GLOW_W, glow_c, window);

                                    // Crisp inner pulse: transparent tail -> pulse body -> pale tip
                                    let core_c = if mid_f < 0.65 {
                                        pulse_col.opacity((mid_f / 0.65) * dim_mult)
                                    } else {
                                        let u = (mid_f - 0.65) / 0.35;
                                        mix(pulse_col, tip_col, u).opacity(dim_mult)
                                    };
                                    stroke_polyline(&seg, origin, PULSE_CORE_W, core_c, window);
                                }
                            }
                        }
                    }
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        // --- 2. Tool tiles ---
        let mut tool_elements: Vec<AnyElement> = Vec::with_capacity(total_count);
        for (idx, (tool, tg)) in all_tools.iter().zip(layout.tiles.iter()).enumerate() {
            let is_paused = effective_paused.contains(&idx);
            let is_hov = hovered_idx == Some(idx);
            let is_foc = focused_idx == Some(idx);
            let tile_r = px(layout.tile_radius);
            let logo_sz = WIDE_LOGO_SIZE.min(tg.size * 0.52);

            let fill = if is_paused { look.tray } else { look.card };
            let mut tile_shadows: Vec<BoxShadow> = if is_paused {
                vec![BoxShadow {
                    color: look.tile_paused_ring,
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                    inset: false,
                }]
            } else if is_hov || is_foc {
                look.tile_hover_shadow.clone()
            } else {
                look.tile_shadow.clone()
            };
            if is_foc {
                tile_shadows.push(BoxShadow {
                    color: look.ring,
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(3.),
                    inset: false,
                });
                tile_shadows.push(BoxShadow {
                    color: look.accent,
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                    inset: false,
                });
            }

            let tile_bg = canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                    drop_shadows(bounds, tile_r, &tile_shadows, window);
                    paint_rounded(bounds, tile_r, fill, window);
                },
            )
            .absolute()
            .inset_0()
            .size_full();

            let fh = focus_handles[idx].clone();
            let fh_click = fh.clone();
            let st_hov = state.clone();
            let st_click = state.clone();
            let st_key = state.clone();

            let logo_el = div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .when(is_paused, |d| d.opacity(PAUSED_LOGO_OPACITY))
                .child(render_logo(
                    &tool.logo, logo_sz, look.dark, is_paused, look.ink,
                ));

            let tile_div = div()
                .id(ElementId::from((self.id.clone(), format!("tool-{idx}"))))
                .role(Role::Button)
                .aria_label(tool.name.clone())
                .track_focus(&fh)
                .test_support()
                .absolute()
                .left(px(tg.x))
                .top(px(tg.y))
                .w(px(tg.size))
                .h(px(tg.size))
                .rounded(tile_r)
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |over, _, cx| {
                    st_hov.update(cx, |s, cx| {
                        let next = if *over {
                            Some(idx)
                        } else if s.hovered == Some(idx) {
                            None
                        } else {
                            s.hovered
                        };
                        if s.hovered != next {
                            s.hovered = next;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    fh_click.focus(window, cx);
                    st_click.update(cx, |s, cx| {
                        if !s.paused.remove(&idx) {
                            s.paused.insert(idx);
                        }
                        cx.notify();
                    });
                })
                .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                    if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                        st_key.update(cx, |s, cx| {
                            if !s.paused.remove(&idx) {
                                s.paused.insert(idx);
                            }
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                })
                .child(tile_bg)
                .child(logo_el);

            tool_elements.push(tile_div.into_any_element());
        }

        // --- 3. Center hub ---
        let hub_r = px(layout.hub_radius);
        let hub_fill = look.hub;
        let hub_shadows = look.hub_shadow.clone();
        let hub_glow = look.glow;

        let hub_bg = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                if syncing {
                    let halo = BoxShadow {
                        color: hub_glow,
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(12.),
                        spread_radius: px(2.),
                        inset: false,
                    };
                    drop_shadows(bounds, hub_r, std::slice::from_ref(&halo), window);
                }
                drop_shadows(bounds, hub_r, &hub_shadows, window);
                paint_rounded(bounds, hub_r, hub_fill, window);

                // `inset 0 1px 0 rgba(255, 255, 255, 0.12)` top rim highlight
                let inset_x = hub_r * 0.55;
                let y = bounds.top() + px(0.5);
                let mut rim = PathBuilder::stroke(px(1.));
                rim.move_to(point(bounds.left() + inset_x, y));
                rim.line_to(point(bounds.right() - inset_x, y));
                if let Ok(path) = rim.build() {
                    window.paint_path(path, rgba(255, 255, 255, 0.12));
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        let center_mark: AnyElement = match &self.center.logo {
            Some(custom) => render_logo(custom, HUB_MARK_SIZE, look.dark, false, look.hub_mark),
            None => img(product_mark_image())
                .flex_none()
                .w(px(HUB_MARK_SIZE))
                .h(px(HUB_MARK_SIZE))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
        };

        let hub_el = div()
            .id(ElementId::from((self.id.clone(), "hub")))
            .aria_label(self.center.name.clone())
            .absolute()
            .left(px(layout.hub_x))
            .top(px(layout.hub_y))
            .w(px(layout.hub_size))
            .h(px(layout.hub_size))
            .rounded(hub_r)
            .flex()
            .items_center()
            .justify_center()
            .child(hub_bg)
            .child(center_mark);

        // --- 4. Status chip positioned centered under the hub ---
        let chip_fill = look.card;
        let chip_shadows = look.chip_shadow.clone();
        let chip_r = px(CHIP_HEIGHT * 0.5);
        let dot_col = if connected_count > 0 {
            look.accent
        } else {
            look.faint
        };

        let chip_bg = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                drop_shadows(bounds, chip_r, &chip_shadows, window);
                paint_rounded(bounds, chip_r, chip_fill, window);
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        let chip_el = div()
            .absolute()
            .left(px(layout.hub_cx - 120.0))
            .top(px(layout.hub_y + layout.hub_size + CHIP_OFFSET_Y))
            .w(px(240.0))
            .flex()
            .justify_center()
            .child(
                div()
                    .id(ElementId::from((self.id.clone(), "status")))
                    .role(Role::Status)
                    .aria_label(status_text.clone())
                    .test_support()
                    .relative()
                    .flex_none()
                    .h(px(CHIP_HEIGHT))
                    .pl(px(10.))
                    .pr(px(11.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(chip_bg)
                    .child(
                        div()
                            .flex_none()
                            .w(px(CHIP_DOT_SIZE))
                            .h(px(CHIP_DOT_SIZE))
                            .rounded_full()
                            .bg(dot_col),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.text)
                            .whitespace_nowrap()
                            .child(status_text),
                    ),
            );

        // --- 5. Hover / focus dark tooltip pill pointing toward the center ---
        let tip_el: Option<AnyElement> = active_tool.and_then(|idx| {
            let tool = all_tools.get(idx)?;
            let tg = layout.tiles.get(idx)?;
            let is_paused = effective_paused.contains(&idx);
            let tip_text = SharedString::from(if is_paused {
                format!("{} · Paused", tool.name)
            } else {
                tool.name.to_string()
            });

            let pill = div()
                .id(ElementId::from((self.id.clone(), "tooltip")))
                .role(Role::Tooltip)
                .aria_label(tip_text.clone())
                .test_support()
                .flex_none()
                .py(px(5.))
                .px(px(9.))
                .rounded(px(TIP_RADIUS))
                .bg(look.tooltip)
                .shadow(look.tip_shadow.clone())
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.tooltip_text)
                .whitespace_nowrap()
                .child(tip_text);

            let positioned = if !layout.stacked {
                if tg.is_left {
                    div()
                        .absolute()
                        .left(px(tg.x + tg.size + TIP_GAP))
                        .top(px(tg.cy - TIP_HEIGHT * 0.5))
                        .child(pill)
                } else {
                    div()
                        .absolute()
                        .right(px((layout.width - tg.x) + TIP_GAP))
                        .top(px(tg.cy - TIP_HEIGHT * 0.5))
                        .child(pill)
                }
            } else if tg.is_left {
                div()
                    .absolute()
                    .left(px(tg.cx - 100.0))
                    .top(px(tg.y + tg.size + TIP_GAP))
                    .w(px(200.0))
                    .flex()
                    .justify_center()
                    .child(pill)
            } else {
                div()
                    .absolute()
                    .left(px(tg.cx - 100.0))
                    .top(px(tg.y - TIP_GAP - TIP_HEIGHT))
                    .w(px(200.0))
                    .flex()
                    .justify_center()
                    .child(pill)
            };

            Some(positioned.into_any_element())
        });

        // --- Root assembly ---
        let st_measure = state.clone();
        let st_notify = state.clone();
        let explicit_w = self.width;

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(aria_label)
            .test_support()
            .relative()
            .font_family(theme.font_family)
            .h(px(layout.height));

        root = if let Some(w) = explicit_w {
            root.w(w)
        } else {
            root.w_full()
        };

        if explicit_w.is_none() {
            root = root.child(
                canvas(
                    move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                        let w = bounds.size.width;
                        let s = st_measure.read(cx);
                        if w > px(1.) && (s.root_width.get() - w).abs() > px(1.) {
                            s.root_width.set(w);
                            let st = st_notify.clone();
                            window.on_next_frame(move |_, cx| {
                                st.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
        }

        root = root
            .child(beams_canvas)
            .children(tool_elements)
            .child(hub_el)
            .child(chip_el);

        if let Some(tip) = tip_el {
            root = root.child(tip);
        }

        root
    }
}
