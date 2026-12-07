//! riff-uiux `ReactionBar`: like, comment, repost, and share in one pill —
//! icons pop and fill on toggle while compact counts glide smoothly.

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, TextRun, Window, canvas, div, font, point, prelude::FluentBuilder as _,
    px,
};

use crate::paint::{format_grouped, tabular_figures};
use crate::theme::RiffTheme;
use crate::tooltip::Tooltip;
use style::{BTN_HEIGHT, BTN_MIN_WIDTH, ICON_SIZE, Look, PILL_RADIUS};

const POP_DURATION_MS: f32 = 320.0;

/// Action key in [`ReactionBar`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReactionKey {
    Like,
    Comment,
    Repost,
    Share,
}

impl ReactionKey {
    pub const ALL: [Self; 4] = [Self::Like, Self::Comment, Self::Repost, Self::Share];

    fn labels(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Like => ("Like", "like", "likes"),
            Self::Comment => ("Comment", "comment", "comments"),
            Self::Repost => ("Repost", "repost", "reposts"),
            Self::Share => ("Share", "share", "shares"),
        }
    }

    fn slug(self) -> &'static str {
        match self {
            Self::Like => "like",
            Self::Comment => "comment",
            Self::Repost => "repost",
            Self::Share => "share",
        }
    }
}

/// Count and active toggle state for one reaction action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReactionState {
    pub count: u64,
    pub active: bool,
}

impl ReactionState {
    pub fn new(count: u64) -> Self {
        Self {
            count,
            active: false,
        }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
}

/// Formats compact counts matching `short(n)` in `reaction-bar.tsx`:
/// `1234 -> "1.2K"`, `10_000 -> "10K"`, `999_950 -> "1M"`.
pub fn format_short_count(n: u64) -> String {
    if n < 1_000 {
        return n.to_string();
    }
    if n < 10_000 {
        let tenths = (n + 50) / 100; // round to nearest 0.1K
        if tenths >= 100 {
            return "10K".to_owned();
        }
        let whole = tenths / 10;
        let frac = tenths % 10;
        return if frac == 0 {
            format!("{whole}K")
        } else {
            format!("{whole}.{frac}K")
        };
    }
    if n < 1_000_000 {
        let thousands = (n + 500) / 1_000;
        if thousands >= 1_000 {
            return "1M".to_owned();
        }
        return format!("{thousands}K");
    }
    if n < 1_000_000_000 {
        let tenths = (n + 50_000) / 100_000;
        if tenths >= 10_000 {
            return "1B".to_owned();
        }
        if tenths >= 100 {
            // >= 10M: Intl compact maxFractionDigits=1 still allows 1 decimal on M unless >=1000M,
            // wait: Intl compact with maxFractionDigits:1 formats 12_300_000 as "12.3M"
            let whole = tenths / 10;
            let frac = tenths % 10;
            return if frac == 0 {
                format!("{whole}M")
            } else {
                format!("{whole}.{frac}M")
            };
        }
        let whole = tenths / 10;
        let frac = tenths % 10;
        return if frac == 0 {
            format!("{whole}M")
        } else {
            format!("{whole}.{frac}M")
        };
    }
    let tenths = (n + 50_000_000) / 100_000_000;
    let whole = tenths / 10;
    let frac = tenths % 10;
    if frac == 0 {
        format!("{whole}B")
    } else {
        format!("{whole}.{frac}B")
    }
}

pub type ReactHandler = Rc<dyn Fn(ReactionKey, ReactionState, &mut Window, &mut App) + 'static>;

struct BarState {
    entries: HashMap<ReactionKey, ReactionState>,
    popped_at: HashMap<ReactionKey, Instant>,
    hovered: Option<ReactionKey>,
}

impl BarState {
    fn new(initial: &HashMap<ReactionKey, ReactionState>) -> Self {
        let mut entries = HashMap::new();
        for key in ReactionKey::ALL {
            entries.insert(key, initial.get(&key).copied().unwrap_or_default());
        }
        Self {
            entries,
            popped_at: HashMap::new(),
            hovered: None,
        }
    }

    fn toggle(&mut self, key: ReactionKey, cx: &mut Context<Self>) -> ReactionState {
        let cur = self.entries.get(&key).copied().unwrap_or_default();
        let next = ReactionState {
            active: !cur.active,
            count: if cur.active {
                cur.count.saturating_sub(1)
            } else {
                cur.count.saturating_add(1)
            },
        };
        self.entries.insert(key, next);
        self.popped_at.insert(key, Instant::now());
        cx.notify();
        next
    }
}

/// Pill bar of social reaction buttons (Like, Comment, Repost, Share) with
/// animated icon pop/fill and compact counts.
#[derive(IntoElement)]
pub struct ReactionBar {
    id: ElementId,
    reactions: HashMap<ReactionKey, ReactionState>,
    actions: Vec<ReactionKey>,
    on_react: Option<ReactHandler>,
    pin_hover: Option<ReactionKey>,
    reduce_motion: bool,
}

impl ReactionBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            reactions: HashMap::new(),
            actions: ReactionKey::ALL.to_vec(),
            on_react: None,
            pin_hover: None,
            reduce_motion: false,
        }
    }

    pub fn reaction(mut self, key: ReactionKey, state: ReactionState) -> Self {
        self.reactions.insert(key, state);
        self
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = ReactionKey>) -> Self {
        let mut dedup = Vec::new();
        for k in actions {
            if !dedup.contains(&k) {
                dedup.push(k);
            }
        }
        self.actions = dedup;
        self
    }

    pub fn on_react(
        mut self,
        handler: impl Fn(ReactionKey, ReactionState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_react = Some(Rc::new(handler));
        self
    }

    pub fn pin_hover(mut self, key: ReactionKey) -> Self {
        self.pin_hover = Some(key);
        self
    }

    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }
}

impl RenderOnce for ReactionBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.actions.is_empty() {
            return div().into_any_element();
        }
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let initial = self.reactions.clone();

        let state: Entity<BarState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                BarState::new(&initial)
            });

        let snap = state.read(cx);
        let entries = snap.entries.clone();
        let popped_at = snap.popped_at.clone();
        let hovered = self.pin_hover.or(snap.hovered);

        let mut any_anim = false;
        let mut scales = HashMap::new();
        for &key in &self.actions {
            let scale = if self.reduce_motion {
                1.0
            } else if let Some(t0) = popped_at.get(&key) {
                let ms = t0.elapsed().as_secs_f32() * 1000.0;
                if ms < POP_DURATION_MS {
                    any_anim = true;
                    pop_scale(ms / POP_DURATION_MS)
                } else {
                    1.0
                }
            } else {
                1.0
            };
            scales.insert(key, scale);
        }
        if any_anim {
            window.request_animation_frame();
        }

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.weight = FontWeight::MEDIUM;
        tnum_font.features = tabular_figures();

        let mut bar = div()
            .id(self.id.clone())
            .role(Role::Group)
            .aria_label("Reactions")
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .py(px(4.))
            .px(px(10.))
            .rounded(PILL_RADIUS)
            .bg(look.surface)
            .shadow(look.shadow.clone())
            .font_family(theme.font_family);

        for &key in &self.actions {
            let entry = entries.get(&key).copied().unwrap_or_default();
            let (verb, singular, plural) = key.labels();
            let is_hov = hovered == Some(key);
            let tone = match key {
                ReactionKey::Like => look.like,
                ReactionKey::Comment => look.comment,
                ReactionKey::Repost => look.repost,
                ReactionKey::Share => look.share,
            };
            let fg = if entry.active { tone } else { look.ink };
            let scale = scales.get(&key).copied().unwrap_or(1.0);
            let count_text = if entry.count > 0 {
                format_short_count(entry.count)
            } else {
                String::new()
            };
            let aria_label: SharedString = if entry.count > 0 {
                let noun = if entry.count == 1 { singular } else { plural };
                format!("{verb}, {} {noun}", format_grouped(entry.count)).into()
            } else {
                verb.into()
            };

            let st_hov = state.clone();
            let st_click = state.clone();
            let on_react = self.on_react.clone();

            let count_w = if !count_text.is_empty() {
                let shaped = window.text_system().shape_line(
                    SharedString::from(count_text.clone()),
                    px(14.),
                    &[TextRun {
                        len: count_text.len(),
                        font: tnum_font.clone(),
                        color: fg,
                        ..Default::default()
                    }],
                    None,
                );
                Some(px((6.0 + shaped.width.as_f32()).round()))
            } else {
                None
            };

            let btn = div()
                .id(ElementId::from((self.id.clone(), key.slug())))
                .role(Role::Button)
                .aria_label(aria_label)
                .test_support()
                .min_w(BTN_MIN_WIDTH)
                .h(BTN_HEIGHT)
                .px(px(10.))
                .rounded_full()
                .when(is_hov, |d| d.bg(look.subtle))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .text_color(fg)
                .on_hover(move |h, _, cx| {
                    st_hov.update(cx, |s, cx| {
                        s.hovered = if *h { Some(key) } else { None };
                        cx.notify();
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let next = st_click.update(cx, |s, cx| s.toggle(key, cx));
                    if let Some(cb) = &on_react {
                        cb(key, next, window, cx);
                    }
                })
                .child(reaction_icon_el(key, entry.active, fg, scale))
                .when_some(count_w, |d, w| {
                    d.child(
                        div()
                            .w(w)
                            .h(px(20.))
                            .overflow_hidden()
                            .pl(px(6.))
                            .font(tnum_font.clone())
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(20.))
                            .whitespace_nowrap()
                            .child(count_text),
                    )
                });

            let wrapped: AnyElement = if entry.count >= 1_000 {
                let tip: SharedString = format!("{} {plural}", format_grouped(entry.count)).into();
                Tooltip::new(ElementId::from((
                    self.id.clone(),
                    format!("{}-tip", key.slug()),
                )))
                .content(tip)
                .delay(Duration::from_millis(350))
                .child(btn)
                .into_any_element()
            } else {
                btn.into_any_element()
            };

            bar = bar.child(wrapped);
        }

        bar.into_any_element()
    }
}

fn pop_scale(t: f32) -> f32 {
    if t < 0.35 {
        let u = t / 0.35;
        1.0 - 0.25 * u
    } else if t < 0.70 {
        let u = (t - 0.35) / 0.35;
        0.75 + 0.37 * u
    } else {
        let u = ((t - 0.70) / 0.30).clamp(0.0, 1.0);
        1.12 - 0.12 * u
    }
}

fn reaction_icon_el(key: ReactionKey, active: bool, color: Hsla, scale: f32) -> AnyElement {
    div()
        .flex_none()
        .w(ICON_SIZE)
        .h(ICON_SIZE)
        .child(
            canvas(
                |_, _, _| (),
                move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                    paint_reaction_icon(key, active, color, scale, bounds, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn paint_reaction_icon(
    key: ReactionKey,
    active: bool,
    color: Hsla,
    scale: f32,
    b: Bounds<Pixels>,
    window: &mut Window,
) {
    let cx = b.origin.x + b.size.width * 0.5;
    let cy = b.origin.y + b.size.height * 0.5;
    let sx = b.size.width * scale / 24.0;
    let sy = b.size.height * scale / 24.0;
    let pt =
        |x: f32, y: f32| -> Point<Pixels> { point(cx + sx * (x - 12.0), cy + sy * (y - 12.0)) };
    let sw = b.size.width * scale * (1.6 / 24.0);

    match key {
        ReactionKey::Like => {
            let trace_heart = |pb: &mut PathBuilder| {
                pb.move_to(pt(19.46, 4.0));
                pb.cubic_bezier_to(pt(13.03, 4.07), pt(16.78, 2.35), pt(14.44, 3.01));
                pb.cubic_bezier_to(pt(12.0, 4.72), pt(12.46, 4.50), pt(12.17, 4.72));
                pb.cubic_bezier_to(pt(10.97, 4.07), pt(11.83, 4.72), pt(11.54, 4.50));
                pb.cubic_bezier_to(pt(4.54, 4.0), pt(9.56, 3.01), pt(7.22, 2.35));
                pb.cubic_bezier_to(pt(8.34, 19.28), pt(1.02, 6.15), pt(0.22, 13.27));
                pb.cubic_bezier_to(pt(12.0, 21.0), pt(9.89, 20.43), pt(10.66, 21.0));
                pb.cubic_bezier_to(pt(15.66, 19.28), pt(13.34, 21.0), pt(14.11, 20.43));
                pb.cubic_bezier_to(pt(19.46, 4.0), pt(23.78, 13.27), pt(22.98, 6.15));
                pb.close();
            };
            if active {
                let mut fb = PathBuilder::fill();
                trace_heart(&mut fb);
                if let Ok(p) = fb.build() {
                    window.paint_path(p, color);
                }
            }
            let mut sb = PathBuilder::stroke(sw);
            trace_heart(&mut sb);
            if let Ok(p) = sb.build() {
                window.paint_path(p, color);
            }
        }
        ReactionKey::Comment => {
            let trace_bubble = |pb: &mut PathBuilder| {
                pb.move_to(pt(12.0, 21.5));
                pb.cubic_bezier_to(pt(22.0, 12.0), pt(17.52, 21.5), pt(22.0, 17.25));
                pb.cubic_bezier_to(pt(12.0, 2.5), pt(22.0, 6.75), pt(17.52, 2.5));
                pb.cubic_bezier_to(pt(2.0, 12.0), pt(6.48, 2.5), pt(2.0, 6.75));
                pb.cubic_bezier_to(pt(2.84, 15.82), pt(2.0, 13.36), pt(2.30, 14.65));
                pb.cubic_bezier_to(pt(2.94, 16.82), pt(2.99, 16.13), pt(3.04, 16.48));
                pb.line_to(pt(2.34, 19.05));
                pb.cubic_bezier_to(pt(3.94, 20.64), pt(2.05, 20.10), pt(2.88, 20.93));
                pb.line_to(pt(6.16, 20.04));
                pb.cubic_bezier_to(pt(7.16, 20.14), pt(6.50, 19.95), pt(6.85, 20.00));
                pb.cubic_bezier_to(pt(12.0, 21.5), pt(8.33, 20.69), pt(9.62, 21.5));
                pb.close();
            };
            if active {
                let mut fb = PathBuilder::fill();
                trace_bubble(&mut fb);
                if let Ok(p) = fb.build() {
                    window.paint_path(p, color);
                }
            }
            let mut sb = PathBuilder::stroke(sw);
            trace_bubble(&mut sb);
            if let Ok(p) = sb.build() {
                window.paint_path(p, color);
            }
        }
        ReactionKey::Repost => {
            let mut sb = PathBuilder::stroke(sw);
            sb.move_to(pt(16.5, 3.5));
            sb.line_to(pt(19.0, 6.0));
            sb.line_to(pt(16.5, 8.5));
            sb.move_to(pt(19.0, 6.0));
            sb.line_to(pt(8.0, 6.0));
            sb.cubic_bezier_to(pt(4.0, 10.0), pt(5.79, 6.0), pt(4.0, 7.79));
            sb.line_to(pt(4.0, 11.0));

            sb.move_to(pt(7.5, 20.5));
            sb.line_to(pt(5.0, 18.0));
            sb.line_to(pt(7.5, 15.5));
            sb.move_to(pt(5.0, 18.0));
            sb.line_to(pt(16.0, 18.0));
            sb.cubic_bezier_to(pt(20.0, 14.0), pt(18.21, 18.0), pt(20.0, 16.21));
            sb.line_to(pt(20.0, 13.0));
            if let Ok(p) = sb.build() {
                window.paint_path(p, color);
            }
        }
        ReactionKey::Share => {
            let mut sb = PathBuilder::stroke(sw);
            sb.move_to(pt(21.0, 3.0));
            sb.line_to(pt(10.5, 13.5));
            sb.move_to(pt(21.0, 3.0));
            sb.line_to(pt(14.6, 20.6));
            sb.cubic_bezier_to(pt(13.67, 20.65), pt(14.42, 21.10), pt(13.90, 21.12));
            sb.line_to(pt(10.5, 13.5));
            sb.line_to(pt(3.35, 10.33));
            sb.cubic_bezier_to(pt(3.40, 9.40), pt(2.88, 10.10), pt(2.90, 9.58));
            sb.line_to(pt(21.0, 3.0));
            if let Ok(p) = sb.build() {
                window.paint_path(p, color);
            }
        }
    }
}
