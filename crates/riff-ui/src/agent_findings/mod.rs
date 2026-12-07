//! riff-uiux `AgentFindings`: a swarm of agents checking something — one calm
//! row per agent with its progress and severity counts, and their findings
//! sliding into a short feed filterable by agent.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, ContentMask, Corners, CursorStyle, Edges, ElementId,
    Entity, FontWeight, Hsla, ImageSource, InteractiveElement as _, IntoElement, MouseButton,
    ObjectFit, ParentElement as _, PathBuilder, Pixels, RenderImage, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    TestSupportExt as _, Toggled, Window, canvas, div, font, img, linear_color_stop,
    linear_gradient, point, px, quad, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Fill, Join, Mask, Origin, Stroke, Style, Transform};

use crate::paint::{paint_circle, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{BREATHE_PERIOD_MS, Look, MAX_WIDTH, NARROW_BP, SHEEN_PERIOD_MS};

const CLAUDE_RAYS_PATH: &str = "M600 600L1083 515M600 600L1018 752M600 600L912 972M600 600L679 1048M600 600L431 1065M600 600L263 883M600 600L117 685M600 600L177 446M600 600L288 228M600 600L523 162M600 600L769 135M600 600L945 311";

const OPENAI_KNOT_PATH: &str = "M13.47 14.55L16.29 9.68A4.96 4.96 0 0 0 7.76 4.65M10.53 14.55L16.16 14.55A4.96 4.96 0 0 0 16.24 4.65M9.06 12.00L11.87 16.88A4.96 4.96 0 0 0 20.49 12.00M10.53 9.45L7.71 14.33A4.96 4.96 0 0 0 16.24 19.35M13.47 9.45L7.84 9.45A4.96 4.96 0 0 0 7.76 19.35M14.94 12.00L12.13 7.13A4.96 4.96 0 0 0 3.51 12.00";

const GEMINI_STAR_PATH: &str = "M12 1C12 7.075 16.925 12 23 12C16.925 12 12 16.925 12 23C12 16.925 7.075 12 1 12C7.075 12 12 7.075 12 1Z";

/// Execution status of one [`FindingAgent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentFindingsStatus {
    Running,
    Done,
    Failed,
}

/// Avatar rendered in the 26×26 circle of a [`FindingAgent`] row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentFindingsAvatar {
    Initials(SharedString),
    Claude,
    OpenAi,
    Gemini,
}

/// One checking agent row in [`AgentFindings`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub avatar: Option<AgentFindingsAvatar>,
    pub step: Option<SharedString>,
    pub done: u32,
    pub total: u32,
    pub status: Option<AgentFindingsStatus>,
}

impl FindingAgent {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        done: u32,
        total: u32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            avatar: None,
            step: None,
            done,
            total,
            status: None,
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn avatar(mut self, avatar: AgentFindingsAvatar) -> Self {
        self.avatar = Some(avatar);
        self
    }

    pub fn step(mut self, step: impl Into<SharedString>) -> Self {
        self.step = Some(step.into());
        self
    }

    pub fn status(mut self, status: AgentFindingsStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Completed checks clamped to `total`.
    pub fn clamped_done(&self) -> u32 {
        self.done.min(self.total)
    }

    /// Resolved status: explicit `status`, or `Done` when `done >= total` else `Running`.
    pub fn resolved_status(&self) -> AgentFindingsStatus {
        self.status.unwrap_or(if self.done >= self.total {
            AgentFindingsStatus::Done
        } else {
            AgentFindingsStatus::Running
        })
    }
}

/// Severity level of one [`Finding`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingSeverity {
    Critical,
    Warning,
    Note,
}

/// One finding entry in the [`AgentFindings`] feed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub id: SharedString,
    pub agent_id: SharedString,
    pub title: SharedString,
    pub severity: FindingSeverity,
    pub location: Option<SharedString>,
    /// Epoch milliseconds.
    pub at: i64,
}

impl Finding {
    pub fn new(
        id: impl Into<SharedString>,
        agent_id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        severity: FindingSeverity,
        at: i64,
    ) -> Self {
        Self {
            id: id.into(),
            agent_id: agent_id.into(),
            title: title.into(),
            severity,
            location: None,
            at,
        }
    }

    pub fn location(mut self, location: impl Into<SharedString>) -> Self {
        let loc = location.into();
        self.location = (!loc.is_empty()).then_some(loc);
        self
    }
}

pub type FindingOpenHandler = Rc<dyn Fn(&Finding, &mut Window, &mut App) + 'static>;

/// Deterministic state overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct AgentFindingsPin {
    pub selected_agent: Option<SharedString>,
    pub freeze: Option<Duration>,
}

/// Formats relative elapsed time between `at_ms` and `now_ms`:
/// `<5s` -> `"now"`, `<60s` -> `"{s}s"`, `<3600s` -> `"{m}m"`,
/// `<86400s` -> `"{h}h"`, else `"{d}d"`.
pub fn format_relative_time(at_ms: i64, now_ms: i64) -> String {
    let secs = (now_ms.saturating_sub(at_ms).max(0) / 1000) as u64;
    if secs < 5 {
        "now".to_owned()
    } else if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else if secs < 86_400 {
        format!("{}h", secs / 3600)
    } else {
        format!("{}d", secs / 86_400)
    }
}

pub(crate) fn format_cap_count(n: usize) -> String {
    if n > 999 {
        "999+".to_owned()
    } else {
        n.to_string()
    }
}

pub(crate) fn agent_initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(ch) = word.chars().find(|c| c.is_alphanumeric()) {
            for up in ch.to_uppercase() {
                out.push(up);
            }
        }
    }
    if out.is_empty() {
        name.chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default()
    } else {
        out
    }
}

pub(crate) fn visible_findings<'a>(
    findings: &'a [Finding],
    selected_agent: Option<&str>,
    rows: usize,
) -> Vec<&'a Finding> {
    let mut list: Vec<&'a Finding> = findings
        .iter()
        .filter(|f| selected_agent.is_none_or(|id| f.agent_id.as_ref() == id))
        .collect();
    list.sort_by_key(|f| Reverse(f.at));
    list.truncate(rows.max(1));
    list
}

fn current_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/* ---------- Rasterized brand avatars via swash::zeno ---------- */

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
        let size_px = 56u32;
        let scale = size_px as f32 / 1200.0;
        let mut st = Stroke::new(76.0);
        st.cap(Cap::Round).join(Join::Round);
        let mut mask = vec![0u8; (size_px * size_px) as usize];
        let cmds = crate::paint::parse_svg_path(CLAUDE_RAYS_PATH);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Stroke(st))
            .render_into(&mut mask, None);
        let rgb = [0xD9 as f32 / 255., 0x77 as f32 / 255., 0x57 as f32 / 255.];
        let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
        pm_to_image(&pm, size_px)
    })
    .clone()
}

fn raster_openai(dark: bool) -> Arc<RenderImage> {
    static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let slot = if dark { &DARK } else { &LIGHT };
    slot.get_or_init(|| {
        let size_px = 56u32;
        let scale = size_px as f32 / 24.0;
        let mut st = Stroke::new(1.65);
        st.cap(Cap::Round).join(Join::Round);
        let mut mask = vec![0u8; (size_px * size_px) as usize];
        let cmds = crate::paint::parse_svg_path(OPENAI_KNOT_PATH);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Stroke(st))
            .render_into(&mut mask, None);
        let rgb = if dark {
            [0.90, 0.90, 0.90]
        } else {
            [0.12, 0.12, 0.12]
        };
        let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
        pm_to_image(&pm, size_px)
    })
    .clone()
}

fn raster_gemini() -> Arc<RenderImage> {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    IMG.get_or_init(|| {
        let size_px = 56u32;
        let scale = size_px as f32 / 24.0;
        let mut mask = vec![0u8; (size_px * size_px) as usize];
        let cmds = crate::paint::parse_svg_path(GEMINI_STAR_PATH);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        let c0 = [0x1C as f32 / 255., 0x7D as f32 / 255., 1.0];
        let c1 = [0x1C as f32 / 255., 0x69 as f32 / 255., 1.0];
        let c2 = [0xB0 as f32 / 255., 0x4D as f32 / 255., 1.0];
        let w = size_px as usize;
        let denom = (2.0 * size_px as f32).max(1.0);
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
        pm_to_image(&pm, size_px)
    })
    .clone()
}

pub(crate) fn brand_avatar_image(
    avatar: &AgentFindingsAvatar,
    dark: bool,
) -> Option<Arc<RenderImage>> {
    match avatar {
        AgentFindingsAvatar::Claude => Some(raster_claude()),
        AgentFindingsAvatar::OpenAi => Some(raster_openai(dark)),
        AgentFindingsAvatar::Gemini => Some(raster_gemini()),
        AgentFindingsAvatar::Initials(_) => None,
    }
}

/* ---------- Vector glyphs ---------- */

fn sparkle_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div().flex_none().size(px(14.)).child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let s = b.size.width.as_f32() / 14.0;
                        let p =
                            |x: f32, y: f32| point(b.origin.x + px(x * s), b.origin.y + px(y * s));
                        let mut pb = PathBuilder::fill();
                        pb.move_to(p(6.4, 1.0));
                        pb.cubic_bezier_to(p(11.8, 6.4), p(6.4, 4.0), p(8.8, 6.4));
                        pb.cubic_bezier_to(p(6.4, 11.8), p(8.8, 6.4), p(6.4, 8.8));
                        pb.cubic_bezier_to(p(1.0, 6.4), p(6.4, 8.8), p(4.0, 6.4));
                        pb.cubic_bezier_to(p(6.4, 1.0), p(4.0, 6.4), p(6.4, 4.0));
                        pb.close();
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, color);
                        }
                        let dot_col = Hsla {
                            a: color.a * 0.55,
                            ..color
                        };
                        paint_circle(p(11.6, 11.4), px(1.2 * s), dot_col, window);
                    },
                )
                .size_full(),
            ),
        )
        .into_any_element()
}

fn severity_mark(severity: FindingSeverity, color: Hsla) -> AnyElement {
    let alphas: [f32; 4] = match severity {
        FindingSeverity::Critical => [1.0, 1.0, 1.0, 0.6],
        FindingSeverity::Warning => [1.0, 0.6, 0.6, 0.3],
        FindingSeverity::Note => [0.6, 0.3, 0.3, 0.3],
    };
    div()
        .flex_none()
        .size(px(10.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 10.0;
                    let sy = b.size.height / 10.0;
                    let cells = [(0.0f32, 0.0f32), (5.5, 0.0), (0.0, 5.5), (5.5, 5.5)];
                    for ((x, y), alpha) in cells.into_iter().zip(alphas) {
                        let rect = Bounds::new(
                            point(b.origin.x + sx * x, b.origin.y + sy * y),
                            size(sx * 4.5, sy * 4.5),
                        );
                        let col = Hsla {
                            a: color.a * alpha,
                            ..color
                        };
                        paint_rounded(rect, sx * 1.0, col, window);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn close_x_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(10.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let s = b.size.width.as_f32() / 10.0;
                    let p = |x: f32, y: f32| point(b.origin.x + px(x * s), b.origin.y + px(y * s));
                    let mut pb = PathBuilder::stroke(px(1.3 * s));
                    pb.move_to(p(2.4, 2.4));
                    pb.line_to(p(7.6, 7.6));
                    pb.move_to(p(7.6, 2.4));
                    pb.line_to(p(2.4, 7.6));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/* ---------- Component state & RenderOnce ---------- */

struct FindingsState {
    selected_agent: Option<SharedString>,
    hovered_agent: Option<SharedString>,
    measured_width: Cell<Pixels>,
    started: Instant,
}

/// Verification swarm card showing per-agent check progress and a filterable
/// feed of latest findings.
#[derive(IntoElement)]
pub struct AgentFindings {
    id: ElementId,
    agents: Vec<FindingAgent>,
    findings: Vec<Finding>,
    title: SharedString,
    rows: usize,
    now: Option<i64>,
    on_open: Option<FindingOpenHandler>,
    width: Option<Pixels>,
    pin: Option<AgentFindingsPin>,
}

impl AgentFindings {
    pub fn new(
        id: impl Into<ElementId>,
        agents: impl IntoIterator<Item = FindingAgent>,
        findings: impl IntoIterator<Item = Finding>,
    ) -> Self {
        Self {
            id: id.into(),
            agents: agents.into_iter().collect(),
            findings: findings.into_iter().collect(),
            title: "Verification".into(),
            rows: 4,
            now: None,
            on_open: None,
            width: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    pub fn now(mut self, epoch_ms: i64) -> Self {
        self.now = Some(epoch_ms);
        self
    }

    pub fn on_open(mut self, handler: impl Fn(&Finding, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentFindingsPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for AgentFindings {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let init_w = self.width.unwrap_or(MAX_WIDTH);

        let state: Entity<FindingsState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                FindingsState {
                    selected_agent: None,
                    hovered_agent: None,
                    measured_width: Cell::new(init_w),
                    started: Instant::now(),
                }
            });

        let (state_selected, hovered_agent, measured_w, started) = {
            let s = state.read(cx);
            (
                s.selected_agent.clone(),
                s.hovered_agent.clone(),
                s.measured_width.get(),
                s.started,
            )
        };

        let raw_selected = pin
            .as_ref()
            .and_then(|p| p.selected_agent.clone())
            .or(state_selected);
        let selected_agent_ref = raw_selected
            .as_ref()
            .and_then(|sid| self.agents.iter().find(|a| &a.id == sid));
        let selected_id = selected_agent_ref.map(|a| a.id.clone());

        let width_now = self.width.unwrap_or(measured_w);
        let narrow = width_now <= NARROW_BP;
        let now_ms = self.now.unwrap_or_else(current_epoch_ms);

        let any_running = self
            .agents
            .iter()
            .any(|a| a.resolved_status() == AgentFindingsStatus::Running);

        let anim_ms = if let Some(dur) = frozen {
            dur.as_secs_f32() * 1000.0
        } else if reduce_motion {
            0.0
        } else {
            if any_running {
                let st_raf = state.clone();
                window.on_next_frame(move |_, cx| {
                    st_raf.update(cx, |_, cx| cx.notify());
                });
            }
            started.elapsed().as_secs_f32() * 1000.0
        };
        let animate_running = !reduce_motion && frozen.is_none();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Aggregate check counts and severity counts
        let total_checks: u64 = self.agents.iter().map(|a| u64::from(a.total)).sum();
        let done_checks: u64 = self
            .agents
            .iter()
            .map(|a| u64::from(a.clamped_done()))
            .sum();

        let mut total_crit = 0usize;
        let mut total_warn = 0usize;
        let mut per_agent_counts: HashMap<&str, (usize, usize)> =
            HashMap::with_capacity(self.agents.len());
        for f in &self.findings {
            let entry = per_agent_counts
                .entry(f.agent_id.as_ref())
                .or_insert((0, 0));
            match f.severity {
                FindingSeverity::Critical => {
                    total_crit += 1;
                    entry.0 += 1;
                }
                FindingSeverity::Warning => {
                    total_warn += 1;
                    entry.1 += 1;
                }
                FindingSeverity::Note => {}
            }
        }
        let agent_names: HashMap<&str, &str> = self
            .agents
            .iter()
            .map(|a| (a.id.as_ref(), a.name.as_ref()))
            .collect();

        // Top bar `.ui-af__bar`
        let crit_total_el = {
            let zero = total_crit == 0;
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .whitespace_nowrap()
                .text_color(if zero { look.faint } else { look.text })
                .child(div().flex_none().size(px(6.)).rounded_full().bg(if zero {
                    look.faint
                } else {
                    look.crit
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if zero { look.faint } else { look.ink })
                                .child(format_cap_count(total_crit)),
                        )
                        .child(" critical"),
                )
        };

        let warn_total_el = {
            let zero = total_warn == 0;
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .whitespace_nowrap()
                .text_color(if zero { look.faint } else { look.text })
                .child(div().flex_none().size(px(6.)).rounded_full().bg(if zero {
                    look.faint
                } else {
                    look.warn
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if zero { look.faint } else { look.ink })
                                .child(format_cap_count(total_warn)),
                        )
                        .child(if total_warn == 1 {
                            " warning"
                        } else {
                            " warnings"
                        }),
                )
        };

        let bar = div()
            .w_full()
            .pt(px(10.))
            .pr(px(12.))
            .pb(px(12.))
            .pl(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(sparkle_icon(look.spark))
            .child(
                div()
                    .when(narrow, |d| d.flex_1())
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(20.))
                    .text_color(look.strong)
                    .child(self.title.clone()),
            )
            .when(!narrow, |d| {
                let progress_text = if total_checks > 0 {
                    format!(
                        "{done_checks} of {total_checks} check{}",
                        if total_checks == 1 { "" } else { "s" }
                    )
                } else {
                    String::new()
                };
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .child(progress_text),
                )
            })
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .font(tnum_font.clone())
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .child(crit_total_el)
                    .child(warn_total_el),
            );

        // Agents card `.ui-af__card`
        let agents_card_inner: AnyElement = if self.agents.is_empty() {
            div()
                .w_full()
                .h(px(48.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(look.muted)
                .child("No agents yet")
                .into_any_element()
        } else {
            let mut rows = Vec::with_capacity(self.agents.len());
            for agent in &self.agents {
                let status = agent.resolved_status();
                let done = agent.clamped_done();
                let total = agent.total;
                let (agent_crit, agent_warn) = per_agent_counts
                    .get(agent.id.as_ref())
                    .copied()
                    .unwrap_or((0, 0));

                let is_selected = selected_id.as_ref() == Some(&agent.id);
                let is_dimmed = selected_id.is_some() && !is_selected;
                let is_hovered = hovered_agent.as_ref() == Some(&agent.id);
                let row_opacity = if is_dimmed {
                    if is_hovered { 0.8 } else { 0.5 }
                } else {
                    1.0
                };
                let row_bg = if is_selected {
                    look.select
                } else if is_hovered {
                    look.hover
                } else {
                    Hsla::transparent_black()
                };

                // 26×26 avatar
                let avatar_el: AnyElement = match &agent.avatar {
                    Some(av) if brand_avatar_image(av, look.dark).is_some() => {
                        let im = brand_avatar_image(av, look.dark).expect("checked Some");
                        div()
                            .flex_none()
                            .size(px(26.))
                            .rounded_full()
                            .bg(look.card)
                            .shadow(look.card_shadow.clone())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                img(ImageSource::Render(im))
                                    .flex_none()
                                    .size(px(14.))
                                    .object_fit(ObjectFit::Contain),
                            )
                            .into_any_element()
                    }
                    other => {
                        let initials: SharedString = match other {
                            Some(AgentFindingsAvatar::Initials(s)) => s.clone(),
                            _ => agent_initials(agent.name.as_ref()).into(),
                        };
                        div()
                            .flex_none()
                            .size(px(26.))
                            .rounded_full()
                            .bg(look.fill)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(12.))
                            .text_color(look.text)
                            .child(initials)
                            .into_any_element()
                    }
                };

                let step_text: SharedString = match status {
                    AgentFindingsStatus::Done => "All checks done".into(),
                    AgentFindingsStatus::Failed => "Stopped".into(),
                    AgentFindingsStatus::Running => agent.step.clone().unwrap_or_default(),
                };

                let who_col = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(19.))
                            .text_color(look.ink)
                            .child(agent.name.clone()),
                    )
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.5))
                            .line_height(px(17.))
                            .text_color(look.muted)
                            .child(step_text),
                    );

                // Progress bar
                let fill_frac: f32 = if total == 0 {
                    if status == AgentFindingsStatus::Done {
                        1.0
                    } else {
                        0.0
                    }
                } else {
                    (done as f32 / total as f32).clamp(0.0, 1.0)
                };
                let (fill_bg, fill_edge) = match status {
                    AgentFindingsStatus::Running => (look.run_bg, look.run_edge),
                    AgentFindingsStatus::Done => (look.done_bg, look.done_edge),
                    AgentFindingsStatus::Failed => (look.fail_bg, look.fail_edge),
                };
                let is_running = status == AgentFindingsStatus::Running;
                let sheen_col = look.sheen;

                let bar_track = div()
                    .flex_none()
                    .w(if narrow { px(64.) } else { px(128.) })
                    .h(px(8.))
                    .rounded(px(4.))
                    .bg(look.fill)
                    .overflow_hidden()
                    .relative()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                                if fill_frac <= 0.0 {
                                    return;
                                }
                                let fill_w = (bounds.size.width * fill_frac)
                                    .max(px(4.))
                                    .min(bounds.size.width);
                                let fill_b =
                                    Bounds::new(bounds.origin, size(fill_w, bounds.size.height));
                                window.paint_quad(quad(
                                    fill_b,
                                    Corners::all(px(4.)),
                                    fill_bg,
                                    Edges::all(px(0.5)),
                                    fill_edge,
                                    BorderStyle::Solid,
                                ));
                                if is_running {
                                    let mask = ContentMask { bounds: fill_b };
                                    window.with_content_mask(Some(mask), |window| {
                                        if animate_running || anim_ms > 0.0 {
                                            let t = (anim_ms % SHEEN_PERIOD_MS) / SHEEN_PERIOD_MS;
                                            let band_w = (fill_w * 0.45).max(px(22.));
                                            let start_x = fill_b.left() - band_w
                                                + (fill_w + band_w * 2.0) * t;
                                            let half = band_w * 0.5;
                                            let left_b = Bounds::new(
                                                point(start_x, fill_b.top()),
                                                size(half, fill_b.size.height),
                                            );
                                            let right_b = Bounds::new(
                                                point(start_x + half, fill_b.top()),
                                                size(half, fill_b.size.height),
                                            );
                                            window.paint_quad(quad(
                                                left_b,
                                                Corners::default(),
                                                linear_gradient(
                                                    90.,
                                                    linear_color_stop(
                                                        Hsla::transparent_black(),
                                                        0.,
                                                    ),
                                                    linear_color_stop(sheen_col, 1.),
                                                ),
                                                Edges::all(px(0.)),
                                                Hsla::transparent_black(),
                                                BorderStyle::Solid,
                                            ));
                                            window.paint_quad(quad(
                                                right_b,
                                                Corners::default(),
                                                linear_gradient(
                                                    90.,
                                                    linear_color_stop(sheen_col, 0.),
                                                    linear_color_stop(
                                                        Hsla::transparent_black(),
                                                        1.,
                                                    ),
                                                ),
                                                Edges::all(px(0.)),
                                                Hsla::transparent_black(),
                                                BorderStyle::Solid,
                                            ));
                                        }

                                        let gp = (anim_ms % (BREATHE_PERIOD_MS * 2.0))
                                            / BREATHE_PERIOD_MS;
                                        let tri = if gp <= 1.0 { gp } else { 2.0 - gp };
                                        let glow_alpha = if animate_running || anim_ms > 0.0 {
                                            0.30 + 0.50 * tri
                                        } else {
                                            0.35
                                        };
                                        let glow_w = px(18.).min(fill_w);
                                        let glow_b = Bounds::new(
                                            point(fill_b.right() - glow_w, fill_b.top()),
                                            size(glow_w, fill_b.size.height),
                                        );
                                        let glow_col = Hsla {
                                            a: fill_edge.a * glow_alpha,
                                            ..fill_edge
                                        };
                                        window.paint_quad(quad(
                                            glow_b,
                                            Corners::default(),
                                            linear_gradient(
                                                90.,
                                                linear_color_stop(Hsla::transparent_black(), 0.),
                                                linear_color_stop(glow_col, 1.),
                                            ),
                                            Edges::all(px(0.)),
                                            Hsla::transparent_black(),
                                            BorderStyle::Solid,
                                        ));
                                    });
                                }
                            },
                        )
                        .size_full(),
                    );

                let crit_badge = {
                    let zero = agent_crit == 0;
                    div()
                        .min_w(px(26.))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(4.))
                        .when(zero, |d| d.opacity(0.28))
                        .child(severity_mark(
                            FindingSeverity::Critical,
                            if zero { look.faint } else { look.crit },
                        ))
                        .child(
                            div()
                                .font_weight(if zero {
                                    FontWeight::NORMAL
                                } else {
                                    FontWeight::SEMIBOLD
                                })
                                .text_color(if zero { look.muted } else { look.ink })
                                .whitespace_nowrap()
                                .child(format_cap_count(agent_crit)),
                        )
                };

                let warn_badge = {
                    let zero = agent_warn == 0;
                    div()
                        .min_w(px(26.))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(4.))
                        .when(zero, |d| d.opacity(0.28))
                        .child(severity_mark(
                            FindingSeverity::Warning,
                            if zero { look.faint } else { look.warn },
                        ))
                        .child(
                            div()
                                .font_weight(if zero {
                                    FontWeight::NORMAL
                                } else {
                                    FontWeight::SEMIBOLD
                                })
                                .text_color(if zero { look.muted } else { look.ink })
                                .whitespace_nowrap()
                                .child(format_cap_count(agent_warn)),
                        )
                };

                let st_hov = state.clone();
                let st_click = state.clone();
                let aid_hov = agent.id.clone();
                let aid_click = agent.id.clone();

                rows.push(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("agent-{}", agent.id),
                        )))
                        .role(Role::Button)
                        .aria_label(format!("Filter by {}", agent.name))
                        .aria_toggled(if is_selected {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .w_full()
                        .h(px(52.))
                        .px(px(10.))
                        .rounded(px(12.))
                        .bg(row_bg)
                        .opacity(row_opacity)
                        .flex()
                        .items_center()
                        .gap(if narrow { px(10.) } else { px(12.) })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |over, _, cx| {
                            st_hov.update(cx, |s, cx| {
                                let next = if *over {
                                    Some(aid_hov.clone())
                                } else if s.hovered_agent.as_ref() == Some(&aid_hov) {
                                    None
                                } else {
                                    s.hovered_agent.clone()
                                };
                                if s.hovered_agent != next {
                                    s.hovered_agent = next;
                                    cx.notify();
                                }
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_click.update(cx, |s, cx| {
                                if s.selected_agent.as_ref() == Some(&aid_click) {
                                    s.selected_agent = None;
                                } else {
                                    s.selected_agent = Some(aid_click.clone());
                                }
                                cx.notify();
                            });
                        })
                        .child(avatar_el)
                        .child(who_col)
                        .child(bar_track)
                        .when(!narrow, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .min_w(px(40.))
                                    .flex()
                                    .justify_end()
                                    .font(tnum_font.clone())
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(look.muted)
                                    .whitespace_nowrap()
                                    .child(format!("{done}/{total}")),
                            )
                        })
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(10.))
                                .font(tnum_font.clone())
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .child(crit_badge)
                                .child(warn_badge),
                        )
                        .test_support()
                        .into_any_element(),
                );
            }

            div()
                .w_full()
                .flex()
                .flex_col()
                .children(rows)
                .into_any_element()
        };

        let agents_card = div()
            .w_full()
            .p(px(6.))
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .child(agents_card_inner);

        // Feed header `.ui-af__feed-head`
        let filter_chip = selected_agent_ref.map(|agent| {
            let st_clear = state.clone();
            div()
                .id(ElementId::from((self.id.clone(), "clear-filter")))
                .role(Role::Button)
                .aria_label(format!("Clear filter: {}", agent.name))
                .h(px(22.))
                .pl(px(9.))
                .pr(px(6.))
                .rounded_full()
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .items_center()
                .gap(px(4.))
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    st_clear.update(cx, |s, cx| {
                        s.selected_agent = None;
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(16.))
                        .text_color(look.ink)
                        .whitespace_nowrap()
                        .child(agent.name.clone()),
                )
                .child(close_x_icon(look.muted))
                .test_support()
        });

        let feed_head = div()
            .w_full()
            .h(px(40.))
            .pt(px(4.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(18.))
                    .text_color(look.text)
                    .child("Latest findings"),
            )
            .when_some(filter_chip, |d, chip| d.child(chip));

        // Feed card `.ui-af__card`
        let shown = visible_findings(&self.findings, selected_id.as_deref(), self.rows);
        let feed_card_inner: AnyElement = if shown.is_empty() {
            div()
                .w_full()
                .h(px(40.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(look.muted)
                .child("Nothing found yet")
                .into_any_element()
        } else {
            let mut frows = Vec::with_capacity(shown.len());
            for finding in shown {
                let sev_color = match finding.severity {
                    FindingSeverity::Critical => look.crit,
                    FindingSeverity::Warning => look.warn,
                    FindingSeverity::Note => look.note,
                };
                let agent_label: SharedString = agent_names
                    .get(finding.agent_id.as_ref())
                    .map(|n| SharedString::from((*n).to_owned()))
                    .unwrap_or_else(|| finding.agent_id.clone());
                let row_hover = look.hover;
                let clickable = self.on_open.is_some();

                let mut row = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("finding-{}", finding.id),
                    )))
                    .role(if clickable {
                        Role::Button
                    } else {
                        Role::ListItem
                    })
                    .aria_label(finding.title.clone())
                    .w_full()
                    .h(px(40.))
                    .px(px(10.))
                    .rounded(px(12.))
                    .hover(move |s| s.bg(row_hover))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(severity_mark(finding.severity, sev_color))
                    .child(
                        div()
                            .when(narrow, |d| d.flex_1())
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .text_color(look.ink)
                            .child(finding.title.clone()),
                    )
                    .when(!narrow, |d| {
                        d.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .child(div().flex_none().whitespace_nowrap().child(agent_label))
                                .when_some(finding.location.clone(), |d, loc| {
                                    d.child(div().flex_none().text_color(look.faint).child("·"))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .font_family(theme.font_mono.clone())
                                                .text_size(px(11.5))
                                                .line_height(px(16.))
                                                .text_color(look.muted)
                                                .child(loc),
                                        )
                                }),
                        )
                    })
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(28.))
                            .flex()
                            .justify_end()
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.faint)
                            .whitespace_nowrap()
                            .child(format_relative_time(finding.at, now_ms)),
                    )
                    .test_support();

                if let Some(cb) = self.on_open.clone() {
                    let finding_cb = finding.clone();
                    row = row
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            cb(&finding_cb, window, cx);
                        });
                }

                frows.push(row.into_any_element());
            }

            div()
                .w_full()
                .flex()
                .flex_col()
                .children(frows)
                .into_any_element()
        };

        let feed_card = div()
            .w_full()
            .p(px(6.))
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .child(feed_card_inner);

        let st_measure = state;
        let explicit_width = self.width.is_some();

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.text)
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b: Bounds<Pixels>, window, cx| {
                            if b.size.width > px(0.) {
                                let s = st_measure.read(cx);
                                if (s.measured_width.get() - b.size.width).abs() > px(1.) {
                                    s.measured_width.set(b.size.width);
                                    if !explicit_width {
                                        let st_resize = st_measure.clone();
                                        window.on_next_frame(move |_, cx| {
                                            st_resize.update(cx, |_, cx| cx.notify());
                                        });
                                    }
                                }
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(bar)
            .child(agents_card)
            .child(feed_head)
            .child(feed_card)
            .test_support()
    }
}
