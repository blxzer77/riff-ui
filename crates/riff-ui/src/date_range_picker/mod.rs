//! riff-uiux `DateRangePicker`: trigger + floating tray housing preset sidebar,
//! dual-month calendar with range & hover-preview bands, comparison period band
//! (`Previous` / `Year` / `Off`), summary count, and Cancel/Apply actions.

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::{LayoutDirection, Transition, transition};
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Corners, CursorStyle, DispatchPhase, Element,
    ElementId, Entity, FocusHandle, FontWeight, GlobalElementId, Hitbox, HitboxBehavior, Hsla,
    InspectorElementId, InteractiveElement as _, IntoElement, KeyDownEvent, LayoutId, MouseButton,
    MouseDownEvent, ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, quad, size, svg,
};

use crate::civil::{CivilDate, approximate_today, month_weeks_sparse, weekday_short_headers};
use crate::overlay::{self, OverlayAlign, OverlaySide, PlaceOptions};
use crate::paint::{self, Scale, tabular_figures};
use crate::theme::RiffTheme;
pub use style::CompareMode;
use style::{
    COMPACT_WIDTH, DAY_SIZE, DRIFT, DateRangeLook, ENTER_DURATION, PANEL_WIDTH, PILL_DURATION,
    PRESETS_WIDTH, VIEWPORT_MARGIN,
};

/// Inclusive `[start, end]` calendar date span.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DateRange {
    pub start: CivilDate,
    pub end: CivilDate,
}

impl DateRange {
    /// Normalizes order so `start <= end`.
    pub fn normalized(start: CivilDate, end: CivilDate) -> Self {
        if start <= end {
            Self { start, end }
        } else {
            Self {
                start: end,
                end: start,
            }
        }
    }

    /// Computes comparison span (`Previous` period or `Year` ago).
    pub fn comparison(self, mode: CompareMode) -> Option<Self> {
        match mode {
            CompareMode::Off => None,
            CompareMode::Previous => {
                let len = self.start.span_days(self.end) as i32;
                Some(Self {
                    start: self.start.add_days(-len),
                    end: self.start.add_days(-1),
                })
            }
            CompareMode::Year => Some(Self {
                start: self.start.add_months(-12),
                end: self.end.add_months(-12),
            }),
        }
    }

    /// Formats `"Nov 1 – Nov 30, 2026"` or `"Nov 30, 2026"` when `start == end`.
    pub fn format(self) -> String {
        if self.start == self.end {
            self.start.format_short_year()
        } else if self.start.year == self.end.year {
            format!(
                "{} – {}",
                self.start.format_short_no_year(),
                self.end.format_short_year()
            )
        } else {
            format!(
                "{} – {}",
                self.start.format_short_year(),
                self.end.format_short_year()
            )
        }
    }
}

/// Named range preset shown in the sidebar.
#[derive(Clone)]
pub struct DateRangePreset {
    pub id: SharedString,
    pub label: SharedString,
    pub range: Rc<dyn Fn(CivilDate) -> DateRange>,
}

/// Standard 8 analytics presets (`Today` … `Year to date`).
pub fn default_presets() -> Vec<DateRangePreset> {
    vec![
        DateRangePreset {
            id: "today".into(),
            label: "Today".into(),
            range: Rc::new(|t| DateRange { start: t, end: t }),
        },
        DateRangePreset {
            id: "yesterday".into(),
            label: "Yesterday".into(),
            range: Rc::new(|t| {
                let y = t.add_days(-1);
                DateRange { start: y, end: y }
            }),
        },
        DateRangePreset {
            id: "7d".into(),
            label: "Last 7 days".into(),
            range: Rc::new(|t| DateRange {
                start: t.add_days(-6),
                end: t,
            }),
        },
        DateRangePreset {
            id: "30d".into(),
            label: "Last 30 days".into(),
            range: Rc::new(|t| DateRange {
                start: t.add_days(-29),
                end: t,
            }),
        },
        DateRangePreset {
            id: "this_month".into(),
            label: "This month".into(),
            range: Rc::new(|t| DateRange {
                start: t.start_of_month(),
                end: t,
            }),
        },
        DateRangePreset {
            id: "last_month".into(),
            label: "Last month".into(),
            range: Rc::new(|t| {
                let prev = t.start_of_month().add_days(-1);
                DateRange {
                    start: prev.start_of_month(),
                    end: prev,
                }
            }),
        },
        DateRangePreset {
            id: "quarter".into(),
            label: "This quarter".into(),
            range: Rc::new(|t| DateRange {
                start: t.start_of_quarter(),
                end: t,
            }),
        },
        DateRangePreset {
            id: "ytd".into(),
            label: "Year to date".into(),
            range: Rc::new(|t| DateRange {
                start: t.start_of_year(),
                end: t,
            }),
        },
    ]
}

/// Pinned visual state used by riff-story.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateRangePinState {
    pub hovered: bool,
    pub open: bool,
}

type ChangeCb = Rc<dyn Fn(DateRange, Option<DateRange>, CompareMode, &mut Window, &mut App)>;

/// Dual-calendar period picker with presets and comparison band.
#[derive(IntoElement)]
pub struct DateRangePicker {
    id: ElementId,
    value: Option<DateRange>,
    default_value: Option<DateRange>,
    presets: Option<Vec<DateRangePreset>>,
    compare: bool,
    default_compare: CompareMode,
    week_starts_on: u8,
    min: Option<CivilDate>,
    max: Option<CivilDate>,
    today: Option<CivilDate>,
    default_open: bool,
    open: Option<bool>,
    inline: bool,
    panel_width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeCb>,
    pin_state: Option<DateRangePinState>,
    freeze_at: Option<Duration>,
}

struct DrpController {
    focus_handle: FocusHandle,
    initialized: bool,
    own_range: DateRange,
    draft_start: CivilDate,
    draft_end: Option<CivilDate>,
    hover_day: Option<CivilDate>,
    compare_mode: CompareMode,
    draft_compare: CompareMode,
    left_month: CivilDate,
    open: bool,
    open_since: Option<Instant>,
    hovered: bool,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    presets_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    preset_row_bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
    seg_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    seg_btn_bounds: Rc<RefCell<[Option<Bounds<Pixels>>; 3]>>,
}

impl DateRangePicker {
    /// Creates a new date range picker.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            default_value: None,
            presets: None,
            compare: true,
            default_compare: CompareMode::Previous,
            week_starts_on: 1,
            min: None,
            max: None,
            today: None,
            default_open: false,
            open: None,
            inline: false,
            panel_width: None,
            accessibility_label: None,
            on_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    /// Controlled active range.
    pub fn value(mut self, range: DateRange) -> Self {
        self.value = Some(range);
        self
    }

    /// Starting range when uncontrolled (default: last 30 days ending at `today`).
    pub fn default_value(mut self, range: DateRange) -> Self {
        self.default_value = Some(range);
        self
    }

    /// Custom presets sidebar entries.
    pub fn presets(mut self, presets: Vec<DateRangePreset>) -> Self {
        self.presets = Some(presets);
        self
    }

    /// Shows the comparison toggle & comparison period band (default `true`).
    pub fn compare(mut self, enabled: bool) -> Self {
        self.compare = enabled;
        self
    }

    /// Initial comparison mode (`Previous` by default).
    pub fn default_compare(mut self, mode: CompareMode) -> Self {
        self.default_compare = mode;
        self
    }

    /// First weekday column (`0` = Sunday, `1` = Monday default).
    pub fn week_starts_on(mut self, day: u8) -> Self {
        self.week_starts_on = day % 7;
        self
    }

    /// Earliest selectable date.
    pub fn min(mut self, min: CivilDate) -> Self {
        self.min = Some(min);
        self
    }

    /// Latest selectable date (defaults to `today`).
    pub fn max(mut self, max: CivilDate) -> Self {
        self.max = Some(max);
        self
    }

    /// Reference day for presets and `max` default.
    pub fn today(mut self, today: CivilDate) -> Self {
        self.today = Some(today);
        self
    }

    /// Opens the dialog immediately on first render.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Controlled open state.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    #[doc(hidden)]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /// Overrides the floating panel width (defaults to `652px`; `<600px` uses compact single-month layout).
    pub fn panel_width(mut self, width: Pixels) -> Self {
        self.panel_width = Some(width);
        self
    }

    /// Accessible name on the trigger.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Invoked when `Apply` is clicked.
    pub fn on_change(
        mut self,
        f: impl Fn(DateRange, Option<DateRange>, CompareMode, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: DateRangePinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    #[doc(hidden)]
    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

fn day_btn_key(base: &ElementId, mi: usize, w: usize, c: usize) -> ElementId {
    (
        base.clone(),
        SharedString::from(format!("drp-d-{mi}-{w}-{c}")),
    )
        .into()
}

fn preset_key(base: &ElementId, idx: usize) -> ElementId {
    (base.clone(), SharedString::from(format!("drp-pre-{idx}"))).into()
}

impl RenderOnce for DateRangePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = DateRangeLook::from_theme(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let today = self.today.unwrap_or_else(approximate_today);
        let max_date = self.max.or(Some(today));
        let presets = self.presets.unwrap_or_else(default_presets);
        let fallback_range = DateRange {
            start: today.add_days(-29),
            end: today,
        };
        let def_range = self.default_value.unwrap_or(fallback_range);
        let def_compare = if self.compare {
            self.default_compare
        } else {
            CompareMode::Off
        };
        let def_open = self.default_open;

        let ctrl_entity = window.use_keyed_state(self.id.clone(), cx, |_, cx| DrpController {
            focus_handle: cx.focus_handle().tab_stop(true),
            initialized: false,
            own_range: def_range,
            draft_start: def_range.start,
            draft_end: Some(def_range.end),
            hover_day: None,
            compare_mode: def_compare,
            draft_compare: def_compare,
            left_month: def_range.end.start_of_month().add_months(-1),
            open: def_open,
            open_since: None,
            hovered: false,
            trigger_bounds: Rc::new(Cell::new(Bounds::default())),
            presets_bounds: Rc::new(Cell::new(None)),
            preset_row_bounds: Rc::new(RefCell::new(vec![None; presets.len()])),
            seg_bounds: Rc::new(Cell::new(None)),
            seg_btn_bounds: Rc::new(RefCell::new([None, None, None])),
        });

        let (
            trigger_focus,
            own_range,
            draft_start,
            draft_end,
            hover_day,
            compare_mode,
            draft_compare,
            left_month,
            state_open,
            open_since,
            hovered,
            trigger_bounds,
            presets_bounds,
            preset_row_bounds,
            seg_bounds,
            seg_btn_bounds,
        ) = ctrl_entity.update(cx, |ctrl, _| {
            if !ctrl.initialized {
                ctrl.own_range = def_range;
                ctrl.draft_start = def_range.start;
                ctrl.draft_end = Some(def_range.end);
                ctrl.compare_mode = def_compare;
                ctrl.draft_compare = def_compare;
                ctrl.left_month = def_range.end.start_of_month().add_months(-1);
                ctrl.open = def_open;
                ctrl.initialized = true;
            }
            ctrl.preset_row_bounds
                .borrow_mut()
                .resize(presets.len(), None);
            (
                ctrl.focus_handle.clone(),
                ctrl.own_range,
                ctrl.draft_start,
                ctrl.draft_end,
                ctrl.hover_day,
                ctrl.compare_mode,
                ctrl.draft_compare,
                ctrl.left_month,
                ctrl.open,
                ctrl.open_since,
                ctrl.hovered,
                ctrl.trigger_bounds.clone(),
                ctrl.presets_bounds.clone(),
                ctrl.preset_row_bounds.clone(),
                ctrl.seg_bounds.clone(),
                ctrl.seg_btn_bounds.clone(),
            )
        });

        let is_controlled = self.value.is_some();
        let active_range = self.value.unwrap_or(own_range);
        let active_compare_range = if self.compare {
            active_range.comparison(compare_mode)
        } else {
            None
        };
        let is_open = self.open.unwrap_or(state_open) || self.pin_state.is_some_and(|p| p.open);
        let trig_hovered = hovered || self.pin_state.is_some_and(|p| p.hovered);
        let trig_focused = trigger_focus.is_focused(window) && window.last_input_was_keyboard();

        let enter_t = if !is_open || frozen || reduce_motion {
            1.
        } else if let Some(since) = open_since {
            let p = (since.elapsed().as_secs_f32() / ENTER_DURATION.as_secs_f32()).clamp(0., 1.);
            if p < 1. {
                window.request_animation_frame();
            }
            1. - (1. - p).powi(3)
        } else {
            1.
        };

        let chevron_rot = if frozen || reduce_motion {
            if is_open { 1. } else { 0. }
        } else {
            transition(
                (self.id.clone(), "drp-chev"),
                if is_open { 1. } else { 0. },
                Transition::new(Duration::from_millis(260)).easing(theme.ease.clone()),
                window,
                cx,
            )
        };

        let trig_bg = look.surface;
        let trig_edge = if trig_hovered {
            look.line_hover
        } else {
            look.line
        };
        let trig_shadows = look.card_shadows.clone();
        let trig_radius = theme.radius + px(1.);
        let trig_focus_col = look.focus;
        let chev_col = look.muted;
        let ctrl_trig_h = ctrl_entity.clone();
        let ctrl_trig_c = ctrl_entity.clone();
        let ctrl_trig_k = ctrl_entity.clone();

        let trigger = div()
            .id((self.id.clone(), "trigger"))
            .role(Role::ComboBox)
            .aria_expanded(is_open)
            .relative()
            .min_h(px(38.))
            .py(px(5.))
            .pl(px(11.))
            .pr(px(9.))
            .flex()
            .flex_initial()
            .items_center()
            .gap(px(10.))
            .cursor(CursorStyle::PointingHand)
            .track_focus(&trigger_focus)
            .on_hover(move |over, _, cx| {
                ctrl_trig_h.update(cx, |s, cx| {
                    if s.hovered != *over {
                        s.hovered = *over;
                        cx.notify();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                ctrl_trig_c.update(cx, |s, cx| {
                    s.open = !s.open;
                    if s.open {
                        s.open_since = Some(Instant::now());
                        s.draft_start = active_range.start;
                        s.draft_end = Some(active_range.end);
                        s.draft_compare = s.compare_mode;
                        s.left_month = active_range.end.start_of_month().add_months(-1);
                    }
                    cx.notify();
                });
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    ctrl_trig_k.update(cx, |s, cx| {
                        if s.open {
                            cx.stop_propagation();
                            s.open = false;
                            cx.notify();
                        }
                    });
                }
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        paint::paint_box(
                            bounds,
                            trig_radius,
                            px(1.),
                            paint::Fill::Solid(trig_bg),
                            trig_edge,
                            &trig_shadows,
                            Scale {
                                center: bounds.center(),
                                factor: 1.,
                            },
                            false,
                            window,
                        );
                        if trig_focused {
                            paint::paint_focus_ring(
                                bounds,
                                trig_radius,
                                trig_focus_col,
                                Scale {
                                    center: bounds.center(),
                                    factor: 1.,
                                },
                                window,
                            );
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                svg()
                    .path("icons/calendar.svg")
                    .size(px(16.))
                    .flex_none()
                    .text_color(look.muted),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(18.2))
                            .text_color(look.ink)
                            .child(active_range.format()),
                    )
                    .when_some(active_compare_range, |d, cmp| {
                        d.child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.))
                                .line_height(px(16.8))
                                .text_color(look.muted)
                                .child(format!("vs. {}", cmp.format())),
                        )
                    }),
            )
            .child(
                div().size(px(16.)).flex_none().child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            paint_chevron(bounds, chevron_rot, chev_col, window);
                        },
                    )
                    .size_full(),
                ),
            )
            .into_any_element();

        let target_panel_w = self.panel_width.unwrap_or(PANEL_WIDTH);
        let is_compact = target_panel_w.as_f32() <= COMPACT_WIDTH;

        let popup = if is_open {
            let preview_range = match draft_end {
                Some(end) => DateRange::normalized(draft_start, end),
                None => DateRange::normalized(draft_start, hover_day.unwrap_or(draft_start)),
            };
            let matched_preset = if draft_end.is_some() {
                presets
                    .iter()
                    .position(|p| (p.range)(today) == preview_range)
            } else {
                None
            };
            let draft_cmp_range = if self.compare {
                preview_range.comparison(draft_compare)
            } else {
                None
            };

            let (pill_y, pill_h, has_pill) = match (matched_preset, presets_bounds.get()) {
                (Some(idx), Some(pb)) => {
                    if let Some(rb) = preset_row_bounds.borrow().get(idx).and_then(|x| *x) {
                        (
                            (rb.top() - pb.top()).as_f32(),
                            rb.size.height.as_f32(),
                            true,
                        )
                    } else {
                        (0., 0., false)
                    }
                }
                _ => (0., 0., false),
            };
            let (anim_py, anim_ph) = if !has_pill || frozen || reduce_motion {
                (pill_y, pill_h)
            } else {
                (
                    transition(
                        (self.id.clone(), "drp-pre-y"),
                        pill_y,
                        Transition::new(PILL_DURATION).easing(theme.ease.clone()),
                        window,
                        cx,
                    ),
                    transition(
                        (self.id.clone(), "drp-pre-h"),
                        pill_h,
                        Transition::new(PILL_DURATION).easing(theme.ease.clone()),
                        window,
                        cx,
                    ),
                )
            };

            let pb_pre = presets_bounds.clone();
            let pb_paint = presets_bounds.clone();
            let pr_paint = preset_row_bounds.clone();
            let pill_col = look.active;
            let pill_layer = canvas(
                move |bounds, _, _| {
                    pb_pre.set(Some(bounds));
                },
                move |bounds, _, window, _| {
                    let (gy, gh) = if has_pill && !frozen && !reduce_motion {
                        (anim_py, anim_ph)
                    } else if let (Some(idx), Some(pb)) = (matched_preset, pb_paint.get()) {
                        if let Some(rb) = pr_paint.borrow().get(idx).and_then(|x| *x) {
                            ((rb.top() - pb.top()).as_f32(), rb.size.height.as_f32())
                        } else {
                            return;
                        }
                    } else {
                        return;
                    };
                    if gh <= 0. {
                        return;
                    }
                    let q = Bounds::new(
                        point(bounds.left() + px(6.), bounds.top() + px(gy)),
                        size(bounds.size.width - px(12.), px(gh)),
                    );
                    window.paint_quad(quad(
                        q,
                        Corners::all(theme.radius_sm + px(1.)),
                        pill_col,
                        gpui_kit::Edges::all(px(0.)),
                        Hsla::transparent_black(),
                        gpui_kit::BorderStyle::Solid,
                    ));
                },
            )
            .absolute()
            .inset_0();

            let preset_els = presets.iter().enumerate().map(|(idx, preset)| {
                let is_sel = matched_preset == Some(idx);
                let ctrl_c = ctrl_entity.clone();
                let pr_pre = preset_row_bounds.clone();
                let range_fn = preset.range.clone();
                let range_val = (range_fn)(today);

                div()
                    .id(preset_key(&self.id, idx))
                    .role(Role::ListItem)
                    .relative()
                    .h(px(30.))
                    .px(px(10.))
                    .rounded(theme.radius_sm + px(1.))
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .text_color(if is_sel { look.ink } else { look.text })
                    .cursor(CursorStyle::PointingHand)
                    .when(!is_sel, |d| {
                        d.hover(|s| s.bg(look.hover).text_color(look.ink))
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        ctrl_c.update(cx, |s, cx| {
                            s.draft_start = range_val.start;
                            s.draft_end = Some(range_val.end);
                            s.hover_day = None;
                            s.left_month = range_val.end.start_of_month().add_months(-1);
                            cx.notify();
                        });
                    })
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                if let Ok(mut list) = pr_pre.try_borrow_mut()
                                    && idx < list.len()
                                {
                                    list[idx] = Some(bounds);
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(preset.label.clone()),
                    )
            });

            let months_to_show = if is_compact {
                vec![left_month.add_months(1)]
            } else {
                vec![left_month, left_month.add_months(1)]
            };
            let weekdays = weekday_short_headers(self.week_starts_on);

            let month_cols = months_to_show.into_iter().enumerate().map(|(mi, m)| {
                let weeks = month_weeks_sparse(m, self.week_starts_on);
                let month_end_day = m.end_of_month();

                let week_rows = weeks.into_iter().enumerate().map(|(wi, wk)| {
                    let cells = wk.into_iter().enumerate().map(|(ci, maybe_d)| {
                        let Some(d) = maybe_d else {
                            return div().size(DAY_SIZE).into_any_element();
                        };
                        let in_range = d >= preview_range.start && d <= preview_range.end;
                        let is_start = d == preview_range.start;
                        let is_end = d == preview_range.end;
                        let is_cmp_any = !in_range
                            && draft_cmp_range.is_some_and(|c| d >= c.start && d <= c.end);
                        let is_cmp_start = draft_cmp_range.is_some_and(|c| d == c.start);
                        let is_cmp_end = draft_cmp_range.is_some_and(|c| d == c.end);
                        let is_row_start = ci == 0 || d.day == 1;
                        let is_row_end = ci == 6 || d == month_end_day;
                        let disabled =
                            self.min.is_some_and(|lo| d < lo) || max_date.is_some_and(|hi| d > hi);
                        let is_today = d == today;

                        let band_col = if in_range {
                            if draft_end.is_none() {
                                look.band_preview
                            } else {
                                look.band
                            }
                        } else if is_cmp_any {
                            look.compare
                        } else {
                            Hsla::transparent_black()
                        };
                        let round_left = is_start || is_cmp_start || is_row_start;
                        let round_right = is_end || is_cmp_end || is_row_end;
                        let ctrl_dc = ctrl_entity.clone();
                        let ctrl_dh = ctrl_entity.clone();

                        let fg = if is_start || is_end {
                            look.on_accent
                        } else if disabled {
                            look.faint
                        } else {
                            look.ink
                        };

                        div()
                            .size(DAY_SIZE)
                            .relative()
                            .child(
                                div()
                                    .absolute()
                                    .top(px(2.))
                                    .bottom(px(2.))
                                    .left(if round_left { px(2.) } else { px(0.) })
                                    .right(if round_right { px(2.) } else { px(0.) })
                                    .when(round_left, |el| el.rounded_tl(px(9.)).rounded_bl(px(9.)))
                                    .when(round_right, |el| {
                                        el.rounded_tr(px(9.)).rounded_br(px(9.))
                                    })
                                    .bg(band_col),
                            )
                            .child(
                                div()
                                    .id(day_btn_key(&self.id, mi, wi, ci))
                                    .role(Role::Button)
                                    .relative()
                                    .size_full()
                                    .rounded(px(9.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.5))
                                    .font_weight(if is_start || is_end {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .font_features(tabular_figures())
                                    .text_color(fg)
                                    .when(is_start || is_end, |el| el.bg(look.accent))
                                    .when(
                                        !is_start && !is_end && (is_cmp_start || is_cmp_end),
                                        |el| el.border_1().border_color(look.compare_edge),
                                    )
                                    .when(!disabled, |el| {
                                        el.cursor(CursorStyle::PointingHand)
                                            .when(!is_start && !is_end && !in_range, |el| {
                                                el.hover(|s| s.bg(look.hover))
                                            })
                                            .on_hover(move |over, _, cx| {
                                                if *over {
                                                    ctrl_dh.update(cx, |s, cx| {
                                                        if s.draft_end.is_none()
                                                            && s.hover_day != Some(d)
                                                        {
                                                            s.hover_day = Some(d);
                                                            cx.notify();
                                                        }
                                                    });
                                                }
                                            })
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(move |_, _, cx| {
                                                ctrl_dc.update(cx, |s, cx| {
                                                    if s.draft_end.is_some() {
                                                        s.draft_start = d;
                                                        s.draft_end = None;
                                                        s.hover_day = Some(d);
                                                    } else {
                                                        let norm =
                                                            DateRange::normalized(s.draft_start, d);
                                                        s.draft_start = norm.start;
                                                        s.draft_end = Some(norm.end);
                                                        s.hover_day = None;
                                                    }
                                                    cx.notify();
                                                });
                                            })
                                    })
                                    .child(format!("{}", d.day))
                                    .when(is_today, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .bottom(px(4.))
                                                .left_1_2()
                                                .ml(px(-1.5))
                                                .size(px(3.))
                                                .rounded(px(999.))
                                                .bg(fg.opacity(0.55)),
                                        )
                                    }),
                            )
                            .into_any_element()
                    });
                    div().flex().items_center().children(cells)
                });

                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(22.))
                            .mb(px(6.))
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .text_center()
                            .child(m.format_month_year()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .children(weekdays.into_iter().map(|wd| {
                                        div()
                                            .w(DAY_SIZE)
                                            .h(px(26.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(11.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.muted)
                                            .child(wd)
                                    })),
                            )
                            .children(week_rows),
                    )
            });

            let ctrl_prev = ctrl_entity.clone();
            let ctrl_next = ctrl_entity.clone();
            let nav_btn = |is_next: bool, ctrl: Entity<DrpController>| {
                let col = look.muted;
                div()
                    .id((self.id.clone(), if is_next { "next-m" } else { "prev-m" }))
                    .role(Role::Button)
                    .aria_label(if is_next {
                        "Next month"
                    } else {
                        "Previous month"
                    })
                    .size(px(28.))
                    .rounded(theme.radius_sm + px(1.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .hover(|s| s.bg(look.hover).text_color(look.ink))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        ctrl.update(cx, |s, cx| {
                            s.left_month = s.left_month.add_months(if is_next { 1 } else { -1 });
                            cx.notify();
                        });
                    })
                    .child(
                        div().size(px(16.)).child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    paint_arrow(bounds, is_next, col, window);
                                },
                            )
                            .size_full(),
                        ),
                    )
            };

            let span_days = preview_range.start.span_days(preview_range.end);
            let compare_modes = [
                (CompareMode::Off, "Off"),
                (CompareMode::Previous, "Previous period"),
                (CompareMode::Year, "Previous year"),
            ];
            let seg_active_idx = compare_modes
                .iter()
                .position(|(m, _)| *m == draft_compare)
                .unwrap_or(0);

            let sb_pre = seg_bounds.clone();
            let sb_paint = seg_bounds.clone();
            let sbb_paint = seg_btn_bounds.clone();
            let seg_pill_col = look.active;
            let seg_pill = canvas(
                move |bounds, _, _| {
                    sb_pre.set(Some(bounds));
                },
                move |bounds, _, window, _| {
                    if let (Some(sb), Some(bb)) = (
                        sb_paint.get(),
                        sbb_paint.borrow().get(seg_active_idx).and_then(|x| *x),
                    ) {
                        let q = Bounds::new(
                            point(
                                bounds.left() + (bb.left() - sb.left()),
                                bounds.top() + px(2.),
                            ),
                            size(bb.size.width, bb.size.height),
                        );
                        window.paint_quad(quad(
                            q,
                            Corners::all(theme.radius_sm),
                            seg_pill_col,
                            gpui_kit::Edges::all(px(0.)),
                            Hsla::transparent_black(),
                            gpui_kit::BorderStyle::Solid,
                        ));
                    }
                },
            )
            .absolute()
            .inset_0();

            let seg_buttons = compare_modes
                .into_iter()
                .enumerate()
                .map(|(si, (mode, lbl))| {
                    let checked = mode == draft_compare;
                    let ctrl_s = ctrl_entity.clone();
                    let sbb_pre = seg_btn_bounds.clone();

                    div()
                        .id((self.id.clone(), SharedString::from(format!("cmp-{si}"))))
                        .role(Role::RadioButton)
                        .aria_toggled(checked.into())
                        .relative()
                        .h(px(24.))
                        .px(px(8.))
                        .rounded(theme.radius_sm)
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .whitespace_nowrap()
                        .text_color(if checked { look.ink } else { look.muted })
                        .cursor(CursorStyle::PointingHand)
                        .when(!checked, |d| d.hover(|s| s.text_color(look.ink)))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            ctrl_s.update(cx, |s, cx| {
                                s.draft_compare = mode;
                                cx.notify();
                            });
                        })
                        .child(
                            canvas(
                                move |bounds, _, _| {
                                    if let Ok(mut arr) = sbb_pre.try_borrow_mut() {
                                        arr[si] = Some(bounds);
                                    }
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .child(lbl)
                });

            let ctrl_cancel = ctrl_entity.clone();
            let ctrl_apply = ctrl_entity.clone();
            let on_change = self.on_change.clone();
            let apply_enabled = draft_end.is_some();

            let panel = div()
                .id((self.id.clone(), "panel"))
                .w(target_panel_w)
                .p(px(4.))
                .rounded(theme.radius_lg + px(4.))
                .bg(look.tray)
                .shadow(look.pop_shadows)
                .opacity(enter_t)
                .child(
                    div()
                        .rounded(theme.radius_lg)
                        .bg(look.card)
                        .border_1()
                        .border_color(look.line)
                        .overflow_hidden()
                        .flex()
                        .when(!is_compact, |d| d.flex_row())
                        .when(is_compact, |d| d.flex_col())
                        .child(
                            div()
                                .id((self.id.clone(), "presets"))
                                .relative()
                                .when(!is_compact, |d| {
                                    d.w(PRESETS_WIDTH)
                                        .border_r_1()
                                        .border_color(look.line)
                                        .p(px(6.))
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.))
                                })
                                .when(is_compact, |d| {
                                    d.border_b_1()
                                        .border_color(look.line)
                                        .p(px(10.))
                                        .flex()
                                        .flex_row()
                                        .gap(px(6.))
                                        .overflow_x_scroll()
                                })
                                .when(!is_compact, |d| d.child(pill_layer))
                                .children(preset_els)
                                .when(!is_compact, |d| {
                                    d.child(
                                        div()
                                            .mt_auto()
                                            .h(px(30.))
                                            .px(px(10.))
                                            .flex()
                                            .items_center()
                                            .text_size(px(13.))
                                            .text_color(if matched_preset.is_none() {
                                                look.ink
                                            } else {
                                                look.muted
                                            })
                                            .child("Custom"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .relative()
                                .px(px(14.))
                                .pt(px(12.))
                                .pb(px(10.))
                                .child(
                                    div()
                                        .absolute()
                                        .top(px(8.))
                                        .left(px(10.))
                                        .right(px(10.))
                                        .flex()
                                        .justify_between()
                                        .child(nav_btn(false, ctrl_prev))
                                        .child(nav_btn(true, ctrl_next)),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .justify_center()
                                        .gap(px(24.))
                                        .children(month_cols),
                                ),
                        ),
                )
                .child(
                    div()
                        .px(px(10.))
                        .pt(px(10.))
                        .pb(px(6.))
                        .flex()
                        .items_end()
                        .justify_between()
                        .gap(px(14.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(if draft_end.is_some() {
                                                    preview_range.format()
                                                } else {
                                                    format!(
                                                        "{} – pick an end",
                                                        draft_start.format_short_year()
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .font_features(tabular_figures())
                                                .text_color(look.muted)
                                                .child(format!(
                                                    "{span_days} {}",
                                                    if span_days == 1 { "day" } else { "days" }
                                                )),
                                        ),
                                )
                                .when(self.compare, |d| {
                                    d.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(look.muted)
                                                    .child("Compare"),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .p(px(2.))
                                                    .rounded(theme.radius - px(1.))
                                                    .bg(look.surface)
                                                    .border_1()
                                                    .border_color(look.line)
                                                    .flex()
                                                    .items_center()
                                                    .child(seg_pill)
                                                    .children(seg_buttons),
                                            ),
                                    )
                                })
                                .when_some(draft_cmp_range, |d, cmp| {
                                    d.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .text_size(px(12.))
                                            .text_color(look.muted)
                                            .child(
                                                div()
                                                    .w(px(14.))
                                                    .h(px(8.))
                                                    .rounded(px(3.))
                                                    .bg(look.compare)
                                                    .border_1()
                                                    .border_color(look.compare_edge),
                                            )
                                            .child(format!("vs. {}", cmp.format())),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .id((self.id.clone(), "cancel"))
                                        .role(Role::Button)
                                        .h(px(32.))
                                        .px(px(13.))
                                        .rounded(theme.radius - px(1.))
                                        .flex()
                                        .items_center()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.text)
                                        .cursor(CursorStyle::PointingHand)
                                        .hover(|s| s.bg(look.active))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(move |_, window, cx| {
                                            ctrl_cancel.update(cx, |s, cx| {
                                                s.open = false;
                                                s.focus_handle.focus(window, cx);
                                                cx.notify();
                                            });
                                        })
                                        .child("Cancel"),
                                )
                                .child(
                                    div()
                                        .id((self.id.clone(), "apply"))
                                        .role(Role::Button)
                                        .h(px(32.))
                                        .px(px(13.))
                                        .rounded(theme.radius - px(1.))
                                        .bg(look.primary)
                                        .flex()
                                        .items_center()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.on_primary)
                                        .when(!apply_enabled, |d| d.opacity(0.35))
                                        .when(apply_enabled, |d| {
                                            d.cursor(CursorStyle::PointingHand)
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                })
                                                .on_click(move |_, window, cx| {
                                                    let final_range = DateRange::normalized(
                                                        draft_start,
                                                        draft_end.unwrap_or(draft_start),
                                                    );
                                                    let cmp = if self.compare {
                                                        final_range.comparison(draft_compare)
                                                    } else {
                                                        None
                                                    };
                                                    ctrl_apply.update(cx, |s, cx| {
                                                        if !is_controlled {
                                                            s.own_range = final_range;
                                                        }
                                                        s.compare_mode = draft_compare;
                                                        s.open = false;
                                                        s.focus_handle.focus(window, cx);
                                                        cx.notify();
                                                    });
                                                    if let Some(cb) = &on_change {
                                                        cb(
                                                            final_range,
                                                            cmp,
                                                            draft_compare,
                                                            window,
                                                            cx,
                                                        );
                                                    }
                                                })
                                        })
                                        .child("Apply"),
                                ),
                        ),
                )
                .into_any_element();

            Some(panel)
        } else {
            None
        };

        let host = DrpHostElement {
            id: self.id.clone(),
            trigger,
            popup,
            inline: self.inline,
            enter_t,
            trigger_bounds,
            controller: ctrl_entity,
        };

        div()
            .id(self.id)
            .relative()
            .flex_initial()
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.2))
            .text_color(look.text)
            .when_some(self.accessibility_label, |d, l| d.aria_label(l))
            .child(host)
            .into_any_element()
    }
}

struct DrpHostElement {
    id: ElementId,
    trigger: AnyElement,
    popup: Option<AnyElement>,
    inline: bool,
    enter_t: f32,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    controller: Entity<DrpController>,
}

impl IntoElement for DrpHostElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct DrpHostPrepaint {
    trigger_hitbox: Hitbox,
    inline_popup: Option<AnyElement>,
}

impl Element for DrpHostElement {
    type RequestLayoutState = ();
    type PrepaintState = DrpHostPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "drp-host").into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.trigger.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> DrpHostPrepaint {
        self.trigger.prepaint(window, cx);
        self.trigger_bounds.set(bounds);
        let trigger_hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);

        let inline_popup = if let Some(pop) = self.popup.take() {
            let anchored = AnchoredDrpPopup {
                id: self.id.clone(),
                panel: Some(pop),
                trigger_bounds: self.trigger_bounds.clone(),
                enter_t: self.enter_t,
                inline: self.inline,
                controller: self.controller.clone(),
            }
            .into_any_element();
            if self.inline {
                let mut el = anchored;
                let avail = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
                el.layout_as_root(avail, window, cx);
                el.prepaint_at(point(px(0.), px(0.)), window, cx);
                Some(el)
            } else {
                window.defer_draw(anchored, point(px(0.), px(0.)), 1000, None);
                None
            }
        } else {
            None
        };

        DrpHostPrepaint {
            trigger_hitbox,
            inline_popup,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut DrpHostPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.trigger.paint(window, cx);
        if let Some(mut pop) = prepaint.inline_popup.take() {
            pop.paint(window, cx);
            return;
        }
        let trigger_hb = prepaint.trigger_hitbox.clone();
        let ctrl = self.controller.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || ev.button != MouseButton::Left {
                return;
            }
            if ctrl.read(cx).open && !trigger_hb.is_hovered(window) {
                ctrl.update(cx, |s, cx| {
                    s.open = false;
                    cx.notify();
                });
            }
        });
    }
}

struct AnchoredDrpPopup {
    id: ElementId,
    panel: Option<AnyElement>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    enter_t: f32,
    inline: bool,
    controller: Entity<DrpController>,
}

impl IntoElement for AnchoredDrpPopup {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct AnchoredDrpPrepaint {
    panel: AnyElement,
    popup_hitbox: Hitbox,
}

impl Element for AnchoredDrpPopup {
    type RequestLayoutState = ();
    type PrepaintState = AnchoredDrpPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "drp-pop-anchor").into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (
            window.request_layout(gpui_kit::Style::default(), [], cx),
            (),
        )
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> AnchoredDrpPrepaint {
        let tb = self.trigger_bounds.get();
        let mut panel = self.panel.take().expect("panel");
        let avail = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
        let popup_size = panel.layout_as_root(avail, window, cx);
        let viewport = if self.inline {
            Bounds::new(
                point(px(-1_000_000.), px(-1_000_000.)),
                size(px(2_000_000.), px(2_000_000.)),
            )
        } else {
            Bounds::new(point(px(0.), px(0.)), window.viewport_size())
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let placed = overlay::place_side_with(
            tb,
            popup_size,
            viewport,
            OverlaySide::Bottom,
            OverlayAlign::Start,
            px(8.),
            VIEWPORT_MARGIN,
            rtl,
            PlaceOptions {
                flip_align: false,
                flip_align_beside: false,
                prefer_bottom_fallback: true,
            },
        );
        let drift = placed.side.enter_drift(self.enter_t, DRIFT);
        let origin = placed.origin + drift;
        panel.prepaint_at(origin, window, cx);
        let popup_hitbox =
            window.insert_hitbox(Bounds::new(origin, popup_size), HitboxBehavior::BlockMouse);
        AnchoredDrpPrepaint {
            panel,
            popup_hitbox,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut AnchoredDrpPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let hb = prepaint.popup_hitbox.clone();
        let ctrl = self.controller.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && ev.button == MouseButton::Left
                && hb.is_hovered(window)
            {
                let _ = &ctrl;
                cx.stop_propagation();
            }
        });
        prepaint.panel.paint(window, cx);
    }
}

fn paint_chevron(bounds: Bounds<Pixels>, open_t: f32, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let flip = -1. + 2. * (1. - open_t);
    let p = |vx: f32, vy: f32| {
        let cy = 12. + (vy - 12.) * flip;
        point(bounds.origin.x + px(vx * s), bounds.origin.y + px(cy * s))
    };
    let mut b = PathBuilder::stroke(px(1.8 * s));
    b.move_to(p(6., 9.));
    b.line_to(p(12., 15.));
    b.line_to(p(18., 9.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_arrow(bounds: Bounds<Pixels>, right: bool, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.8 * s));
    if right {
        b.move_to(p(9., 6.));
        b.line_to(p(15., 12.));
        b.line_to(p(9., 18.));
    } else {
        b.move_to(p(15., 6.));
        b.line_to(p(9., 12.));
        b.line_to(p(15., 18.));
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}
