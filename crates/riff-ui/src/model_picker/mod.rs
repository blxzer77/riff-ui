//! riff-uiux `ModelPicker`: chat model menu with trigger button, speed/quality/cost
//! segmented strength bars, extended thinking toggle + Low/Medium/High effort
//! segmented control, web search toggle, and live latency/price footer tray.

mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FocusHandle, Focusable,
    FontWeight, HighlightStyle, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledText, Window, anchored, canvas, deferred,
    div, font, point, prelude::FluentBuilder as _, px, svg,
};

use crate::paint::{format_grouped, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    FOOT_MIN_HEIGHT, HEAD_HEIGHT, KNOB_SIZE, Look, METER_COL_WIDTH, METER_GAP, OPTION_GLYPH_SIZE,
    OPTION_MIN_HEIGHT, POPOVER_OFFSET, POPOVER_WIDTH, SEG_COL_WIDTH, SEG_HEIGHT, SWITCH_HEIGHT,
    SWITCH_WIDTH, TOGGLE_HEIGHT, TRIGGER_GLYPH_SIZE, TRIGGER_HEIGHT, VARIES_WIDTH,
};

/// Thinking effort level in [`ModelPicker`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelEffort {
    Low,
    #[default]
    Medium,
    High,
}

impl ModelEffort {
    const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    pub fn latency_multiplier(self) -> f64 {
        match self {
            Self::Low => 1.6,
            Self::Medium => 2.5,
            Self::High => 4.0,
        }
    }
}

/// Horizontal alignment of [`ModelPicker`]'s popover relative to its trigger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelPickerAlign {
    #[default]
    Start,
    End,
}

/// Vertical side of [`ModelPicker`]'s popover relative to its trigger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelPickerSide {
    #[default]
    Bottom,
    Top,
}

/// Custom icon shown inside a [`PickerModel`]'s glyph box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelIcon {
    /// Four-point star used for the `"Auto"` router option in `model-picker.tsx`.
    Sparkle,
    /// Bundled SVG asset path (e.g. `"icons/sparkles.svg"`).
    Svg(SharedString),
}

/// One selectable model entry in [`ModelPicker`].
#[derive(Clone, Debug, PartialEq)]
pub struct PickerModel {
    pub id: SharedString,
    pub name: SharedString,
    pub description: Option<SharedString>,
    pub icon: Option<ModelIcon>,
    pub speed: Option<u8>,
    pub quality: Option<u8>,
    pub cost: Option<u8>,
    pub latency_ms: Option<f64>,
    pub price_per_m: Option<f64>,
}

impl PickerModel {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: None,
            icon: None,
            speed: None,
            quality: None,
            cost: None,
            latency_ms: None,
            price_per_m: None,
        }
    }

    pub fn description(mut self, desc: impl Into<SharedString>) -> Self {
        self.description = Some(desc.into());
        self
    }

    pub fn icon(mut self, icon: ModelIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn meters(mut self, speed: u8, quality: u8, cost: u8) -> Self {
        self.speed = Some(speed.min(5));
        self.quality = Some(quality.min(5));
        self.cost = Some(cost.min(5));
        self
    }

    pub fn latency_ms(mut self, ms: f64) -> Self {
        self.latency_ms = Some(ms);
        self
    }

    pub fn price_per_m(mut self, price: f64) -> Self {
        self.price_per_m = Some(price);
        self
    }

    fn has_meters(&self) -> bool {
        self.speed.is_some() || self.quality.is_some() || self.cost.is_some()
    }

    fn initial(&self) -> String {
        self.name
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default()
    }
}

/// Formats first-token latency matching `model-picker.tsx`:
/// `0.9s`, `1m 05s`, `1h 05m`.
pub fn format_latency(ms: f64) -> String {
    let secs = ms.max(0.0) / 1000.0;
    if secs < 60.0 {
        return format!("{secs:.1}s");
    }
    let m = (secs / 60.0).floor() as u64;
    if m < 60 {
        format!("{m}m {:02}s", (secs % 60.0).floor() as u64)
    } else {
        format!("{}h {:02}m", m / 60, m % 60)
    }
}

/// Formats per-million-token price matching `model-picker.tsx`:
/// `<$0.01`, `$15`, `$0.25`, `$1,200`.
pub fn format_price(price: f64) -> String {
    if price > 0.0 && price < 0.01 {
        return "<$0.01".to_owned();
    }
    if (price - price.round()).abs() < 1e-6 {
        let whole = price.round().max(0.0) as u64;
        format!("${}", format_grouped(whole))
    } else {
        let cents = (price * 100.0).round().max(0.0) as u64;
        format!("${}.{:02}", format_grouped(cents / 100), cents % 100)
    }
}

pub type ChangeHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type BoolHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;
pub type EffortHandler = Rc<dyn Fn(ModelEffort, &mut Window, &mut App) + 'static>;

/// Visual/state pin overrides for stories and deterministic tests.
#[derive(Clone, Debug, Default)]
pub struct ModelPickerPin {
    pub hovered_index: Option<usize>,
    pub footer_search: bool,
    pub trigger_hovered: bool,
    pub inline_popover: bool,
}

struct State {
    value: SharedString,
    thinking: bool,
    web_search: bool,
    effort: ModelEffort,
    open: bool,
    active_index: usize,
    pointing: bool,
    footer_search: bool,
    trigger_bounds: Bounds<Pixels>,
    focus_handle: FocusHandle,
}

impl State {
    fn new(
        initial_value: SharedString,
        thinking: bool,
        web_search: bool,
        effort: ModelEffort,
        open: bool,
        active_index: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            value: initial_value,
            thinking,
            web_search,
            effort,
            open,
            active_index,
            pointing: false,
            footer_search: false,
            trigger_bounds: Bounds::default(),
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }
}

impl Focusable for State {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Chat model selector with trigger button, 3-column strength bars, extended
/// thinking + effort control, web search toggle, and live latency/price tray.
#[derive(IntoElement)]
pub struct ModelPicker {
    id: ElementId,
    models: Vec<PickerModel>,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    thinking: Option<bool>,
    default_thinking: bool,
    web_search: Option<bool>,
    default_web_search: bool,
    effort: Option<ModelEffort>,
    default_effort: ModelEffort,
    open: Option<bool>,
    default_open: bool,
    align: ModelPickerAlign,
    side: ModelPickerSide,
    on_change: Option<ChangeHandler>,
    on_thinking_change: Option<BoolHandler>,
    on_web_search_change: Option<BoolHandler>,
    on_effort_change: Option<EffortHandler>,
    on_open_change: Option<BoolHandler>,
    pin: Option<ModelPickerPin>,
}

impl ModelPicker {
    pub fn new(id: impl Into<ElementId>, models: impl IntoIterator<Item = PickerModel>) -> Self {
        Self {
            id: id.into(),
            models: models.into_iter().collect(),
            value: None,
            default_value: None,
            thinking: None,
            default_thinking: false,
            web_search: None,
            default_web_search: false,
            effort: None,
            default_effort: ModelEffort::Medium,
            open: None,
            default_open: false,
            align: ModelPickerAlign::Start,
            side: ModelPickerSide::Bottom,
            on_change: None,
            on_thinking_change: None,
            on_web_search_change: None,
            on_effort_change: None,
            on_open_change: None,
            pin: None,
        }
    }

    pub fn value(mut self, id: impl Into<SharedString>) -> Self {
        self.value = Some(id.into());
        self
    }

    pub fn default_value(mut self, id: impl Into<SharedString>) -> Self {
        self.default_value = Some(id.into());
        self
    }

    pub fn thinking(mut self, on: bool) -> Self {
        self.thinking = Some(on);
        self
    }

    pub fn default_thinking(mut self, on: bool) -> Self {
        self.default_thinking = on;
        self
    }

    pub fn web_search(mut self, on: bool) -> Self {
        self.web_search = Some(on);
        self
    }

    pub fn default_web_search(mut self, on: bool) -> Self {
        self.default_web_search = on;
        self
    }

    pub fn effort(mut self, effort: ModelEffort) -> Self {
        self.effort = Some(effort);
        self
    }

    pub fn default_effort(mut self, effort: ModelEffort) -> Self {
        self.default_effort = effort;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn align(mut self, align: ModelPickerAlign) -> Self {
        self.align = align;
        self
    }

    pub fn side(mut self, side: ModelPickerSide) -> Self {
        self.side = side;
        self
    }

    pub fn on_change(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn on_thinking_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_thinking_change = Some(Rc::new(f));
        self
    }

    pub fn on_web_search_change(
        mut self,
        f: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_web_search_change = Some(Rc::new(f));
        self
    }

    pub fn on_effort_change(
        mut self,
        f: impl Fn(ModelEffort, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_effort_change = Some(Rc::new(f));
        self
    }

    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ModelPickerPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for ModelPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();

        let fallback_id = self
            .default_value
            .clone()
            .or_else(|| self.models.first().map(|m| m.id.clone()))
            .unwrap_or_default();
        let init_idx = self
            .models
            .iter()
            .position(|m| m.id == fallback_id)
            .unwrap_or(0);

        let state: Entity<State> = window.use_keyed_state(self.id.clone(), cx, |_, cx| {
            State::new(
                fallback_id,
                self.default_thinking,
                self.default_web_search,
                self.default_effort,
                self.default_open,
                init_idx,
                cx,
            )
        });

        let (
            inner_val,
            inner_thinking,
            inner_web,
            inner_effort,
            inner_open,
            active_idx,
            pointing,
            footer_search,
            focus_handle,
        ) = {
            let s = state.read(cx);
            (
                s.value.clone(),
                s.thinking,
                s.web_search,
                s.effort,
                s.open,
                s.active_index,
                s.pointing,
                s.footer_search,
                s.focus_handle.clone(),
            )
        };

        let cur_val = self.value.clone().unwrap_or(inner_val);
        let thinking = self.thinking.unwrap_or(inner_thinking);
        let web_search = self.web_search.unwrap_or(inner_web);
        let effort = self.effort.unwrap_or(inner_effort);
        let open = self.open.unwrap_or(inner_open);

        let selected_idx = self
            .models
            .iter()
            .position(|m| m.id == cur_val)
            .unwrap_or(0);
        let selected_model = self.models.get(selected_idx);

        let eff_pointing = pin.as_ref().and_then(|p| p.hovered_index).is_some() || pointing;
        let eff_active = pin
            .as_ref()
            .and_then(|p| p.hovered_index)
            .unwrap_or(active_idx)
            .min(self.models.len().saturating_sub(1));
        let preview_idx = if eff_pointing {
            eff_active
        } else {
            selected_idx
        };
        let preview_model = self.models.get(preview_idx).or(selected_model);
        let eff_footer_search = pin.as_ref().is_some_and(|p| p.footer_search) || footer_search;
        let inline_popover = pin.as_ref().is_some_and(|p| p.inline_popover);
        let trigger_hovered = pin.as_ref().is_some_and(|p| p.trigger_hovered);

        // Trigger button
        let trig_id = ElementId::Name(format!("{}-trigger", self.id).into());
        let state_trig = state.clone();
        let on_open_trig = self.on_open_change.clone();
        let controlled_open = self.open.is_some();
        let state_key = state.clone();
        let model_count = self.models.len();
        let on_open_key = self.on_open_change.clone();

        let state_measure = state.clone();
        let trigger = div()
            .id(trig_id)
            .role(Role::Button)
            .relative()
            .track_focus(&focus_handle)
            .flex()
            .items_center()
            .gap(px(7.))
            .h(TRIGGER_HEIGHT)
            .pl(px(6.))
            .pr(px(8.))
            .rounded(look.trigger_radius)
            .cursor(CursorStyle::PointingHand)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.ink)
            .when(open || trigger_hovered, |d| d.bg(look.well))
            .hover({
                let well = look.well;
                move |s| s.bg(well)
            })
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .on_click(move |_, window, cx| {
                let next = !open;
                if !controlled_open {
                    state_trig.update(cx, |s, cx| {
                        s.open = next;
                        if next {
                            s.active_index = selected_idx;
                            s.pointing = false;
                        } else {
                            s.footer_search = false;
                        }
                        cx.notify();
                    });
                }
                if let Some(cb) = &on_open_trig {
                    cb(next, window, cx);
                }
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if !open && matches!(ev.keystroke.key.as_str(), "down" | "up" | "enter" | "space") {
                    if !controlled_open {
                        state_key.update(cx, |s, cx| {
                            s.open = true;
                            s.active_index = selected_idx;
                            s.pointing = false;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_open_key {
                        cb(true, window, cx);
                    }
                } else if open && ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    if !controlled_open {
                        state_key.update(cx, |s, cx| {
                            s.open = false;
                            s.footer_search = false;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_open_key {
                        cb(false, window, cx);
                    }
                } else if open && model_count > 0 {
                    match ev.keystroke.key.as_str() {
                        "down" => {
                            state_key.update(cx, |s, cx| {
                                s.active_index = (s.active_index + 1) % model_count;
                                s.pointing = true;
                                cx.notify();
                            });
                        }
                        "up" => {
                            state_key.update(cx, |s, cx| {
                                s.active_index = (s.active_index + model_count - 1) % model_count;
                                s.pointing = true;
                                cx.notify();
                            });
                        }
                        "home" => {
                            state_key.update(cx, |s, cx| {
                                s.active_index = 0;
                                s.pointing = true;
                                cx.notify();
                            });
                        }
                        "end" => {
                            state_key.update(cx, |s, cx| {
                                s.active_index = model_count - 1;
                                s.pointing = true;
                                cx.notify();
                            });
                        }
                        _ => {}
                    }
                }
            })
            .when_some(selected_model, |d, m| {
                d.child(glyph_box_el(m, TRIGGER_GLYPH_SIZE, &look))
            })
            .child(
                div().whitespace_nowrap().child(
                    selected_model
                        .map(|m| m.name.clone())
                        .unwrap_or_else(|| "Choose a model".into()),
                ),
            )
            .when(thinking, |d| {
                d.child(div().ml(px(-3.)).child(bulb_glyph(look.muted)))
            })
            .child(chevron_glyph(open, look.muted))
            .child(
                canvas(
                    move |bounds, _, cx| {
                        state_measure.update(cx, |s, _| {
                            s.trigger_bounds = bounds;
                        });
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            );

        // Build popover content when open
        let popover_el = open.then(|| {
            // Column header
            let head = div()
                .w_full()
                .h(HEAD_HEIGHT)
                .px(px(10.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .text_size(px(11.))
                .line_height(px(16.))
                .text_color(look.muted)
                .child("Model")
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(METER_GAP)
                        .child(col_header("Speed"))
                        .child(col_header("Quality"))
                        .child(col_header("Cost")),
                );

            // Model rows
            let mut opt_rows: Vec<AnyElement> = Vec::with_capacity(self.models.len());
            for (idx, model) in self.models.iter().enumerate() {
                let is_selected = idx == selected_idx;
                let is_active = idx == eff_active;
                let is_lit = preview_model.is_some_and(|p| p.id == model.id);
                let opt_id = ElementId::Name(format!("{}-opt-{idx}", self.id).into());
                let state_hover = state.clone();
                let state_pick = state.clone();
                let model_id = model.id.clone();
                let prev_val = cur_val.clone();
                let controlled_val = self.value.is_some();
                let on_change = self.on_change.clone();
                let on_open_pick = self.on_open_change.clone();

                let right_col: AnyElement = if model.has_meters() {
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(METER_GAP)
                        .child(meter_el(model.speed.unwrap_or(0), is_lit, &look))
                        .child(meter_el(model.quality.unwrap_or(0), is_lit, &look))
                        .child(meter_el(model.cost.unwrap_or(0), is_lit, &look))
                        .into_any_element()
                } else {
                    div()
                        .flex_none()
                        .w(VARIES_WIDTH)
                        .flex()
                        .justify_center()
                        .text_size(px(11.5))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .child("Varies")
                        .into_any_element()
                };

                let mut row = div()
                    .id(opt_id)
                    .role(Role::ListItem)
                    .w_full()
                    .min_h(OPTION_MIN_HEIGHT)
                    .py(px(6.))
                    .px(px(10.))
                    .rounded(look.option_radius)
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor(CursorStyle::PointingHand)
                    .when(eff_pointing && is_active, |d| d.bg(look.well))
                    .when(eff_pointing && !is_active, |d| d.opacity(0.5))
                    .on_hover(move |hovered, _, cx| {
                        if *hovered {
                            state_hover.update(cx, |s, cx| {
                                if s.active_index != idx || !s.pointing {
                                    s.active_index = idx;
                                    s.pointing = true;
                                    cx.notify();
                                }
                            });
                        }
                    })
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.prevent_default();
                    })
                    .on_click(move |_, window, cx| {
                        if !controlled_val {
                            state_pick.update(cx, |s, _| {
                                s.value = model_id.clone();
                            });
                        }
                        if model_id != prev_val
                            && let Some(cb) = &on_change
                        {
                            cb(model_id.as_ref(), window, cx);
                        }
                        if !controlled_open {
                            state_pick.update(cx, |s, cx| {
                                s.open = false;
                                s.footer_search = false;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_open_pick {
                            cb(false, window, cx);
                        }
                    })
                    .child(glyph_box_el(model, OPTION_GLYPH_SIZE, &look))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_size(px(13.))
                                            .line_height(px(20.))
                                            .text_color(look.ink)
                                            .child(model.name.clone()),
                                    )
                                    .when(is_selected, |d| d.child(check_glyph(look.ink))),
                            )
                            .when_some(model.description.clone(), |d, desc| {
                                d.child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(12.))
                                        .line_height(px(17.))
                                        .text_color(look.muted)
                                        .child(desc),
                                )
                            }),
                    )
                    .child(right_col);

                if !eff_pointing {
                    let well = look.well;
                    row = row.hover(move |s| s.bg(well));
                }

                opt_rows.push(row.into_any_element());
            }

            let state_list_leave = state.clone();
            let list = if self.models.is_empty() {
                div()
                    .w_full()
                    .py(px(14.))
                    .px(px(10.))
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child("No models available")
                    .into_any_element()
            } else {
                div()
                    .id(ElementId::Name(format!("{}-list", self.id).into()))
                    .w_full()
                    .max_h(px(360.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .on_hover(move |hovered, _, cx| {
                        if !*hovered {
                            state_list_leave.update(cx, |s, cx| {
                                if s.pointing {
                                    s.pointing = false;
                                    cx.notify();
                                }
                            });
                        }
                    })
                    .children(opt_rows)
                    .into_any_element()
            };

            // Settings: Extended thinking, Effort, Web search
            let state_think = state.clone();
            let on_think = self.on_thinking_change.clone();
            let controlled_think = self.thinking.is_some();
            let think_row = toggle_row_el(
                ElementId::Name(format!("{}-think", self.id).into()),
                bulb_glyph(if thinking { look.ink } else { look.muted }),
                "Extended thinking",
                thinking,
                &look,
                move |window, cx| {
                    let next = !thinking;
                    if !controlled_think {
                        state_think.update(cx, |s, cx| {
                            s.thinking = next;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_think {
                        cb(next, window, cx);
                    }
                },
                None,
            );

            let effort_row = thinking.then(|| {
                let controlled_eff = self.effort.is_some();
                let seg_btns: Vec<AnyElement> = ModelEffort::ALL
                    .into_iter()
                    .map(|lvl| {
                        let is_sel = lvl == effort;
                        let seg_id =
                            ElementId::Name(format!("{}-effort-{}", self.id, lvl.label()).into());
                        let state_eff = state.clone();
                        let on_eff = self.on_effort_change.clone();
                        let ink = look.ink;
                        div()
                            .id(seg_id)
                            .role(Role::RadioButton)
                            .w(SEG_COL_WIDTH)
                            .h(SEG_HEIGHT)
                            .rounded(look.seg_inner_radius)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(12.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if is_sel { look.ink } else { look.muted })
                            .when(is_sel, |d| {
                                d.bg(look.surface).shadow(look.thumb_shadow.clone())
                            })
                            .hover(move |s| s.text_color(ink))
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                window.prevent_default();
                            })
                            .on_click(move |_, window, cx| {
                                if !controlled_eff {
                                    state_eff.update(cx, |s, cx| {
                                        s.effort = lvl;
                                        cx.notify();
                                    });
                                }
                                if lvl != effort
                                    && let Some(cb) = &on_eff
                                {
                                    cb(lvl, window, cx);
                                }
                            })
                            .child(lvl.label())
                            .into_any_element()
                    })
                    .collect();

                div()
                    .w_full()
                    .pt(px(2.))
                    .pr(px(10.))
                    .pb(px(6.))
                    .pl(px(42.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .line_height(px(20.))
                            .text_color(look.muted)
                            .child("Effort"),
                    )
                    .child(
                        div()
                            .flex_none()
                            .p(px(2.))
                            .rounded(look.seg_outer_radius)
                            .bg(look.well)
                            .border_1()
                            .border_color(look.border)
                            .flex()
                            .items_center()
                            .children(seg_btns),
                    )
            });

            let state_web = state.clone();
            let state_web_hover = state.clone();
            let on_web = self.on_web_search_change.clone();
            let controlled_web = self.web_search.is_some();
            let web_row = toggle_row_el(
                ElementId::Name(format!("{}-web", self.id).into()),
                globe_glyph(if web_search { look.ink } else { look.muted }),
                "Web search",
                web_search,
                &look,
                move |window, cx| {
                    let next = !web_search;
                    if !controlled_web {
                        state_web.update(cx, |s, cx| {
                            s.web_search = next;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_web {
                        cb(next, window, cx);
                    }
                },
                Some(Rc::new(move |hovered, cx| {
                    state_web_hover.update(cx, |s, cx| {
                        if s.footer_search != hovered {
                            s.footer_search = hovered;
                            cx.notify();
                        }
                    });
                })),
            );

            let settings = div()
                .w_full()
                .mt(px(6.))
                .pt(px(6.))
                .border_t_1()
                .border_color(look.border)
                .flex()
                .flex_col()
                .child(think_row)
                .when_some(effort_row, |d, r| d.child(r))
                .child(web_row);

            let card = div()
                .w_full()
                .p(px(6.))
                .rounded(look.card_radius)
                .bg(look.overlay)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .child(head)
                .child(list)
                .child(settings);

            // Footer caption + kbd hints
            let caption: AnyElement = if eff_footer_search {
                div()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(if web_search {
                        "Looks things up on the web when it helps"
                    } else {
                        "Answers from what it already knows"
                    })
                    .into_any_element()
            } else if let Some(m) = preview_model
                && (m.latency_ms.is_some() || m.price_per_m.is_some())
            {
                let mult = if thinking {
                    effort.latency_multiplier()
                } else {
                    1.0
                };
                let mut tnum = font(theme.font_family.clone());
                tnum.features = tabular_figures();
                let mut text = String::new();
                let mut highlights = Vec::new();
                let bold_style = HighlightStyle {
                    color: Some(look.ink),
                    font_weight: Some(FontWeight::MEDIUM),
                    ..Default::default()
                };
                if let Some(lat) = m.latency_ms {
                    text.push('~');
                    let start = text.len();
                    text.push_str(&format_latency(lat * mult));
                    highlights.push((start..text.len(), bold_style));
                    text.push_str(" first token");
                }
                if m.latency_ms.is_some() && m.price_per_m.is_some() {
                    text.push_str(" · ");
                }
                if let Some(price) = m.price_per_m {
                    let start = text.len();
                    text.push_str(&format_price(price));
                    highlights.push((start..text.len(), bold_style));
                    text.push_str(" / M tokens");
                }
                div()
                    .font(tnum)
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(StyledText::new(text).with_highlights(highlights))
                    .into_any_element()
            } else {
                let fallback = preview_model
                    .and_then(|m| m.description.clone().or_else(|| Some(m.name.clone())))
                    .unwrap_or_default();
                div()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(fallback)
                    .into_any_element()
            };

            let kbd_chip = |label: &'static str| {
                div()
                    .min_w(px(20.))
                    .h(px(18.))
                    .px(px(4.))
                    .rounded(look.kbd_radius)
                    .bg(look.surface)
                    .border_1()
                    .border_color(look.border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.5))
                    .line_height(px(12.))
                    .text_color(look.muted)
                    .child(label)
            };

            let foot = div()
                .w_full()
                .min_h(FOOT_MIN_HEIGHT)
                .pt(px(4.))
                .pr(px(8.))
                .pl(px(12.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().flex_1().min_w_0().overflow_hidden().child(caption))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .child(kbd_chip("↑↓"))
                        .child(kbd_chip("↵")),
                );

            div()
                .w(POPOVER_WIDTH)
                .p(px(4.))
                .rounded(look.pop_radius)
                .bg(look.tray)
                .shadow(look.pop_shadow.clone())
                .flex()
                .flex_col()
                .child(card)
                .child(foot)
        });

        let root = div()
            .id(self.id.clone())
            .relative()
            .font_family(theme.font_family.clone())
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.text);

        if inline_popover {
            let align_end = self.align == ModelPickerAlign::End;
            let side_top = self.side == ModelPickerSide::Top;
            let mut col = div()
                .flex()
                .flex_col()
                .gap(POPOVER_OFFSET)
                .when(align_end, |d| d.items_end())
                .when(!align_end, |d| d.items_start());
            if side_top {
                col = col.when_some(popover_el, |d, p| d.child(p)).child(trigger);
            } else {
                col = col.child(trigger).when_some(popover_el, |d, p| d.child(p));
            }
            return root.child(col).into_any_element();
        }

        let state_outside = state.clone();
        let on_open_out = self.on_open_change.clone();
        let align = self.align;
        let side = self.side;
        let tb = state.read(cx).trigger_bounds;

        root.child(trigger)
            .when_some(popover_el, |d, pop| {
                let positioned = div()
                    .on_mouse_down_out(move |_, window, cx| {
                        if !controlled_open {
                            state_outside.update(cx, |s, cx| {
                                s.open = false;
                                s.footer_search = false;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_open_out {
                            cb(false, window, cx);
                        }
                    })
                    .child(pop);

                let pos_x = match align {
                    ModelPickerAlign::Start => tb.left(),
                    ModelPickerAlign::End => (tb.right() - POPOVER_WIDTH).max(px(12.)),
                };
                let pos_y = match side {
                    ModelPickerSide::Bottom => tb.bottom() + POPOVER_OFFSET,
                    ModelPickerSide::Top => (tb.top() - POPOVER_OFFSET - px(340.)).max(px(12.)),
                };

                d.child(
                    deferred(
                        anchored()
                            .position(point(pos_x, pos_y))
                            .snap_to_window_with_margin(px(12.))
                            .child(positioned),
                    )
                    .with_priority(2),
                )
            })
            .into_any_element()
    }
}

fn col_header(label: &'static str) -> AnyElement {
    div()
        .w(METER_COL_WIDTH)
        .flex()
        .justify_center()
        .whitespace_nowrap()
        .child(label)
        .into_any_element()
}

fn meter_el(filled: u8, lit: bool, look: &Look) -> AnyElement {
    let count = filled.min(5);
    let on_color = if lit { look.ink } else { look.bar };
    let segs: Vec<AnyElement> = (0..5)
        .map(|i| {
            let color = if i < count { on_color } else { look.bar_off };
            div()
                .flex_1()
                .h(px(5.))
                .rounded(px(1.5))
                .bg(color)
                .into_any_element()
        })
        .collect();
    div()
        .w(METER_COL_WIDTH)
        .flex()
        .items_center()
        .gap(px(2.))
        .children(segs)
        .into_any_element()
}

fn glyph_box_el(model: &PickerModel, size: Pixels, look: &Look) -> AnyElement {
    let content: AnyElement = match &model.icon {
        Some(ModelIcon::Sparkle) => sparkle_glyph(look.ink),
        Some(ModelIcon::Svg(path)) => svg()
            .path(path.clone())
            .size(px(12.))
            .text_color(look.ink)
            .into_any_element(),
        None => div()
            .text_size(px(10.5))
            .line_height(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(look.ink)
            .child(model.initial())
            .into_any_element(),
    };

    div()
        .flex_none()
        .size(size)
        .rounded(px(6.))
        .overflow_hidden()
        .bg(look.card)
        .border_1()
        .border_color(look.line)
        .flex()
        .items_center()
        .justify_center()
        .child(content)
        .into_any_element()
}

type HoverHandler = Rc<dyn Fn(bool, &mut App) + 'static>;

#[allow(clippy::too_many_arguments)]
fn toggle_row_el(
    id: ElementId,
    icon: AnyElement,
    label: &'static str,
    checked: bool,
    look: &Look,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    on_hover: Option<HoverHandler>,
) -> AnyElement {
    let well = look.well;
    let switch_el = div()
        .relative()
        .flex_none()
        .w(SWITCH_WIDTH)
        .h(SWITCH_HEIGHT)
        .rounded(px(8.))
        .bg(if checked {
            look.switch_on
        } else {
            look.switch_off
        })
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(if checked { px(14.) } else { px(2.) })
                .size(KNOB_SIZE)
                .rounded_full()
                .bg(if checked { look.knob_on } else { look.knob_off })
                .shadow(look.knob_shadow.clone()),
        );

    let mut row = div()
        .id(id)
        .role(Role::Switch)
        .w_full()
        .h(TOGGLE_HEIGHT)
        .px(px(10.))
        .rounded(look.option_radius)
        .flex()
        .items_center()
        .gap(px(10.))
        .cursor(CursorStyle::PointingHand)
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(look.text)
        .hover(move |s| s.bg(well))
        .on_mouse_down(MouseButton::Left, |_, window, _| {
            window.prevent_default();
        })
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(
            div()
                .flex_none()
                .w(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .child(icon),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label),
        )
        .child(switch_el);

    if let Some(cb) = on_hover {
        row = row.on_hover(move |hovered, _, cx| cb(*hovered, cx));
    }

    row.into_any_element()
}

fn chevron_glyph(open: bool, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 12.;
            let p = |x: f32, y: f32| -> Point<Pixels> {
                let (rx, ry) = if open { (12. - x, 12. - y) } else { (x, y) };
                bounds.origin + point(px(rx * s), px(ry * s))
            };
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(p(3., 4.5));
            pb.line_to(p(6., 7.5));
            pb.line_to(p(9., 4.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn check_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 14.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.6 * s));
            pb.move_to(p(3.4, 7.3));
            pb.line_to(p(5.8, 9.7));
            pb.line_to(p(10.6, 4.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn bulb_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 14.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let sw = px(1.4 * s);

            // Base lines: M5.3 10.6 h3.4, M5.8 12.3 h2.4
            let mut pb1 = PathBuilder::stroke(sw);
            pb1.move_to(p(5.3, 10.6));
            pb1.line_to(p(8.7, 10.6));
            pb1.move_to(p(5.8, 12.3));
            pb1.line_to(p(8.2, 12.3));
            if let Ok(path) = pb1.build() {
                window.paint_path(path, color);
            }

            // Glass dome: M7 1.7 a3.9 3.9 0 0 0 -2.3 7 c.4 .3 .6 .7 .6 1.1 v.1 h3.4 v-.1 c0-.4 .2-.8 .6-1.1 A3.9 3.9 0 0 0 7 1.7 Z
            let mut pb2 = PathBuilder::stroke(sw);
            let r = point(px(3.9 * s), px(3.9 * s));
            pb2.move_to(p(7., 1.7));
            pb2.arc_to(r, px(0.), false, false, p(4.7, 8.7));
            pb2.cubic_bezier_to(p(5.3, 9.8), p(5.1, 9.0), p(5.3, 9.4));
            pb2.line_to(p(5.3, 9.9));
            pb2.line_to(p(8.7, 9.9));
            pb2.line_to(p(8.7, 9.8));
            pb2.cubic_bezier_to(p(9.3, 8.7), p(8.7, 9.4), p(8.9, 9.0));
            pb2.arc_to(r, px(0.), false, false, p(7., 1.7));
            pb2.close();
            if let Ok(path) = pb2.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn globe_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 14.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let sw = px(1.4 * s);

            // Outer circle cx=7 cy=7 r=5.3 via 4 quarter arcs
            let mut pb1 = PathBuilder::stroke(sw);
            let r = point(px(5.3 * s), px(5.3 * s));
            pb1.move_to(p(12.3, 7.));
            pb1.arc_to(r, px(0.), false, true, p(7., 12.3));
            pb1.arc_to(r, px(0.), false, true, p(1.7, 7.));
            pb1.arc_to(r, px(0.), false, true, p(7., 1.7));
            pb1.arc_to(r, px(0.), false, true, p(12.3, 7.));
            pb1.close();
            if let Ok(path) = pb1.build() {
                window.paint_path(path, color);
            }

            // Equator + meridian
            let mut pb2 = PathBuilder::stroke(sw);
            pb2.move_to(p(1.9, 7.));
            pb2.line_to(p(12.1, 7.));
            if let Ok(path) = pb2.build() {
                window.paint_path(path, color);
            }

            let mut pb3 = PathBuilder::stroke(sw);
            pb3.move_to(p(7., 1.7));
            pb3.cubic_bezier_to(p(9., 7.), p(8.4, 3.2), p(9., 5.));
            pb3.cubic_bezier_to(p(7., 12.3), p(9., 9.), p(8.4, 10.8));
            pb3.cubic_bezier_to(p(5., 7.), p(5.6, 10.8), p(5., 9.));
            pb3.cubic_bezier_to(p(7., 1.7), p(5., 5.), p(5.6, 3.2));
            pb3.close();
            if let Ok(path) = pb3.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn sparkle_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 12.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::fill();
            pb.move_to(p(6., 1.5));
            pb.line_to(p(7.1, 4.9));
            pb.line_to(p(10.5, 6.));
            pb.line_to(p(7.1, 7.1));
            pb.line_to(p(6., 10.5));
            pb.line_to(p(4.9, 7.1));
            pb.line_to(p(1.5, 6.));
            pb.line_to(p(4.9, 4.9));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}
