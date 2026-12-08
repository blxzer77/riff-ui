//! riff-uiux `DecisionCard`: an agent's pending question framed in a gray tray
//! right above the chat composer — numbered options with Recommended badge,
//! Approve/Decline with structured facts, wireframe preview tiles for visual
//! picks, a pager across multiple open decisions, Later folding, and an inline
//! "Something else…" free-text row.

mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, relative, svg,
};

use crate::a11y::A11yLabel;
use crate::theme::RiffTheme;
use style::{Look, NARROW_BP};

/// Presentation kind of a [`Decision`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DecisionKind {
    #[default]
    Decision,
    Pick,
    Approval,
}

/// Wireframe block tone for `Pick` option previews.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WireTone {
    #[default]
    Soft,
    Mid,
    Ink,
}

/// One wireframe block in a `120 × 80` preview coordinate space.
#[derive(Clone, Copy, Debug)]
pub struct WireBlock {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub tone: WireTone,
}

impl WireBlock {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            r: 2.0,
            tone: WireTone::Soft,
        }
    }

    pub fn radius(mut self, r: f32) -> Self {
        self.r = r;
        self
    }

    pub fn tone(mut self, tone: WireTone) -> Self {
        self.tone = tone;
        self
    }
}

/// One selectable option in a `Decision` or `Pick`.
#[derive(Clone, Debug)]
pub struct DecisionOption {
    pub id: SharedString,
    pub title: SharedString,
    pub summary: Option<SharedString>,
    pub recommended: bool,
    pub blocks: Vec<WireBlock>,
}

impl DecisionOption {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            summary: None,
            recommended: false,
            blocks: Vec::new(),
        }
    }

    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    pub fn recommended(mut self, recommended: bool) -> Self {
        self.recommended = recommended;
        self
    }

    pub fn blocks(mut self, blocks: Vec<WireBlock>) -> Self {
        self.blocks = blocks;
        self
    }
}

/// Key/value metadata row on an `Approval` decision.
#[derive(Clone, Debug)]
pub struct DecisionFact {
    pub label: SharedString,
    pub value: SharedString,
}

impl DecisionFact {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// One pending agent decision.
#[derive(Clone, Debug)]
pub struct Decision {
    pub id: SharedString,
    pub kind: DecisionKind,
    pub task: Option<SharedString>,
    pub question: SharedString,
    pub options: Vec<DecisionOption>,
    pub facts: Vec<DecisionFact>,
}

impl Decision {
    pub fn new(id: impl Into<SharedString>, question: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            kind: DecisionKind::Decision,
            task: None,
            question: question.into(),
            options: Vec::new(),
            facts: Vec::new(),
        }
    }

    pub fn kind(mut self, kind: DecisionKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    pub fn options(mut self, options: Vec<DecisionOption>) -> Self {
        self.options = options;
        self
    }

    pub fn facts(mut self, facts: Vec<DecisionFact>) -> Self {
        self.facts = facts;
        self
    }
}

/// Answer emitted by [`DecisionCard`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DecisionAnswer {
    Option(SharedString),
    Text(SharedString),
    Approve,
    Decline,
}

#[derive(Default)]
struct CardState {
    initialized: bool,
    folded: bool,
    current_id: Option<SharedString>,
    answered: Vec<SharedString>,
}

type DecideCallback = Rc<dyn Fn(&str, DecisionAnswer, &mut Window, &mut App)>;
type LaterCallback = Rc<dyn Fn(&str, &mut Window, &mut App)>;
type DecisionRow = (
    SharedString,
    SharedString,
    Option<SharedString>,
    bool,
    Vec<WireBlock>,
    DecisionAnswer,
);

/// A riff-uiux `DecisionCard`.
#[derive(IntoElement)]
pub struct DecisionCard {
    id: ElementId,
    decisions: Vec<Decision>,
    default_folded: bool,
    width: Option<Pixels>,
    on_decide: Option<DecideCallback>,
    on_later: Option<LaterCallback>,
}

impl DecisionCard {
    pub fn new(id: impl Into<ElementId>, decisions: Vec<Decision>) -> Self {
        Self {
            id: id.into(),
            decisions,
            default_folded: false,
            width: None,
            on_decide: None,
            on_later: None,
        }
    }

    pub fn default_folded(mut self, folded: bool) -> Self {
        self.default_folded = folded;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_decide(
        mut self,
        f: impl Fn(&str, DecisionAnswer, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decide = Some(Rc::new(f));
        self
    }

    pub fn on_later(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_later = Some(Rc::new(f));
        self
    }
}

fn render_wireframe(blocks: &[WireBlock], look: &Look, mini: bool) -> AnyElement {
    let page_r = if mini { 3. } else { 6. };
    div()
        .relative()
        .w_full()
        .h_full()
        .rounded(px(page_r))
        .bg(look.card)
        .overflow_hidden()
        .children(blocks.iter().map(|b| {
            let color = match b.tone {
                WireTone::Ink => look.wire_ink,
                WireTone::Mid => look.wire_mid,
                WireTone::Soft => look.wire_soft,
            };
            div()
                .absolute()
                .left(relative(b.x / 120.))
                .top(relative(b.y / 80.))
                .w(relative(b.w / 120.))
                .h(relative(b.h / 80.))
                .rounded(px((b.r * if mini { 0.45 } else { 1.0 }).max(1.)))
                .bg(color)
        }))
        .into_any_element()
}

impl RenderOnce for DecisionCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let font_family = theme.font_family.clone();
        let tile_radius = px((f32::from(theme.radius_lg) - 2.).max(6.));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| CardState::default());

        let init_folded = self.default_folded;
        state.update(cx, |st, _| {
            if !st.initialized {
                st.initialized = true;
                st.folded = init_folded;
            }
        });

        let snap = state.read(cx);
        let folded = snap.folded;
        let answered = snap.answered.clone();
        let cur_id = snap.current_id.clone();

        let open: Vec<&Decision> = self
            .decisions
            .iter()
            .filter(|d| !answered.contains(&d.id))
            .collect();

        if open.is_empty() {
            return div().id(self.id).into_any_element();
        }

        let index = cur_id
            .as_ref()
            .and_then(|cid| open.iter().position(|d| &d.id == cid))
            .unwrap_or(0);
        let decision = open[index];
        let count = open.len();

        let waiting_label = if count == 1 {
            "1 decision waiting".to_owned()
        } else {
            format!("{count} decisions waiting")
        };

        if folded {
            let st_show = state.clone();
            return div()
                .id(self.id)
                .when_some(self.width, |s, w| s.w(w))
                .when(self.width.is_none(), |s| s.w_full())
                .font_family(font_family.clone())
                .p(px(4.))
                .rounded(px(look.tray_radius))
                .bg(look.tray)
                .child(
                    div()
                        .h(px(32.))
                        .pl(px(8.))
                        .pr(px(4.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .px(px(6.))
                                .rounded(px(look.badge_radius))
                                .bg(look.wait_bg)
                                .text_size(px(11.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.wait_fg)
                                .child("Needs you"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(waiting_label),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-show")))
                                .h(px(24.))
                                .px(px(8.))
                                .rounded(px(look.key_radius))
                                .hover(|s| s.bg(look.card).text_color(look.ink))
                                .cursor(CursorStyle::PointingHand)
                                .flex()
                                .items_center()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.text)
                                .on_click(move |_, _, cx| {
                                    st_show.update(cx, |st, cx| {
                                        st.folded = false;
                                        cx.notify();
                                    });
                                })
                                .child("Show"),
                        ),
                )
                .into_any_element();
        }

        let is_pick = decision.kind == DecisionKind::Pick;
        let is_narrow = self.width.is_some_and(|w| f32::from(w) <= NARROW_BP);
        let rows: Vec<DecisionRow> = if decision.kind == DecisionKind::Approval {
            vec![
                (
                    "approve".into(),
                    "Approve".into(),
                    None,
                    false,
                    Vec::new(),
                    DecisionAnswer::Approve,
                ),
                (
                    "decline".into(),
                    "Decline".into(),
                    None,
                    false,
                    Vec::new(),
                    DecisionAnswer::Decline,
                ),
            ]
        } else {
            decision
                .options
                .iter()
                .take(5)
                .map(|o| {
                    (
                        o.id.clone(),
                        o.title.clone(),
                        o.summary.clone(),
                        o.recommended,
                        o.blocks.clone(),
                        DecisionAnswer::Option(o.id.clone()),
                    )
                })
                .collect()
        };

        let next_id_after_answer = open
            .get(index + 1)
            .or_else(|| index.checked_sub(1).and_then(|i| open.get(i)))
            .map(|d| d.id.clone());

        let prev_id = open[(index + count - 1) % count].id.clone();
        let next_id = open[(index + 1) % count].id.clone();
        let st_prev = state.clone();
        let st_next = state.clone();
        let st_later = state.clone();
        let dec_id_later = decision.id.clone();
        let on_later = self.on_later.clone();

        let header = div()
            .h(px(32.))
            .pl(px(8.))
            .pr(px(4.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_none()
                    .px(px(6.))
                    .rounded(px(look.badge_radius))
                    .bg(look.wait_bg)
                    .text_size(px(11.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.wait_fg)
                    .child("Needs you"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.))
                    .text_color(look.muted)
                    .child(decision.task.clone().unwrap_or_default()),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .when(count > 1, |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(
                                    div()
                                        .id(SharedString::from(format!("{id_str}-prev")))
                                        .size(px(22.))
                                        .rounded(px(look.key_radius))
                                        .hover(|s| s.bg(look.card).text_color(look.ink))
                                        .cursor(CursorStyle::PointingHand)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_click(move |_, _, cx| {
                                            st_prev.update(cx, |st, cx| {
                                                st.current_id = Some(prev_id.clone());
                                                cx.notify();
                                            });
                                        })
                                        .child(
                                            svg()
                                                .path("icons/chevron-left.svg")
                                                .size(px(12.))
                                                .text_color(look.muted),
                                        ),
                                )
                                .child(format!("{} of {}", index + 1, count))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("{id_str}-next")))
                                        .size(px(22.))
                                        .rounded(px(look.key_radius))
                                        .hover(|s| s.bg(look.card).text_color(look.ink))
                                        .cursor(CursorStyle::PointingHand)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_click(move |_, _, cx| {
                                            st_next.update(cx, |st, cx| {
                                                st.current_id = Some(next_id.clone());
                                                cx.notify();
                                            });
                                        })
                                        .child(
                                            svg()
                                                .path("icons/chevron-right.svg")
                                                .size(px(12.))
                                                .text_color(look.muted),
                                        ),
                                ),
                        )
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-later")))
                            .h(px(24.))
                            .px(px(8.))
                            .rounded(px(look.key_radius))
                            .hover(|s| s.bg(look.card).text_color(look.ink))
                            .cursor(CursorStyle::PointingHand)
                            .flex()
                            .items_center()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.text)
                            .on_click(move |_, window, cx| {
                                st_later.update(cx, |st, cx| {
                                    st.folded = true;
                                    cx.notify();
                                });
                                if let Some(cb) = &on_later {
                                    cb(&dec_id_later, window, cx);
                                }
                            })
                            .child("Later"),
                    ),
            );

        let facts_el = if !decision.facts.is_empty() {
            Some(
                div()
                    .pt(px(2.))
                    .px(px(6.))
                    .pb(px(4.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(decision.facts.iter().take(3).map(|fact| {
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(12.))
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .child(
                                div()
                                    .w(px(64.))
                                    .flex_none()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_color(look.muted)
                                    .child(fact.label.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(look.ink)
                                    .child(fact.value.clone()),
                            )
                    })),
            )
        } else {
            None
        };

        let on_decide = self.on_decide.clone();
        let dec_id = decision.id.clone();

        let options_el: AnyElement =
            if is_pick && !is_narrow {
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .gap(px(4.))
                    .children(rows.iter().enumerate().map(
                        |(i, (_, title, _, rec, blocks, ans))| {
                            let st = state.clone();
                            let cb = on_decide.clone();
                            let did = dec_id.clone();
                            let ans = ans.clone();
                            let next_after = next_id_after_answer.clone();
                            div()
                                .id((SharedString::from(format!("{id_str}-tile")), i))
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .p(px(4.))
                                .rounded(tile_radius)
                                .hover(|s| s.bg(look.fill))
                                .cursor(CursorStyle::PointingHand)
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .on_click(move |_, window, cx| {
                                    st.update(cx, |s, cx| {
                                        s.answered.push(did.clone());
                                        s.current_id = next_after.clone();
                                        cx.notify();
                                    });
                                    if let Some(cb) = &cb {
                                        cb(&did, ans.clone(), window, cx);
                                    }
                                })
                                .child(
                                    div()
                                        .relative()
                                        .w_full()
                                        .h(px(104.))
                                        .p(px(6.))
                                        .rounded(px(7.))
                                        .bg(look.well)
                                        .border_1()
                                        .border_color(look.line)
                                        .child(render_wireframe(blocks, &look, false)),
                                )
                                .when(*rec, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .top(px(10.))
                                            .right(px(10.))
                                            .px(px(6.))
                                            .rounded(px(look.badge_radius))
                                            .bg(look.card)
                                            .shadow(look.shadow_key.clone())
                                            .text_size(px(11.))
                                            .line_height(px(18.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.muted)
                                            .child("Recommended"),
                                    )
                                })
                                .child(
                                    div()
                                        .px(px(2.))
                                        .pb(px(2.))
                                        .flex()
                                        .items_start()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .size(px(20.))
                                                .flex_none()
                                                .rounded(px(look.key_radius))
                                                .bg(look.fill)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.muted)
                                                .child((i + 1).to_string()),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(px(13.))
                                                .line_height(px(20.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(title.clone()),
                                        ),
                                )
                        },
                    ))
                    .into_any_element()
            } else {
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .children(rows.iter().enumerate().map(
                        |(i, (_, title, summary, rec, blocks, ans))| {
                            let st = state.clone();
                            let cb = on_decide.clone();
                            let did = dec_id.clone();
                            let ans = ans.clone();
                            let next_after = next_id_after_answer.clone();
                            div()
                                .id((SharedString::from(format!("{id_str}-opt")), i))
                                .w_full()
                                .min_h(px(36.))
                                .py(px(4.))
                                .pl(px(6.))
                                .pr(px(8.))
                                .rounded(px(look.row_radius))
                                .hover(|s| s.bg(look.fill))
                                .cursor(CursorStyle::PointingHand)
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .on_click(move |_, window, cx| {
                                    st.update(cx, |s, cx| {
                                        s.answered.push(did.clone());
                                        s.current_id = next_after.clone();
                                        cx.notify();
                                    });
                                    if let Some(cb) = &cb {
                                        cb(&did, ans.clone(), window, cx);
                                    }
                                })
                                .child(
                                    div()
                                        .size(px(22.))
                                        .flex_none()
                                        .rounded(px(look.key_radius))
                                        .bg(look.fill)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.muted)
                                        .child((i + 1).to_string()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .line_height(px(20.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(title.clone()),
                                        )
                                        .when_some(summary.clone(), |el, sum| {
                                            el.child(
                                                div()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .text_size(px(12.))
                                                    .line_height(px(16.))
                                                    .text_color(look.muted)
                                                    .child(sum),
                                            )
                                        }),
                                )
                                .when(*rec, |el| {
                                    el.child(
                                        div()
                                            .flex_none()
                                            .px(px(6.))
                                            .rounded(px(look.badge_radius))
                                            .bg(look.fill)
                                            .text_size(px(11.))
                                            .line_height(px(18.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.muted)
                                            .child("Recommended"),
                                    )
                                })
                                .when(is_pick && is_narrow && !blocks.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .w(px(54.))
                                            .h(px(36.))
                                            .flex_none()
                                            .p(px(3.))
                                            .rounded(px(6.))
                                            .bg(look.well)
                                            .border_1()
                                            .border_color(look.line)
                                            .child(render_wireframe(blocks, &look, true)),
                                    )
                                })
                        },
                    ))
                    .into_any_element()
            };

        let own_row = div()
            .w_full()
            .min_h(px(36.))
            .py(px(4.))
            .px(px(6.))
            .rounded(px(look.row_radius))
            .hover(|s| s.bg(look.well))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .size(px(22.))
                    .flex_none()
                    .rounded(px(look.key_radius))
                    .bg(look.fill)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .child((rows.len() + 1).to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.))
                    .text_color(look.placeholder)
                    .child("Something else…"),
            );

        let root = div()
            .id(self.id)
            .when_some(self.width, |s, w| s.w(w))
            .when(self.width.is_none(), |s| s.w_full())
            .font_family(font_family.clone())
            .p(px(4.))
            .rounded(px(look.tray_radius))
            .bg(look.tray)
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .w_full()
                    .p(px(6.))
                    .rounded(px(look.body_radius))
                    .bg(look.surface)
                    .shadow(look.shadow_card.clone())
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .pt(px(4.))
                            .px(px(6.))
                            .pb(px(2.))
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(decision.question.clone()),
                    )
                    .when_some(facts_el, |el, f| el.child(f))
                    .child(options_el)
                    .child(own_row),
            );

        A11yLabel::with_role(root, Role::Group, Some(decision.question.clone())).into_any_element()
    }
}
