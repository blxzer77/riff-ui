//! riff-uiux `JudgeBracket`: tournament bracket for LLM-as-a-judge comparing
//! 2, 4, 8, or 16 contenders two at a time, with curved elbow connector rails,
//! champion highlight path, trophy cup badge, and bottom comparison panel.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, ShapedLine, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, TextRun, Window, canvas, div, font, point,
    prelude::FluentBuilder as _, px, svg,
};

use crate::paint::{hex, paint_circle, tabular_figures, tracked_text_el};
use crate::spinner::Spinner;
use crate::theme::RiffTheme;
use style::{
    COL_GAP, DEFAULT_WIDTH, Look, MATCH_GAP, NARROW_COL_THRESHOLD, RAIL_CORNER_RADIUS,
    SHIMMER_PERIOD_MS, SLOT_HEIGHT_NARROW, SLOT_HEIGHT_WIDE, slot_height,
};

/// Provider or custom icon rendered inside a contender's 18×18 tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContenderIcon {
    Claude,
    OpenAi,
    Grok,
    Gemini,
    Svg(SharedString),
}

/// One contender competing in [`JudgeBracket`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BracketContender {
    pub id: SharedString,
    pub name: SharedString,
    pub icon: Option<ContenderIcon>,
    pub meta: Option<SharedString>,
    pub output: Option<SharedString>,
}

impl BracketContender {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon: None,
            meta: None,
            output: None,
        }
    }

    pub fn icon(mut self, icon: ContenderIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    pub fn output(mut self, output: impl Into<SharedString>) -> Self {
        self.output = Some(output.into());
        self
    }
}

/// Outcome or live judging state for one match `(round, index)`.
#[derive(Clone, Debug, PartialEq)]
pub struct BracketMatch {
    pub round: usize,
    pub index: usize,
    pub winner: Option<SharedString>,
    pub scores: Option<(f32, f32)>,
    pub reason: Option<SharedString>,
    pub judging: bool,
}

impl BracketMatch {
    pub fn new(round: usize, index: usize) -> Self {
        Self {
            round,
            index,
            winner: None,
            scores: None,
            reason: None,
            judging: false,
        }
    }

    pub fn winner(mut self, contender_id: impl Into<SharedString>) -> Self {
        self.winner = Some(contender_id.into());
        self
    }

    pub fn scores(mut self, a: f32, b: f32) -> Self {
        self.scores = Some((a, b));
        self
    }

    pub fn reason(mut self, reason: impl Into<SharedString>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    pub fn judging(mut self, judging: bool) -> Self {
        self.judging = judging;
        self
    }
}

pub type PickHandler = Rc<dyn Fn(&BracketContender, &mut Window, &mut App) + 'static>;

/// Round count for `n` contenders (1..=4 rounds, supporting 2, 4, 8, or 16 slots).
pub(crate) fn total_rounds(contender_count: usize) -> usize {
    let clamped = contender_count.clamp(2, 16);
    if clamped <= 2 {
        1
    } else if clamped <= 4 {
        2
    } else if clamped <= 8 {
        3
    } else {
        4
    }
}

/// Verbatim round label matching `judge-bracket.tsx`'s `l(round, total)`.
pub(crate) fn round_name(round: usize, total: usize) -> String {
    if round + 1 == total {
        "Final".to_owned()
    } else if round + 2 == total {
        "Semifinal".to_owned()
    } else if round + 3 == total {
        "Quarterfinal".to_owned()
    } else {
        format!("Round {}", round + 1)
    }
}

/// Exact vertical center of slot `idx` in `round` (px).
pub(crate) fn slot_y(round: usize, idx: usize) -> f32 {
    if round == 0 {
        (idx / 2) as f32 * 100.0 + (idx % 2) as f32 * 44.0 + 20.0
    } else {
        (slot_y(round - 1, idx * 2) + slot_y(round - 1, idx * 2 + 1)) * 0.5
    }
}

/// Exact total bracket height `D = 2^(rounds - 1) * 84 + (2^(rounds - 1) - 1) * 16`.
pub(crate) fn bracket_height(rounds: usize) -> f32 {
    let r0_matches = 1usize << rounds.saturating_sub(1);
    r0_matches as f32 * 84.0 + (r0_matches.saturating_sub(1)) as f32 * MATCH_GAP
}

/// Column width `floor((W - (rounds - 1) * 28) / rounds)` and narrow flag (`< 176px`).
pub(crate) fn column_layout(width: f32, rounds: usize) -> (f32, bool) {
    let r = rounds.max(1) as f32;
    let col_w = ((width - (r - 1.0) * COL_GAP) / r).floor().max(80.0);
    (col_w, col_w < NARROW_COL_THRESHOLD)
}

#[derive(Clone, Debug)]
pub(crate) struct ResolvedMatch {
    pub round: usize,
    pub index: usize,
    pub a: Option<BracketContender>,
    pub b: Option<BracketContender>,
    pub winner_id: Option<SharedString>,
    pub scores: Option<(f32, f32)>,
    pub reason: Option<SharedString>,
    pub judging: bool,
}

impl ResolvedMatch {
    pub(crate) fn winner_contender(&self) -> Option<&BracketContender> {
        let wid = self.winner_id.as_ref()?;
        if self.a.as_ref().is_some_and(|c| &c.id == wid) {
            self.a.as_ref()
        } else if self.b.as_ref().is_some_and(|c| &c.id == wid) {
            self.b.as_ref()
        } else {
            None
        }
    }

    pub(crate) fn decided(&self) -> bool {
        self.winner_contender().is_some()
    }

    pub(crate) fn is_bye(&self) -> bool {
        self.round == 0 && (self.a.is_some() != self.b.is_some())
    }
}

/// Resolves all rounds & propagates winners from Round 0 through the Final.
pub(crate) fn resolve_bracket(
    contenders: &[BracketContender],
    matches: &[BracketMatch],
) -> (usize, Vec<Vec<ResolvedMatch>>) {
    let rounds = total_rounds(contenders.len());
    let mut grid: Vec<Vec<ResolvedMatch>> = Vec::with_capacity(rounds);

    for r in 0..rounds {
        let count = 1usize << (rounds - 1 - r);
        let mut round_matches = Vec::with_capacity(count);
        for m in 0..count {
            let (a, b) = if r == 0 {
                (
                    contenders.get(m * 2).cloned(),
                    contenders.get(m * 2 + 1).cloned(),
                )
            } else {
                let prev = &grid[r - 1];
                (
                    prev[m * 2].winner_contender().cloned(),
                    prev[m * 2 + 1].winner_contender().cloned(),
                )
            };

            let spec = matches.iter().find(|x| x.round == r && x.index == m);
            let explicit_winner = spec.and_then(|s| s.winner.clone()).filter(|wid| {
                a.as_ref().is_some_and(|c| &c.id == wid) || b.as_ref().is_some_and(|c| &c.id == wid)
            });

            let winner_id = explicit_winner.or_else(|| {
                if r == 0 {
                    match (&a, &b) {
                        (Some(ca), None) => Some(ca.id.clone()),
                        (None, Some(cb)) => Some(cb.id.clone()),
                        _ => None,
                    }
                } else {
                    None
                }
            });

            let decided = winner_id.is_some();
            let judging = !decided && spec.is_some_and(|s| s.judging);

            round_matches.push(ResolvedMatch {
                round: r,
                index: m,
                a,
                b,
                winner_id,
                scores: spec.and_then(|s| s.scores),
                reason: spec.and_then(|s| s.reason.clone()),
                judging,
            });
        }
        grid.push(round_matches);
    }

    (rounds, grid)
}

/// Active match `z`: selected match `L` ?? currently judging match `F` ??
/// (champion ? final : last decided match ?? first match).
pub(crate) fn active_match_coords(
    grid: &[Vec<ResolvedMatch>],
    selected: Option<(usize, usize)>,
) -> (usize, usize) {
    if let Some((r, m)) = selected
        && grid.get(r).and_then(|row| row.get(m)).is_some()
    {
        return (r, m);
    }
    for row in grid {
        for mt in row {
            if mt.judging {
                return (mt.round, mt.index);
            }
        }
    }
    let last_round = grid.len().saturating_sub(1);
    if grid
        .get(last_round)
        .and_then(|row| row.first())
        .is_some_and(ResolvedMatch::decided)
    {
        return (last_round, 0);
    }
    for row in grid.iter().rev() {
        for mt in row.iter().rev() {
            if mt.decided() {
                return (mt.round, mt.index);
            }
        }
    }
    (0, 0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RailKind {
    Open,
    Won,
    Lost,
    Champ,
}

#[derive(Clone, Copy)]
struct RailSegment {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    kind: RailKind,
}

struct BracketState {
    selected: Option<(usize, usize)>,
    started: Instant,
    root_width: Cell<Pixels>,
}

/// Tournament bracket comparing LLM contenders with an LLM-as-a-judge comparison panel.
#[derive(IntoElement)]
pub struct JudgeBracket {
    id: ElementId,
    contenders: Vec<BracketContender>,
    matches: Vec<BracketMatch>,
    title: SharedString,
    task: Option<SharedString>,
    judge: Option<SharedString>,
    on_pick: Option<PickHandler>,
    width: Option<Pixels>,
    frozen_at: Option<Duration>,
}

impl JudgeBracket {
    pub fn new(
        id: impl Into<ElementId>,
        contenders: impl IntoIterator<Item = BracketContender>,
        matches: impl IntoIterator<Item = BracketMatch>,
    ) -> Self {
        Self {
            id: id.into(),
            contenders: contenders.into_iter().collect(),
            matches: matches.into_iter().collect(),
            title: "Judge".into(),
            task: None,
            judge: None,
            on_pick: None,
            width: None,
            frozen_at: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    pub fn judge(mut self, judge: impl Into<SharedString>) -> Self {
        self.judge = Some(judge.into());
        self
    }

    pub fn on_pick(
        mut self,
        f: impl Fn(&BracketContender, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn freeze_motion_at(mut self, elapsed: Duration) -> Self {
        self.frozen_at = Some(elapsed);
        self
    }
}

impl RenderOnce for JudgeBracket {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);

        let state: Entity<BracketState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                BracketState {
                    selected: None,
                    started: Instant::now(),
                    root_width: Cell::new(px(0.)),
                }
            });

        let (selected, started, measured_w) = {
            let s = state.read(cx);
            (s.selected, s.started, s.root_width.get())
        };

        let eff_w = if let Some(w) = self.width {
            f32::from(w)
        } else if measured_w > px(0.) {
            f32::from(measured_w)
        } else {
            DEFAULT_WIDTH
        };

        let (rounds, grid) = resolve_bracket(&self.contenders, &self.matches);
        let (col_w, narrow) = column_layout(eff_w, rounds);
        let slot_h_f = if narrow {
            SLOT_HEIGHT_NARROW
        } else {
            SLOT_HEIGHT_WIDE
        };
        let slot_h = slot_height(narrow);
        let total_h = bracket_height(rounds);

        let total_matches: usize = grid.iter().map(Vec::len).sum();
        let decided_count: usize = grid
            .iter()
            .flat_map(|row| row.iter())
            .filter(|m| m.decided())
            .count();

        let final_match = grid.last().and_then(|r| r.first());
        let champion = final_match
            .and_then(ResolvedMatch::winner_contender)
            .cloned();

        let judging_match = grid.iter().flat_map(|row| row.iter()).find(|m| m.judging);
        let is_judging_any = judging_match.is_some();

        let (active_r, active_m) = active_match_coords(&grid, selected);
        let active_match = &grid[active_r][active_m];

        let anim_ms = self
            .frozen_at
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.0);
        if is_judging_any && self.frozen_at.is_none() {
            window.request_animation_frame();
        }
        let sweep_frac = (anim_ms % SHIMMER_PERIOD_MS) / SHIMMER_PERIOD_MS;

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Header bar
        let summary_text = if let Some(champ) = &champion {
            format!("{} wins", champ.name)
        } else if let Some(jm) = judging_match {
            format!(
                "{} · {decided_count}/{total_matches}",
                round_name(jm.round, rounds)
            )
        } else {
            format!("{decided_count}/{total_matches}")
        };

        let mut spinner = Spinner::new().size(px(10.)).color(look.brand_fg);
        if let Some(at) = self.frozen_at {
            spinner = spinner.freeze_motion_at(at);
        }

        let judging_pill = div()
            .flex_none()
            .h(px(20.))
            .px(px(7.))
            .rounded_full()
            .bg(look.brand_bg)
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(14.))
            .text_color(look.brand_fg)
            .when(!is_judging_any, |d| d.opacity(0.0))
            .child(spinner)
            .child("Judging");

        let header = div()
            .w_full()
            .px(px(2.))
            .pb(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(bracket_mark_glyph(look.muted))
            .child(
                div()
                    .flex_none()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(20.))
                    .text_color(look.strong)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .when_some(self.task.clone(), |d, t| d.child(t)),
            )
            .child(judging_pill)
            .child(
                div()
                    .flex_none()
                    .min_w(px(120.))
                    .flex()
                    .justify_end()
                    .font(tnum_font.clone())
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(summary_text),
            );

        // Build connector rails between consecutive rounds
        let mut rails: Vec<RailSegment> = Vec::new();
        let mut champ_rails: Vec<RailSegment> = Vec::new();
        let champ_id = champion.as_ref().map(|c| c.id.clone());

        for (r, round_matches) in grid.iter().enumerate().take(rounds.saturating_sub(1)) {
            let x0 = r as f32 * (col_w + COL_GAP) + col_w;
            let x1 = (r + 1) as f32 * (col_w + COL_GAP);
            for (m_idx, mt) in round_matches.iter().enumerate() {
                let ya = slot_y(r, m_idx * 2);
                let yb = slot_y(r, m_idx * 2 + 1);
                let ym = (ya + yb) * 0.5;

                let a_won =
                    mt.a.as_ref()
                        .is_some_and(|c| mt.winner_id.as_ref() == Some(&c.id));
                let b_won =
                    mt.b.as_ref()
                        .is_some_and(|c| mt.winner_id.as_ref() == Some(&c.id));

                let kind_a = if !mt.decided() {
                    RailKind::Open
                } else if a_won {
                    RailKind::Won
                } else {
                    RailKind::Lost
                };
                let kind_b = if !mt.decided() {
                    RailKind::Open
                } else if b_won {
                    RailKind::Won
                } else {
                    RailKind::Lost
                };

                rails.push(RailSegment {
                    x0,
                    y0: ya,
                    x1,
                    y1: ym,
                    kind: kind_a,
                });
                rails.push(RailSegment {
                    x0,
                    y0: yb,
                    x1,
                    y1: ym,
                    kind: kind_b,
                });

                if let Some(cid) = &champ_id
                    && mt.winner_id.as_ref() == Some(cid)
                {
                    let y_win = if a_won { ya } else { yb };
                    champ_rails.push(RailSegment {
                        x0,
                        y0: y_win,
                        x1,
                        y1: ym,
                        kind: RailKind::Champ,
                    });
                }
            }
        }

        let rail_col = look.rail;
        let won_col = look.won;
        let path_col = look.path;
        let rails_canvas = canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, (), window, _| {
                // Draw lost/open first, then won, then champion overlay on top
                for pass in [RailKind::Lost, RailKind::Open, RailKind::Won] {
                    for seg in rails.iter().filter(|s| s.kind == pass) {
                        let color = match seg.kind {
                            RailKind::Open | RailKind::Lost => rail_col,
                            RailKind::Won => won_col,
                            RailKind::Champ => path_col,
                        };
                        if seg.kind == RailKind::Lost {
                            paint_dashed_elbow(
                                b.origin,
                                seg.x0,
                                seg.y0,
                                seg.x1,
                                seg.y1,
                                RAIL_CORNER_RADIUS,
                                px(1.5),
                                color,
                                window,
                            );
                        } else {
                            paint_solid_elbow(
                                b.origin,
                                seg.x0,
                                seg.y0,
                                seg.x1,
                                seg.y1,
                                RAIL_CORNER_RADIUS,
                                px(1.5),
                                color,
                                window,
                            );
                        }
                    }
                }
                for seg in &champ_rails {
                    paint_solid_elbow(
                        b.origin,
                        seg.x0,
                        seg.y0,
                        seg.x1,
                        seg.y1,
                        RAIL_CORNER_RADIUS,
                        px(1.5),
                        path_col,
                        window,
                    );
                }
            },
        )
        .absolute()
        .inset_0();

        // Bracket stage (round labels + rails + match boxes)
        let mut stage = div()
            .relative()
            .w(px(eff_w))
            .h(px(total_h))
            .mt(px(22.))
            .child(rails_canvas);

        for (r, round_matches) in grid.iter().enumerate().take(rounds) {
            let left = r as f32 * (col_w + COL_GAP);
            let r_label = round_name(r, rounds).to_uppercase();
            let is_active_round = active_r == r;
            stage = stage.child(div().absolute().left(px(left + 2.0)).top(px(-22.)).child(
                tracked_text_el(
                    r_label,
                    theme.font_family.clone(),
                    px(10.),
                    px(14.),
                    FontWeight::MEDIUM,
                    px(0.5),
                    if is_active_round {
                        look.muted
                    } else {
                        look.faint
                    },
                    window,
                ),
            ));

            for (m_idx, mt) in round_matches.iter().enumerate() {
                let ya = slot_y(r, m_idx * 2);
                let yb = slot_y(r, m_idx * 2 + 1);
                let top = ya - slot_h_f * 0.5;
                let height = yb - ya + slot_h_f;

                let is_selected = selected == Some((r, m_idx));
                let dimmed = selected.is_some() && !is_selected;
                let is_final = r + 1 == rounds;

                let slot_a = render_slot(
                    mt.a.as_ref(),
                    mt.scores.map(|s| s.0),
                    mt,
                    is_final,
                    narrow,
                    slot_h,
                    sweep_frac,
                    &look,
                    &tnum_font,
                    &theme.font_family,
                    window,
                );
                let slot_b = render_slot(
                    mt.b.as_ref(),
                    mt.scores.map(|s| s.1),
                    mt,
                    is_final,
                    narrow,
                    slot_h,
                    sweep_frac,
                    &look,
                    &tnum_font,
                    &theme.font_family,
                    window,
                );

                let match_aria = if round_matches.len() > 1 {
                    format!("{} {}", round_name(r, rounds), m_idx + 1)
                } else {
                    round_name(r, rounds)
                };

                let st_click = state.clone();
                let match_box = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("match-{r}-{m_idx}"),
                    )))
                    .role(Role::Button)
                    .aria_label(match_aria)
                    .test_support()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(col_w))
                    .h(px(height))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .cursor(CursorStyle::PointingHand)
                    .when(dimmed, |d| d.opacity(0.45))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_click.update(cx, |s, cx| {
                            if s.selected == Some((r, m_idx)) {
                                s.selected = None;
                            } else {
                                s.selected = Some((r, m_idx));
                            }
                            cx.notify();
                        });
                    })
                    .child(slot_a)
                    .child(slot_b);

                stage = stage.child(match_box);
            }
        }

        // Bottom comparison panel
        let active_round_matches = grid[active_r].len();
        let panel_title = if active_round_matches > 1 {
            format!("{} {}", round_name(active_r, rounds), active_m + 1)
        } else {
            round_name(active_r, rounds)
        };
        let panel_meta = if active_match.judging {
            format!(
                "{} is comparing…",
                self.judge.as_deref().unwrap_or("The judge")
            )
        } else if active_match.decided() {
            match &self.judge {
                Some(j) => format!("Judged by {j}"),
                None => "Judged".to_owned(),
            }
        } else {
            "Not judged yet".to_owned()
        };

        let answer_a = render_answer_card(
            active_match.a.as_ref(),
            active_match.scores.map(|s| s.0),
            active_match,
            &look,
            &tnum_font,
        );
        let answer_b = render_answer_card(
            active_match.b.as_ref(),
            active_match.scores.map(|s| s.1),
            active_match,
            &look,
            &tnum_font,
        );

        let show_pick_btn = self.on_pick.is_some() && champion.is_some() && active_r + 1 == rounds;

        let mut panel = div()
            .w_full()
            .mt(px(18.))
            .rounded(px(16.))
            .bg(look.tray)
            .pt(px(10.))
            .px(px(4.))
            .pb(px(4.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .w_full()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(18.))
                            .text_color(look.strong)
                            .child(panel_title),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .child(panel_meta),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .when(narrow, |d| d.flex_col().gap(px(4.)))
                    .when(!narrow, |d| d.flex_row().gap(px(4.)))
                    .child(answer_a)
                    .child(answer_b),
            );

        if let Some(reason) = &active_match.reason
            && !reason.is_empty()
        {
            panel = panel.child(
                div()
                    .w_full()
                    .py(px(2.))
                    .px(px(8.))
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.text)
                    .child(reason.clone()),
            );
        }

        if show_pick_btn && let Some(champ) = champion.clone() {
            let on_pick = self.on_pick.clone();
            let label = format!("Use {}", champ.name);
            let champ_for_click = champ.clone();
            panel = panel.child(
                div()
                    .w_full()
                    .px(px(2.))
                    .pb(px(2.))
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "pick-champion")))
                            .role(Role::Button)
                            .aria_label(label.clone())
                            .test_support()
                            .h(px(24.))
                            .px(px(9.))
                            .rounded(px(6.))
                            .bg(look.solid)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(16.))
                            .text_color(look.on_solid)
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                if let Some(cb) = &on_pick {
                                    cb(&champ_for_click, window, cx);
                                }
                            })
                            .child(label),
                    ),
            );
        }

        let st_measure = state.clone();
        let mut root = div()
            .id(self.id)
            .relative()
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(header)
            .child(stage)
            .child(panel);

        if let Some(w) = self.width {
            root = root.w(w);
        } else {
            root = root.w_full().child(
                canvas(
                    move |bounds, _, cx| {
                        st_measure.read(cx).root_width.set(bounds.size.width);
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        }

        root
    }
}

#[allow(clippy::too_many_arguments)]
fn render_slot(
    contender: Option<&BracketContender>,
    score: Option<f32>,
    mt: &ResolvedMatch,
    is_final: bool,
    narrow: bool,
    slot_h: Pixels,
    sweep_frac: f32,
    look: &Look,
    tnum_font: &gpui_kit::Font,
    font_family: &SharedString,
    window: &mut Window,
) -> AnyElement {
    let Some(c) = contender else {
        return div()
            .w_full()
            .h(slot_h)
            .px(px(10.))
            .rounded(px(10.))
            .border_1()
            .border_dashed()
            .border_color(look.dash)
            .bg(look.hint)
            .flex()
            .items_center()
            .when(mt.is_bye(), |d| {
                d.text_size(px(11.5))
                    .line_height(px(16.))
                    .text_color(look.faint)
                    .child("No opponent")
            })
            .into_any_element();
    };

    let is_won = mt.winner_id.as_ref() == Some(&c.id);
    let is_lost = mt.decided() && !is_won;
    let is_champ = is_final && is_won;

    let name_el: AnyElement = if mt.judging {
        shimmer_name_el(
            c.name.clone(),
            font_family.clone(),
            px(12.5),
            px(18.),
            look.ink,
            look.shine,
            sweep_frac,
            window,
        )
    } else {
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(18.))
            .text_color(if is_lost { look.muted } else { look.ink })
            .child(c.name.clone())
            .into_any_element()
    };

    let cup_el: Option<AnyElement> = is_champ.then(|| {
        div()
            .flex_none()
            .size(px(18.))
            .rounded(px(5.))
            .bg(look.brand_bg)
            .flex()
            .items_center()
            .justify_center()
            .child(trophy_glyph(look.brand_fg))
            .into_any_element()
    });

    let trailing: Option<AnyElement> = if !narrow && let Some(s) = score {
        Some(
            div()
                .flex_none()
                .font(tnum_font.clone())
                .text_size(px(11.5))
                .line_height(px(16.))
                .when(is_won, |d| {
                    d.font_weight(FontWeight::MEDIUM).text_color(look.ink)
                })
                .when(!is_won, |d| d.text_color(look.muted))
                .child(format!("{s:.1}"))
                .into_any_element(),
        )
    } else if !narrow && is_won && !is_champ {
        Some(
            div()
                .flex_none()
                .size(px(14.))
                .rounded_full()
                .bg(look.fill)
                .flex()
                .items_center()
                .justify_center()
                .child(slot_check_glyph(look.ink))
                .into_any_element(),
        )
    } else {
        None
    };

    let hover_shadow = look.slot_shadow_hover.clone();
    div()
        .w_full()
        .h(slot_h)
        .pl(px(10.))
        .pr(px(9.))
        .rounded(px(10.))
        .when(is_champ, |d| {
            d.bg(look.card).shadow(look.champ_shadow.clone())
        })
        .when(is_lost, |d| d.bg(look.tray))
        .when(!is_champ && !is_lost, |d| {
            d.bg(look.card)
                .shadow(look.slot_shadow.clone())
                .hover(move |s| s.shadow(hover_shadow.clone()))
        })
        .flex()
        .items_center()
        .gap(px(7.))
        .when_some(c.icon.as_ref(), |d, ic| {
            d.child(icon_tile(ic, is_lost, look))
        })
        .child(if mt.judging {
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(name_el)
                .into_any_element()
        } else {
            name_el
        })
        .when_some(cup_el, |d, cup| d.child(cup))
        .when_some(trailing, |d, t| d.child(t))
        .into_any_element()
}

fn render_answer_card(
    contender: Option<&BracketContender>,
    score: Option<f32>,
    mt: &ResolvedMatch,
    look: &Look,
    tnum_font: &gpui_kit::Font,
) -> AnyElement {
    let is_won = contender.is_some_and(|c| mt.winner_id.as_ref() == Some(&c.id));
    let is_lost = mt.decided() && contender.is_some() && !is_won;

    let head = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(7.))
        .min_w_0()
        .when_some(contender.and_then(|c| c.icon.as_ref()), |d, ic| {
            d.child(icon_tile(ic, is_lost, look))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(18.))
                .text_color(if contender.is_some() {
                    look.ink
                } else {
                    look.muted
                })
                .child(
                    contender
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| "To be decided".into()),
                ),
        )
        .when(is_won, |d| {
            d.child(
                div()
                    .flex_none()
                    .h(px(16.))
                    .px(px(6.))
                    .rounded_full()
                    .bg(look.brand_bg)
                    .flex()
                    .items_center()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(14.))
                    .text_color(look.brand_fg)
                    .child("Winner"),
            )
        })
        .when_some(score, |d, s| {
            d.child(
                div()
                    .flex_none()
                    .font(tnum_font.clone())
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .when(is_won, |d| {
                        d.font_weight(FontWeight::MEDIUM).text_color(look.ink)
                    })
                    .when(!is_won, |d| d.text_color(look.muted))
                    .child(format!("{s:.1}")),
            )
        });

    let output_text: SharedString = match contender {
        Some(c) => match &c.output {
            Some(out) if !out.is_empty() => out.clone(),
            _ => "No output given.".into(),
        },
        None => {
            if mt.round > 0 {
                "Waits for the round before.".into()
            } else {
                "No attempts yet.".into()
            }
        }
    };

    let output_lines: Vec<AnyElement> = output_text
        .as_ref()
        .split('\n')
        .map(|line| {
            div()
                .w_full()
                .min_h(px(18.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(if contender.and_then(|c| c.output.as_ref()).is_some() {
                    look.text
                } else {
                    look.muted
                })
                .child(line.trim().to_owned())
                .into_any_element()
        })
        .collect();

    div()
        .flex_1()
        .min_w_0()
        .rounded(px(12.))
        .pt(px(10.))
        .px(px(12.))
        .pb(px(12.))
        .bg(look.card)
        .shadow(look.slot_shadow.clone())
        .when(is_lost, |d| d.opacity(0.6))
        .flex()
        .flex_col()
        .child(head)
        .when_some(contender.and_then(|c| c.meta.clone()), |d, meta| {
            d.child(
                div()
                    .mt(px(2.))
                    .text_size(px(11.))
                    .line_height(px(15.))
                    .text_color(look.faint)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(meta),
            )
        })
        .child(
            div()
                .w_full()
                .mt(px(8.))
                .max_h(px(72.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .children(output_lines),
        )
        .into_any_element()
}

fn icon_tile(icon: &ContenderIcon, muted: bool, look: &Look) -> AnyElement {
    let fg = if muted {
        look.muted
    } else {
        match icon {
            ContenderIcon::Claude => hex(0xd97757),
            ContenderIcon::OpenAi => look.ink,
            ContenderIcon::Grok => look.ink,
            ContenderIcon::Gemini => hex(0x4285f4),
            ContenderIcon::Svg(_) => look.ink,
        }
    };

    let mark: AnyElement = match icon {
        ContenderIcon::Claude => claude_mark(fg),
        ContenderIcon::OpenAi => openai_mark(fg),
        ContenderIcon::Grok => grok_mark(fg),
        ContenderIcon::Gemini => gemini_mark(fg),
        ContenderIcon::Svg(path) => svg()
            .path(path.clone())
            .size(px(11.))
            .text_color(fg)
            .into_any_element(),
    };

    div()
        .flex_none()
        .size(px(18.))
        .rounded(px(5.))
        .bg(look.card)
        .shadow(look.tile_shadow.clone())
        .when(muted, |d| d.opacity(0.6))
        .flex()
        .items_center()
        .justify_center()
        .child(mark)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn paint_solid_elbow(
    origin: Point<Pixels>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    radius: f32,
    stroke: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let pt = |x: f32, y: f32| origin + point(px(x), px(y));
    let mut pb = PathBuilder::stroke(stroke);
    pb.move_to(pt(x0, y0));
    if (y1 - y0).abs() < 1.0 {
        pb.line_to(pt(x1, y0));
    } else {
        let mx = (x0 + x1) * 0.5;
        let r = radius
            .min((y1 - y0).abs() * 0.5)
            .min((x1 - x0) * 0.5)
            .max(0.0);
        let dir = if y1 > y0 { 1.0 } else { -1.0 };
        let k = 2.0 / 3.0;

        // First horizontal + rounded bend into vertical
        let p0 = (mx - r, y0);
        let c1 = (mx, y0);
        let p1 = (mx, y0 + dir * r);
        pb.line_to(pt(p0.0, p0.1));
        pb.cubic_bezier_to(
            pt(p1.0, p1.1),
            pt(p0.0 + k * (c1.0 - p0.0), p0.1 + k * (c1.1 - p0.1)),
            pt(p1.0 + k * (c1.0 - p1.0), p1.1 + k * (c1.1 - p1.1)),
        );

        // Vertical + rounded bend into second horizontal
        let p2 = (mx, y1 - dir * r);
        let c2 = (mx, y1);
        let p3 = (mx + r, y1);
        pb.line_to(pt(p2.0, p2.1));
        pb.cubic_bezier_to(
            pt(p3.0, p3.1),
            pt(p2.0 + k * (c2.0 - p2.0), p2.1 + k * (c2.1 - p2.1)),
            pt(p3.0 + k * (c2.0 - p3.0), p3.1 + k * (c2.1 - p3.1)),
        );
        pb.line_to(pt(x1, y1));
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_dashed_elbow(
    origin: Point<Pixels>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    radius: f32,
    stroke: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let mut pts: Vec<(f32, f32)> = Vec::new();
    pts.push((x0, y0));
    if (y1 - y0).abs() < 1.0 {
        pts.push((x1, y0));
    } else {
        let mx = (x0 + x1) * 0.5;
        let r = radius
            .min((y1 - y0).abs() * 0.5)
            .min((x1 - x0) * 0.5)
            .max(0.0);
        let dir = if y1 > y0 { 1.0 } else { -1.0 };
        pts.push((mx - r, y0));
        for step in 1..=5 {
            let t = step as f32 / 5.0;
            let mt = 1.0 - t;
            let qx = mt * mt * (mx - r) + 2.0 * mt * t * mx + t * t * mx;
            let qy = mt * mt * y0 + 2.0 * mt * t * y0 + t * t * (y0 + dir * r);
            pts.push((qx, qy));
        }
        pts.push((mx, y1 - dir * r));
        for step in 1..=5 {
            let t = step as f32 / 5.0;
            let mt = 1.0 - t;
            let qx = mt * mt * mx + 2.0 * mt * t * mx + t * t * (mx + r);
            let qy = mt * mt * (y1 - dir * r) + 2.0 * mt * t * y1 + t * t * y1;
            pts.push((qx, qy));
        }
        pts.push((x1, y1));
    }

    // Stroke dasharray `2 4` along polyline arc length
    const DASH: f32 = 2.0;
    const PERIOD: f32 = 6.0;
    let mut dist = 0.0f32;
    for seg in pts.windows(2) {
        let (ax, ay) = seg[0];
        let (bx, by) = seg[1];
        let len = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
        if len <= 1e-4 {
            continue;
        }
        let mut s = 0.0f32;
        while s < len {
            let phase = (dist + s) % PERIOD;
            if phase < DASH {
                let take = (DASH - phase).min(len - s);
                let t0 = s / len;
                let t1 = (s + take) / len;
                let mut pb = PathBuilder::stroke(stroke);
                pb.move_to(origin + point(px(ax + (bx - ax) * t0), px(ay + (by - ay) * t0)));
                pb.line_to(origin + point(px(ax + (bx - ax) * t1), px(ay + (by - ay) * t1)));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
                s += take;
            } else {
                s += (PERIOD - phase).min(len - s);
            }
        }
        dist += len;
    }
}

#[allow(clippy::too_many_arguments)]
fn shimmer_name_el(
    text: SharedString,
    font_family: SharedString,
    font_size: Pixels,
    line_height: Pixels,
    color: Hsla,
    shine: Hsla,
    sweep_frac: f32,
    window: &mut Window,
) -> AnyElement {
    let mut f = font(font_family);
    f.weight = FontWeight::MEDIUM;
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

                    paint_glyphs(color, window);
                    let w = bounds.size.width;
                    let center = bounds.left() + w * (-0.5 + 2.0 * sweep_frac);
                    let half_w = w * 0.36;
                    const LAYERS: usize = 10;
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

fn bracket_mark_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 16.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let sw = px(1.4 * s);

            // Top bracket pair -> mid -> final stem
            let mut p1 = PathBuilder::stroke(sw);
            p1.move_to(pt(2.5, 3.5));
            p1.line_to(pt(6.5, 3.5));
            p1.line_to(pt(6.5, 6.5));
            p1.line_to(pt(2.5, 6.5));
            if let Ok(p) = p1.build() {
                window.paint_path(p, color);
            }
            let mut p2 = PathBuilder::stroke(sw);
            p2.move_to(pt(2.5, 9.5));
            p2.line_to(pt(6.5, 9.5));
            p2.line_to(pt(6.5, 12.5));
            p2.line_to(pt(2.5, 12.5));
            if let Ok(p) = p2.build() {
                window.paint_path(p, color);
            }
            let mut p3 = PathBuilder::stroke(sw);
            p3.move_to(pt(6.5, 5.0));
            p3.line_to(pt(10.5, 5.0));
            p3.line_to(pt(10.5, 11.0));
            p3.line_to(pt(6.5, 11.0));
            if let Ok(p) = p3.build() {
                window.paint_path(p, color);
            }
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(pt(10.5, 8.0));
            stem.line_to(pt(13.5, 8.0));
            if let Ok(p) = stem.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

fn trophy_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 12.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let sw = px(1.2 * s);

            // Cup bowl
            let mut cup = PathBuilder::stroke(sw);
            cup.move_to(pt(3.3, 2.2));
            cup.line_to(pt(8.7, 2.2));
            cup.line_to(pt(8.4, 5.5));
            cup.cubic_bezier_to(pt(6.0, 7.6), pt(8.3, 6.9), pt(7.2, 7.6));
            cup.cubic_bezier_to(pt(3.6, 5.5), pt(4.8, 7.6), pt(3.7, 6.9));
            cup.close();
            if let Ok(p) = cup.build() {
                window.paint_path(p, color);
            }

            // Left & right handles
            let mut lh = PathBuilder::stroke(sw);
            lh.move_to(pt(3.4, 3.0));
            lh.line_to(pt(2.0, 3.0));
            lh.line_to(pt(2.0, 4.6));
            lh.line_to(pt(3.6, 5.2));
            if let Ok(p) = lh.build() {
                window.paint_path(p, color);
            }
            let mut rh = PathBuilder::stroke(sw);
            rh.move_to(pt(8.6, 3.0));
            rh.line_to(pt(10.0, 3.0));
            rh.line_to(pt(10.0, 4.6));
            rh.line_to(pt(8.4, 5.2));
            if let Ok(p) = rh.build() {
                window.paint_path(p, color);
            }

            // Stem & base
            let mut base = PathBuilder::stroke(sw);
            base.move_to(pt(6.0, 7.6));
            base.line_to(pt(6.0, 9.8));
            base.move_to(pt(4.0, 9.8));
            base.line_to(pt(8.0, 9.8));
            if let Ok(p) = base.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(11.))
    .into_any_element()
}

fn slot_check_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 10.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(pt(2.2, 5.2));
            pb.line_to(pt(4.2, 7.2));
            pb.line_to(pt(7.8, 3.0));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(10.))
    .into_any_element()
}

fn claude_mark(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 11.;
            let c = b.center();
            let sw = px(1.3 * s);
            for i in 0..4 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dx = a.cos() * 3.8 * s;
                let dy = a.sin() * 3.8 * s;
                let mut pb = PathBuilder::stroke(sw);
                pb.move_to(Point::new(c.x - px(dx), c.y - px(dy)));
                pb.line_to(Point::new(c.x + px(dx), c.y + px(dy)));
                if let Ok(p) = pb.build() {
                    window.paint_path(p, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(11.))
    .into_any_element()
}

fn openai_mark(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 11.;
            let c = b.center();
            let mut pb = PathBuilder::stroke(px(1.2 * s));
            let r = 3.6 * s;
            for i in 0..=6 {
                let a = (i as f32) * std::f32::consts::TAU / 6.0 - std::f32::consts::FRAC_PI_6;
                let p = Point::new(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                if i == 0 {
                    pb.move_to(p);
                } else {
                    pb.line_to(p);
                }
            }
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
            paint_circle(c, px(1.3 * s), color, window);
        },
    )
    .flex_none()
    .size(px(11.))
    .into_any_element()
}

fn grok_mark(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 11.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut ring = PathBuilder::stroke(px(1.2 * s));
            let r = point(px(3.3 * s), px(3.3 * s));
            ring.move_to(pt(8.8, 5.5));
            ring.arc_to(r, px(0.), false, true, pt(5.5, 8.8));
            ring.arc_to(r, px(0.), false, true, pt(2.2, 5.5));
            ring.arc_to(r, px(0.), false, true, pt(5.5, 2.2));
            if let Ok(p) = ring.build() {
                window.paint_path(p, color);
            }
            let mut slash = PathBuilder::stroke(px(1.3 * s));
            slash.move_to(pt(3.2, 8.5));
            slash.line_to(pt(8.5, 2.5));
            if let Ok(p) = slash.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(11.))
    .into_any_element()
}

fn gemini_mark(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 11.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut pb = PathBuilder::fill();
            pb.move_to(pt(5.5, 1.3));
            pb.line_to(pt(6.6, 4.4));
            pb.line_to(pt(9.7, 5.5));
            pb.line_to(pt(6.6, 6.6));
            pb.line_to(pt(5.5, 9.7));
            pb.line_to(pt(4.4, 6.6));
            pb.line_to(pt(1.3, 5.5));
            pb.line_to(pt(4.4, 4.4));
            pb.close();
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(11.))
    .into_any_element()
}
