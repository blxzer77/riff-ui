//! riff-uiux `FilterMenu`: grouped multi-select filter panel inside a subtle outer tray,
//! active filter chips with remove buttons & Clear all, collapsible checkbox groups with
//! selected counts, roving keyboard control, and bottom keyboard hint bar.

mod style;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled,
    Window, canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{self, Fill, Scale, tabular_figures};
use crate::theme::RiffTheme;
use style::{FilterMenuLook, MAX_WIDTH};

/// One option inside a [`FilterGroup`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterOption {
    pub id: SharedString,
    pub label: SharedString,
}

impl FilterOption {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// One collapsible group of checkboxes in [`FilterMenu`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterGroup {
    pub id: SharedString,
    pub label: SharedString,
    pub options: Vec<FilterOption>,
    pub chip_prefix: Option<SharedString>,
}

impl FilterGroup {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = FilterOption>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: options.into_iter().collect(),
            chip_prefix: None,
        }
    }

    /// Prepended to active chips in the tray (e.g., `"Deal: "`).
    pub fn chip_prefix(mut self, prefix: impl Into<SharedString>) -> Self {
        self.chip_prefix = Some(prefix.into());
        self
    }
}

/// Map of `group_id -> picked option_ids`.
pub type FilterValue = HashMap<SharedString, Vec<SharedString>>;

type ChangeCb = Rc<dyn Fn(&FilterValue, &mut Window, &mut App)>;

/// Collapsible grouped checkbox filter tray with active chip summary.
#[derive(IntoElement)]
pub struct FilterMenu {
    id: ElementId,
    groups: Vec<FilterGroup>,
    value: Option<FilterValue>,
    default_value: FilterValue,
    default_open: Option<Vec<SharedString>>,
    title: SharedString,
    hints: bool,
    width: Option<Pixels>,
    on_change: Option<ChangeCb>,
}

struct FilterMenuController {
    initialized: bool,
    own_value: FilterValue,
    open_groups: HashSet<SharedString>,
    row_handles: Vec<FocusHandle>,
    focused_key: Option<String>,
}

#[derive(Clone)]
enum NavRow {
    Group {
        gi: usize,
        group_id: SharedString,
    },
    Option {
        gi: usize,
        oi: usize,
        group_id: SharedString,
        option_id: SharedString,
    },
}

impl NavRow {
    fn key(&self) -> String {
        match self {
            Self::Group { gi, .. } => format!("g:{gi}"),
            Self::Option { gi, oi, .. } => format!("o:{gi}:{oi}"),
        }
    }
}

impl FilterMenu {
    /// Creates a new filter menu.
    pub fn new(id: impl Into<ElementId>, groups: impl IntoIterator<Item = FilterGroup>) -> Self {
        Self {
            id: id.into(),
            groups: groups.into_iter().collect(),
            value: None,
            default_value: HashMap::new(),
            default_open: None,
            title: SharedString::from("Filters"),
            hints: true,
            width: None,
            on_change: None,
        }
    }

    /// Controlled selected filters.
    pub fn value(mut self, value: FilterValue) -> Self {
        self.value = Some(value);
        self
    }

    /// Initial selected filters when uncontrolled.
    pub fn default_value(mut self, value: FilterValue) -> Self {
        self.default_value = value;
        self
    }

    /// Group IDs expanded initially (defaults to the first group).
    pub fn default_open<I, S>(mut self, groups: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<SharedString>,
    {
        self.default_open = Some(groups.into_iter().map(Into::into).collect());
        self
    }

    /// Heading text (`"Filters"` by default).
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Whether to show the bottom keyboard hint strip (default `true`).
    pub fn hints(mut self, hints: bool) -> Self {
        self.hints = hints;
        self
    }

    /// Overrides the max-width (`420px` default).
    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Invoked after any option toggle or Clear all.
    pub fn on_change(mut self, f: impl Fn(&FilterValue, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

fn item_key(base: &ElementId, prefix: &str, idx: usize) -> ElementId {
    (
        base.clone(),
        SharedString::from(format!("fm-{prefix}-{idx}")),
    )
        .into()
}

fn opt_key(base: &ElementId, gi: usize, oi: usize) -> ElementId {
    (base.clone(), SharedString::from(format!("fm-o-{gi}-{oi}"))).into()
}

impl RenderOnce for FilterMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = FilterMenuLook::from_theme(&theme);

        let def_val = self.default_value.clone();
        let def_open: HashSet<SharedString> = match &self.default_open {
            Some(list) => list.iter().cloned().collect(),
            None => self
                .groups
                .first()
                .map(|g| g.id.clone())
                .into_iter()
                .collect(),
        };

        let ctrl_entity =
            window.use_keyed_state(self.id.clone(), cx, |_, _| FilterMenuController {
                initialized: false,
                own_value: def_val,
                open_groups: def_open,
                row_handles: Vec::new(),
                focused_key: None,
            });

        let (own_value, open_groups, focused_key) = ctrl_entity.update(cx, |ctrl, _| {
            if !ctrl.initialized {
                ctrl.initialized = true;
            }
            (
                ctrl.own_value.clone(),
                ctrl.open_groups.clone(),
                ctrl.focused_key.clone(),
            )
        });

        let is_controlled = self.value.is_some();
        let picked = self.value.unwrap_or(own_value);

        let mut nav_rows = Vec::new();
        for (gi, g) in self.groups.iter().enumerate() {
            nav_rows.push(NavRow::Group {
                gi,
                group_id: g.id.clone(),
            });
            if open_groups.contains(&g.id) {
                for (oi, o) in g.options.iter().enumerate() {
                    nav_rows.push(NavRow::Option {
                        gi,
                        oi,
                        group_id: g.id.clone(),
                        option_id: o.id.clone(),
                    });
                }
            }
        }

        let row_handles = ctrl_entity.update(cx, |ctrl, cx| {
            while ctrl.row_handles.len() < nav_rows.len() {
                ctrl.row_handles.push(cx.focus_handle().tab_stop(false));
            }
            ctrl.row_handles.truncate(nav_rows.len());
            ctrl.row_handles.clone()
        });

        let active_nav_idx = focused_key
            .as_deref()
            .and_then(|fk| nav_rows.iter().position(|r| r.key() == fk))
            .unwrap_or(0);

        let is_on = |map: &FilterValue, gid: &SharedString, oid: &SharedString| -> bool {
            map.get(gid).is_some_and(|list| list.contains(oid))
        };

        // Collect active chips in group/option order, deduped per group.
        let mut chips: Vec<(SharedString, SharedString, SharedString)> = Vec::new();
        let mut seen = HashSet::new();
        for g in &self.groups {
            for o in &g.options {
                if is_on(&picked, &g.id, &o.id) && seen.insert((g.id.clone(), o.id.clone())) {
                    let lbl = SharedString::from(format!(
                        "{}{}",
                        g.chip_prefix.as_deref().unwrap_or(""),
                        o.label
                    ));
                    chips.push((g.id.clone(), o.id.clone(), lbl));
                }
            }
        }
        let has_chips = !chips.is_empty();

        let toggle_opt =
            |map: &FilterValue, gid: &SharedString, oid: &SharedString| -> FilterValue {
                let mut next = map.clone();
                let entry = next.entry(gid.clone()).or_default();
                if let Some(pos) = entry.iter().position(|x| x == oid) {
                    entry.remove(pos);
                } else {
                    entry.push(oid.clone());
                }
                next
            };

        let chip_els: Vec<_> = chips
            .into_iter()
            .enumerate()
            .map(|(ci, (gid, oid, lbl))| {
                let cur_picked = picked.clone();
                let ctrl_rm = ctrl_entity.clone();
                let cb_rm = self.on_change.clone();
                let icon_col = look.muted;

                div()
                    .h(px(30.))
                    .pl(px(11.))
                    .pr(px(4.))
                    .max_w_full()
                    .rounded(theme.radius_sm + px(3.))
                    .bg(look.chip)
                    .flex()
                    .flex_initial()
                    .items_center()
                    .gap(px(2.))
                    .text_size(px(13.))
                    .text_color(look.text)
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(lbl.clone()),
                    )
                    .child(
                        div()
                            .id(item_key(&self.id, "chip-x", ci))
                            .role(Role::Button)
                            .aria_label(SharedString::from(format!("Remove {lbl}")))
                            .size(px(22.))
                            .flex_none()
                            .rounded(theme.radius_sm - px(1.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(look.chip_hover).text_color(look.ink))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                let next = toggle_opt(&cur_picked, &gid, &oid);
                                ctrl_rm.update(cx, |s, cx| {
                                    if !is_controlled {
                                        s.own_value = next.clone();
                                    }
                                    cx.notify();
                                });
                                if let Some(cb) = &cb_rm {
                                    cb(&next, window, cx);
                                }
                            })
                            .child(
                                div().size(px(14.)).child(
                                    canvas(
                                        |_, _, _| {},
                                        move |bounds, _, window, _| {
                                            paint_x(bounds, icon_col, window);
                                        },
                                    )
                                    .size_full(),
                                ),
                            ),
                    )
            })
            .collect();

        let mut nav_cursor = 0usize;
        let mut group_sections: Vec<AnyElement> = Vec::with_capacity(self.groups.len());

        #[allow(clippy::explicit_counter_loop)]
        for (gi, g) in self.groups.iter().enumerate() {
            let group_open = open_groups.contains(&g.id);
            let count = g
                .options
                .iter()
                .filter(|o| is_on(&picked, &g.id, &o.id))
                .map(|o| o.id.clone())
                .collect::<HashSet<_>>()
                .len();
            let g_nav_idx = nav_cursor;
            nav_cursor += 1;
            let g_fh = row_handles[g_nav_idx]
                .clone()
                .tab_stop(g_nav_idx == active_nav_idx);
            let g_focused = g_fh.is_focused(window) && window.last_input_was_keyboard();
            let gid = g.id.clone();
            let gkey = format!("g:{gi}");
            let ctrl_gc = ctrl_entity.clone();
            let chev_col = look.text;
            let focus_col = look.focus;

            let mut section = div().flex().flex_col().child(
                div()
                    .id(item_key(&self.id, "grp", gi))
                    .role(Role::Button)
                    .aria_expanded(group_open)
                    .relative()
                    .h(px(36.))
                    .mx(px(-6.))
                    .mt(px(2.))
                    .pl(px(6.))
                    .pr(px(8.))
                    .rounded(theme.radius_sm + px(3.))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .hover(|s| s.bg(look.row_hover))
                    .track_focus(&g_fh)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        let k = gkey.clone();
                        ctrl_gc.update(cx, |s, cx| {
                            s.focused_key = Some(k);
                            if s.open_groups.contains(&gid) {
                                s.open_groups.remove(&gid);
                            } else {
                                s.open_groups.insert(gid.clone());
                            }
                            cx.notify();
                        });
                    })
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                if g_focused {
                                    paint::paint_focus_ring(
                                        bounds,
                                        theme.radius_sm + px(3.),
                                        focus_col,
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
                        div().size(px(16.)).flex_none().child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    paint_chevron(bounds, group_open, chev_col, window);
                                },
                            )
                            .size_full(),
                        ),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(g.label.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.5))
                            .font_features(tabular_figures())
                            .text_color(look.muted)
                            .child(paint::format_grouped(g.options.len() as u64)),
                    )
                    .when(count > 0, |d| {
                        d.child(
                            div()
                                .ml_auto()
                                .flex_none()
                                .whitespace_nowrap()
                                .text_size(px(12.5))
                                .text_color(look.muted)
                                .child(format!(
                                    "{count} {}",
                                    if count == 1 { "filter" } else { "filters" }
                                )),
                        )
                    }),
            );

            if group_open {
                let opt_els = g.options.iter().enumerate().map(|(oi, o)| {
                    let o_nav_idx = nav_cursor;
                    nav_cursor += 1;
                    let on = is_on(&picked, &g.id, &o.id);
                    let o_fh = row_handles[o_nav_idx]
                        .clone()
                        .tab_stop(o_nav_idx == active_nav_idx);
                    let o_focused = o_fh.is_focused(window) && window.last_input_was_keyboard();
                    let gid = g.id.clone();
                    let oid = o.id.clone();
                    let okey = format!("o:{gi}:{oi}");
                    let cur_picked = picked.clone();
                    let ctrl_oc = ctrl_entity.clone();
                    let cb_oc = self.on_change.clone();
                    let box_fill = if on { look.primary } else { look.box_bg };
                    let box_line = if on { look.primary } else { look.box_line };
                    let check_col = look.check;
                    let f_col = look.focus;

                    div()
                        .id(opt_key(&self.id, gi, oi))
                        .role(Role::CheckBox)
                        .aria_toggled(on.into())
                        .relative()
                        .h(px(34.))
                        .mx(px(-6.))
                        .px(px(6.))
                        .rounded(theme.radius_sm + px(3.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .cursor(CursorStyle::PointingHand)
                        .hover(|s| s.bg(look.row_hover))
                        .track_focus(&o_fh)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            let next = toggle_opt(&cur_picked, &gid, &oid);
                            let k = okey.clone();
                            ctrl_oc.update(cx, |s, cx| {
                                s.focused_key = Some(k);
                                if !is_controlled {
                                    s.own_value = next.clone();
                                }
                                cx.notify();
                            });
                            if let Some(cb) = &cb_oc {
                                cb(&next, window, cx);
                            }
                        })
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    if o_focused {
                                        paint::paint_focus_ring(
                                            bounds,
                                            theme.radius_sm + px(3.),
                                            f_col,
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
                            div().size(px(20.)).flex_none().child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        paint::paint_box(
                                            bounds,
                                            px(6.),
                                            px(1.),
                                            Fill::Solid(box_fill),
                                            box_line,
                                            &[],
                                            Scale {
                                                center: bounds.center(),
                                                factor: 1.,
                                            },
                                            false,
                                            window,
                                        );
                                        if on {
                                            paint_check(bounds, check_col, window);
                                        }
                                    },
                                )
                                .size_full(),
                            ),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(14.))
                                .text_color(look.text)
                                .child(o.label.clone()),
                        )
                });

                section = section.child(
                    div()
                        .id(item_key(&self.id, "grp-opts", gi))
                        .pt(px(2.))
                        .pb(px(6.))
                        .max_h(px(340.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .children(opt_els),
                );
            }

            group_sections.push(section.into_any_element());
        }

        let ctrl_clr = ctrl_entity.clone();
        let cb_clr = self.on_change.clone();
        let ctrl_key = ctrl_entity;
        let nav_k = nav_rows;
        let handles_k = row_handles;
        let picked_key = picked.clone();
        let cb_key = self.on_change.clone();

        let kbd_box = |paint_fn: fn(Bounds<Pixels>, Hsla, &mut Window), col: Hsla| {
            div()
                .size(px(22.))
                .rounded(theme.radius_sm - px(1.))
                .bg(look.kbd)
                .border_1()
                .border_color(look.card_line)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div().size(px(13.)).child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| paint_fn(bounds, col, window),
                        )
                        .size_full(),
                    ),
                )
        };

        div()
            .id(self.id.clone())
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w).max_w(w))
            .p(px(6.))
            .rounded(theme.radius_lg + px(8.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .child(
                div()
                    .px(px(16.))
                    .pt(px(16.))
                    .pb(px(10.))
                    .rounded(theme.radius_lg + px(4.))
                    .bg(look.card)
                    .border_1()
                    .border_color(look.card_line)
                    .shadow(vec![look.card_shadow])
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .px(px(2.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.title),
                            )
                            .child(
                                div()
                                    .id((self.id.clone(), "clear-all"))
                                    .role(Role::Button)
                                    .py(px(4.))
                                    .px(px(6.))
                                    .mr(px(-6.))
                                    .rounded(theme.radius_sm + px(1.))
                                    .text_size(px(13.))
                                    .text_color(look.muted)
                                    .when(!has_chips, |d| d.opacity(0.45).cursor(CursorStyle::Arrow))
                                    .when(has_chips, |d| {
                                        d.cursor(CursorStyle::PointingHand)
                                            .hover(|s| s.bg(look.row_hover).text_color(look.ink))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(move |_, window, cx| {
                                                let empty = FilterValue::new();
                                                ctrl_clr.update(cx, |s, cx| {
                                                    if !is_controlled {
                                                        s.own_value.clear();
                                                    }
                                                    cx.notify();
                                                });
                                                if let Some(cb) = &cb_clr {
                                                    cb(&empty, window, cx);
                                                }
                                            })
                                    })
                                    .child("Clear all"),
                            ),
                    )
                    .when(has_chips, |d| {
                        d.child(
                            div()
                                .pt(px(12.))
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .children(chip_els),
                        )
                    })
                    .child(
                        div()
                            .pt(px(6.))
                            .flex()
                            .flex_col()
                            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                                if nav_k.is_empty() {
                                    return;
                                }
                                let key = ev.keystroke.key.as_str();
                                match key {
                                    "down" | "up" | "home" | "end" => {
                                        cx.stop_propagation();
                                        let next_idx = match key {
                                            "down" => (active_nav_idx + 1).min(nav_k.len() - 1),
                                            "up" => active_nav_idx.saturating_sub(1),
                                            "home" => 0,
                                            _ => nav_k.len() - 1,
                                        };
                                        let nk = nav_k[next_idx].key();
                                        handles_k[next_idx].focus(window, cx);
                                        ctrl_key.update(cx, |s, cx| {
                                            s.focused_key = Some(nk);
                                            cx.notify();
                                        });
                                    }
                                    "right" => {
                                        cx.stop_propagation();
                                        let row = &nav_k[active_nav_idx];
                                        if let NavRow::Group { group_id, .. } = row {
                                            let gid = group_id.clone();
                                            ctrl_key.update(cx, |s, cx| {
                                                s.open_groups.insert(gid);
                                                cx.notify();
                                            });
                                        }
                                    }
                                    "left" => {
                                        cx.stop_propagation();
                                        let row = &nav_k[active_nav_idx];
                                        let (gid, gi) = match row {
                                            NavRow::Group { group_id, gi } => (group_id.clone(), *gi),
                                            NavRow::Option { group_id, gi, .. } => {
                                                (group_id.clone(), *gi)
                                            }
                                        };
                                        let header_idx = nav_k
                                            .iter()
                                            .position(|r| matches!(r, NavRow::Group { gi: rgi, .. } if *rgi == gi));
                                        if let Some(hi) = header_idx {
                                            handles_k[hi].focus(window, cx);
                                        }
                                        ctrl_key.update(cx, |s, cx| {
                                            s.open_groups.remove(&gid);
                                            s.focused_key = Some(format!("g:{gi}"));
                                            cx.notify();
                                        });
                                    }
                                    "enter" | "space" => {
                                        cx.stop_propagation();
                                        match &nav_k[active_nav_idx] {
                                            NavRow::Group { group_id, .. } => {
                                                let gid = group_id.clone();
                                                ctrl_key.update(cx, |s, cx| {
                                                    if !s.open_groups.remove(&gid) {
                                                        s.open_groups.insert(gid);
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                            NavRow::Option {
                                                group_id,
                                                option_id,
                                                ..
                                            } => {
                                                let next =
                                                    toggle_opt(&picked_key, group_id, option_id);
                                                ctrl_key.update(cx, |s, cx| {
                                                    if !is_controlled {
                                                        s.own_value = next.clone();
                                                    }
                                                    cx.notify();
                                                });
                                                if let Some(cb) = &cb_key {
                                                    cb(&next, window, cx);
                                                }
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            })
                            .children(group_sections),
                    ),
            )
            .when(self.hints, |d| {
                d.child(
                    div()
                        .pt(px(10.))
                        .pb(px(4.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(12.5))
                                .text_color(look.text)
                                .child(kbd_box(paint_arrow_down, look.text))
                                .child(kbd_box(paint_arrow_up, look.text))
                                .child(div().ml(px(4.)).child("To navigate")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(12.5))
                                .text_color(look.text)
                                .child(kbd_box(paint_enter_glyph, look.text))
                                .child(div().ml(px(4.)).child("To select")),
                        ),
                )
            })
            .into_any_element()
    }
}

fn paint_chevron(bounds: Bounds<Pixels>, open: bool, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| {
        if open {
            point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s))
        } else {
            // Rotate -90deg around (12, 12): (x', y') = (y, 24 - x)
            point(
                bounds.origin.x + px(vy * s),
                bounds.origin.y + px((24. - vx) * s),
            )
        }
    };
    let mut b = PathBuilder::stroke(px(1.8 * s));
    b.move_to(p(6.5, 9.5));
    b.line_to(p(12., 15.));
    b.line_to(p(17.5, 9.5));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_check(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 20.;
    let p = |vx: f32, vy: f32| {
        point(
            bounds.origin.x + px(vx * (14. / 24.) * s + 3. * s),
            bounds.origin.y + px(vy * (14. / 24.) * s + 3. * s),
        )
    };
    let mut b = PathBuilder::stroke(px(2.0 * s));
    b.move_to(p(6., 12.5));
    b.line_to(p(10., 16.5));
    b.line_to(p(18., 7.5));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_x(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.8 * s));
    b.move_to(p(6.5, 6.5));
    b.line_to(p(17.5, 17.5));
    b.move_to(p(17.5, 6.5));
    b.line_to(p(6.5, 17.5));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_arrow_down(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.9 * s));
    b.move_to(p(12., 5.));
    b.line_to(p(12., 19.));
    b.move_to(p(7., 14.));
    b.line_to(p(12., 19.));
    b.line_to(p(17., 14.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_arrow_up(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.9 * s));
    b.move_to(p(12., 19.));
    b.line_to(p(12., 5.));
    b.move_to(p(7., 10.));
    b.line_to(p(12., 5.));
    b.line_to(p(17., 10.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_enter_glyph(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.9 * s));
    b.move_to(p(18., 6.));
    b.line_to(p(18., 12.5));
    b.cubic_bezier_to(p(16., 14.5), p(18., 14.5), p(16., 14.5));
    b.line_to(p(7., 14.5));
    b.move_to(p(10.5, 11.));
    b.line_to(p(7., 14.5));
    b.line_to(p(10.5, 18.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}
