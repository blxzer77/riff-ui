//! riff-uiux `ProgressTracker`: onboarding checklist card with a progress bar
//! backed by `gpui-base::Progress`, circular checkmarks, struck-through done
//! steps, optional app icons, and optional auto-play demo stepping.

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::Progress as BaseProgress;
use gpui_kit::{
    AnyElement, App, Bounds, Context, Corners, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Task, Window, canvas, div, point, prelude::FluentBuilder as _, px, quad, relative,
    size, svg,
};

use crate::button::ButtonIcon;
use crate::paint::{self, Scale};
use crate::theme::RiffTheme;
use style::{
    BAR_HEIGHT, BAR_MARGIN_BOTTOM, BAR_MARGIN_TOP, BAR_MARGIN_X, CARD_PAD_BOTTOM, CARD_PAD_TOP,
    CARD_PAD_X, CHECK_ICON_SIZE, CHECK_SIZE, COUNT_FONT_SIZE, HEAD_GAP, HEAD_PAD_X, ICON_SIZE,
    LIST_GAP, Look, MAX_WIDTH, STEP_FONT_SIZE, STEP_GAP, STEP_LINE_HEIGHT, STEP_PAD_X, STEP_PAD_Y,
    TITLE_FONT_SIZE, TITLE_LINE_HEIGHT,
};

pub type ProgressChangeHandler = Rc<dyn Fn(&[ProgressStep], &mut Window, &mut App) + 'static>;

/// One checklist step in a [`ProgressTracker`].
#[derive(Clone)]
pub struct ProgressStep {
    pub id: SharedString,
    pub label: SharedString,
    pub done: bool,
    pub icon: Option<ButtonIcon>,
}

impl ProgressStep {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            done: false,
            icon: None,
        }
    }

    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }

    pub fn icon(mut self, icon: impl Into<ButtonIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ProgressTrackerPin {
    pub hover_step: Option<usize>,
    pub hover_all: bool,
    pub focus_step: Option<usize>,
}

struct TrackerState {
    done_ids: HashSet<SharedString>,
    seen_ids: HashSet<SharedString>,
    initialized: bool,
    playing: bool,
    hovered_step: Option<usize>,
    _play_task: Option<Task<()>>,
}

impl TrackerState {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            done_ids: HashSet::new(),
            seen_ids: HashSet::new(),
            initialized: false,
            playing: false,
            hovered_step: None,
            _play_task: None,
        }
    }

    fn sync_steps(&mut self, steps: &[ProgressStep], auto_play: bool) {
        if !self.initialized {
            self.initialized = true;
            self.playing = auto_play;
            for step in steps {
                self.seen_ids.insert(step.id.clone());
                if step.done {
                    self.done_ids.insert(step.id.clone());
                }
            }
            return;
        }
        for step in steps {
            if self.seen_ids.insert(step.id.clone()) && step.done {
                self.done_ids.insert(step.id.clone());
            }
        }
    }
}

/// Onboarding checklist card matching riff-uiux's `ProgressTracker`.
#[derive(IntoElement)]
pub struct ProgressTracker {
    id: ElementId,
    title: SharedString,
    steps: Vec<ProgressStep>,
    auto_play: bool,
    interval: Duration,
    width: Option<Pixels>,
    on_change: Option<ProgressChangeHandler>,
    pin: ProgressTrackerPin,
}

impl ProgressTracker {
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = ProgressStep>) -> Self {
        Self {
            id: id.into(),
            title: "Getting started".into(),
            steps: steps.into_iter().collect(),
            auto_play: false,
            interval: Duration::from_millis(2200),
            width: None,
            on_change: None,
            pin: ProgressTrackerPin::default(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn auto_play(mut self, auto_play: bool) -> Self {
        self.auto_play = auto_play;
        self
    }

    pub fn interval(mut self, interval: Duration) -> Self {
        self.interval = interval;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&[ProgressStep], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn pin(mut self, pin: ProgressTrackerPin) -> Self {
        self.pin = pin;
        self
    }
}

fn paint_tick(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 24.;
    let sy = bounds.size.height / 24.;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);
    let mut b = PathBuilder::stroke(sx * 2.4);
    b.move_to(p(6.5, 12.5));
    b.line_to(p(10., 16.));
    b.line_to(p(17.5, 8.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_check_circle(
    bounds: Bounds<Pixels>,
    checked: bool,
    ring_color: Hsla,
    fill_color: Hsla,
    tick_color: Hsla,
    window: &mut Window,
) {
    let r = bounds.size.width / 2.;
    if checked {
        paint::paint_rounded(bounds, r, fill_color, window);
        let inset = (bounds.size.width - CHECK_ICON_SIZE) / 2.;
        let tick_bounds = Bounds::new(
            bounds.origin + point(inset, inset),
            size(CHECK_ICON_SIZE, CHECK_ICON_SIZE),
        );
        paint_tick(tick_bounds, tick_color, window);
    } else {
        window.paint_quad(quad(
            bounds,
            Corners::all(r),
            Hsla::transparent_black(),
            gpui_kit::Edges::all(px(1.5)),
            ring_color,
            gpui_kit::BorderStyle::Solid,
        ));
    }
}

impl RenderOnce for ProgressTracker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::from_theme(&theme);
        let state_entity: Entity<TrackerState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| TrackerState::new(cx));

        let steps_rc = Rc::new(self.steps.clone());
        let interval = self.interval;
        let auto_play = self.auto_play;

        let (done_ids, hovered_step) = state_entity.update(cx, |s, cx| {
            s.sync_steps(&self.steps, auto_play);
            if s.playing && s._play_task.is_none() && !self.steps.is_empty() {
                let steps_play = steps_rc.clone();
                let open_id = steps_play
                    .iter()
                    .find(|st| !s.done_ids.contains(&st.id))
                    .map(|st| st.id.clone());
                let wait = if open_id.is_some() {
                    interval
                } else {
                    interval * 2
                };
                s._play_task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(wait).await;
                    let _ = this.update(cx, |s, cx| {
                        s._play_task = None;
                        if !s.playing {
                            return;
                        }
                        if let Some(id) = open_id {
                            s.done_ids.insert(id);
                        } else {
                            s.done_ids = steps_play
                                .iter()
                                .filter(|st| st.done)
                                .map(|st| st.id.clone())
                                .collect();
                        }
                        cx.notify();
                    });
                }));
            }
            (s.done_ids.clone(), s.hovered_step)
        });

        let total = self.steps.len();
        let count = self
            .steps
            .iter()
            .filter(|s| done_ids.contains(&s.id))
            .count();
        let pct = if total > 0 {
            (count as f32 / total as f32) * 100.
        } else {
            0.
        };
        let count_label = format!(
            "{}/{}",
            paint::format_grouped(count as u64),
            paint::format_grouped(total as u64)
        );

        let title_el = paint::tracked_text_el(
            self.title.clone(),
            theme.font_family.clone(),
            TITLE_FONT_SIZE,
            TITLE_LINE_HEIGHT,
            FontWeight::MEDIUM,
            paint::tracking(TITLE_FONT_SIZE),
            look.ink,
            window,
        );

        let count_el = {
            let mut f = gpui_kit::font(theme.font_family.clone());
            f.weight = FontWeight::NORMAL;
            f.features = paint::tabular_figures();
            let text: SharedString = count_label.into();
            let run = gpui_kit::TextRun {
                len: text.len(),
                font: f,
                color: look.muted,
                ..Default::default()
            };
            let line = window
                .text_system()
                .shape_line(text, COUNT_FONT_SIZE, &[run], None);
            let w = line.width;
            let line_rc = std::sync::Arc::new(line);
            let fg = look.muted;
            div().flex_none().w(w).h(TITLE_LINE_HEIGHT).child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, _| {
                        let ascent = line_rc.ascent.round();
                        let descent = line_rc.descent.round();
                        let box_h = ascent + descent;
                        let baseline = bounds.top() + (bounds.size.height - box_h) * 0.5 + ascent;
                        let sf = window.scale_factor();
                        let snapped = px((baseline.as_f32() * sf + 0.5).floor() / sf);
                        let taps = [paint::Tap {
                            offset: Point::default(),
                            weight: 1.,
                        }];
                        paint::paint_text_tracked(
                            &line_rc,
                            point(bounds.left(), snapped),
                            COUNT_FONT_SIZE,
                            px(0.),
                            fg,
                            Scale {
                                center: bounds.center(),
                                factor: 1.,
                            },
                            &taps,
                            window,
                        );
                    },
                )
                .size_full(),
            )
        };

        let head = div()
            .px(HEAD_PAD_X)
            .flex()
            .items_center()
            .justify_between()
            .gap(HEAD_GAP)
            .child(div().min_w_0().overflow_hidden().child(title_el))
            .child(count_el);

        let progress_bar = BaseProgress::new((self.id.clone(), "bar"))
            .value(pct)
            .accessibility_label(self.title.clone())
            .relative()
            .h(BAR_HEIGHT)
            .mt(BAR_MARGIN_TOP)
            .mb(BAR_MARGIN_BOTTOM)
            .mx(BAR_MARGIN_X)
            .rounded_full()
            .bg(look.track)
            .overflow_hidden()
            .child(
                div()
                    .h_full()
                    .w(relative((pct / 100.).clamp(0., 1.)))
                    .rounded_full()
                    .bg(look.ink),
            );

        let rows: Vec<AnyElement> = self
            .steps
            .iter()
            .enumerate()
            .map(|(idx, step)| {
                let checked = done_ids.contains(&step.id);
                let is_hovered = hovered_step == Some(idx)
                    || self.pin.hover_all
                    || self.pin.hover_step == Some(idx);
                let is_focused = self.pin.focus_step == Some(idx);
                let row_bg = if is_hovered {
                    look.hover
                } else {
                    Hsla::transparent_black()
                };
                let label_col = if checked { look.muted } else { look.ink };
                let ring_col = look.ring;
                let primary_col = look.primary;
                let on_primary_col = look.on_primary;
                let step_r = look.step_radius;
                let focus_col = look.focus;
                let step_id = step.id.clone();
                let st_h = state_entity.clone();
                let st_c = state_entity.clone();
                let steps_cb = steps_rc.clone();
                let on_change = self.on_change.clone();

                let label_text = if step.label.is_empty() {
                    SharedString::from("\u{00a0}")
                } else {
                    step.label.clone()
                };

                // Measure label width so strikethrough spans only the text (not trailing empty space).
                let text_w = {
                    let mut f = gpui_kit::font(theme.font_family.clone());
                    f.weight = FontWeight::NORMAL;
                    let run = gpui_kit::TextRun {
                        len: label_text.len(),
                        font: f,
                        color: label_col,
                        ..Default::default()
                    };
                    window
                        .text_system()
                        .shape_line(label_text.clone(), STEP_FONT_SIZE, &[run], None)
                        .width
                };

                let label_el = div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(STEP_FONT_SIZE)
                    .line_height(STEP_LINE_HEIGHT)
                    .text_color(label_col)
                    .child(label_text)
                    .when(checked, |d| {
                        d.child(
                            div().absolute().inset_0().child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        let strike_w = text_w.min(bounds.size.width);
                                        let y = bounds.top() + bounds.size.height * 0.56;
                                        window.paint_quad(quad(
                                            Bounds::new(
                                                point(bounds.left(), y),
                                                size(strike_w, px(1.5)),
                                            ),
                                            Corners::default(),
                                            label_col,
                                            gpui_kit::Edges::all(px(0.)),
                                            Hsla::transparent_black(),
                                            gpui_kit::BorderStyle::Solid,
                                        ));
                                    },
                                )
                                .size_full(),
                            ),
                        )
                    });

                div()
                    .id(SharedString::from(format!("{}-step-{idx}", self.id)))
                    .role(Role::CheckBox)
                    .aria_toggled(if checked {
                        gpui_kit::Toggled::True
                    } else {
                        gpui_kit::Toggled::False
                    })
                    .relative()
                    .w_full()
                    .py(STEP_PAD_Y)
                    .px(STEP_PAD_X)
                    .flex()
                    .items_center()
                    .gap(STEP_GAP)
                    .rounded(step_r)
                    .bg(row_bg)
                    .cursor_pointer()
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            let next = if *h {
                                Some(idx)
                            } else if s.hovered_step == Some(idx) {
                                None
                            } else {
                                s.hovered_step
                            };
                            if s.hovered_step != next {
                                s.hovered_step = next;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let next_steps = st_c.update(cx, |s, cx| {
                            s.playing = false;
                            s._play_task = None;
                            if !s.done_ids.remove(&step_id) {
                                s.done_ids.insert(step_id.clone());
                            }
                            cx.notify();
                            steps_cb
                                .iter()
                                .map(|st| ProgressStep {
                                    done: s.done_ids.contains(&st.id),
                                    ..st.clone()
                                })
                                .collect::<Vec<_>>()
                        });
                        if let Some(cb) = &on_change {
                            cb(&next_steps, window, cx);
                        }
                    })
                    .child(
                        div().flex_none().size(CHECK_SIZE).child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    paint_check_circle(
                                        bounds,
                                        checked,
                                        ring_col,
                                        primary_col,
                                        on_primary_col,
                                        window,
                                    );
                                },
                            )
                            .size_full(),
                        ),
                    )
                    .child(label_el)
                    .when_some(step.icon.clone(), |d, icon| {
                        d.child(
                            div()
                                .flex_none()
                                .size(ICON_SIZE)
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(checked, |d| d.opacity(0.45))
                                .child(svg().path(icon.0).size(ICON_SIZE).text_color(look.ink)),
                        )
                    })
                    .when(is_focused, |d| {
                        d.child(
                            div().absolute().inset_0().child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        let inner = bounds.dilate(px(-4.));
                                        paint::paint_focus_ring(
                                            inner,
                                            (step_r - px(2.)).max(px(0.)),
                                            focus_col,
                                            Scale {
                                                center: bounds.center(),
                                                factor: 1.,
                                            },
                                            window,
                                        );
                                    },
                                )
                                .size_full(),
                            ),
                        )
                    })
                    .into_any_element()
            })
            .collect();

        let st_down = state_entity.clone();
        let st_key = state_entity.clone();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.max_w(MAX_WIDTH))
            .pt(CARD_PAD_TOP)
            .px(CARD_PAD_X)
            .pb(CARD_PAD_BOTTOM)
            .rounded(look.card_radius)
            .bg(look.card)
            .border_1()
            .border_color(look.line)
            .shadow(look.shadows)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                st_down.update(cx, |s, _| {
                    s.playing = false;
                    s._play_task = None;
                });
            })
            .on_key_down(move |_: &KeyDownEvent, _, cx| {
                st_key.update(cx, |s, _| {
                    s.playing = false;
                    s._play_task = None;
                });
            })
            .child(head)
            .child(progress_bar)
            .child(div().flex().flex_col().gap(LIST_GAP).children(rows))
    }
}
