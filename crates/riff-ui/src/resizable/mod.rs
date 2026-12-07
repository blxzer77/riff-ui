//! riff-uiux `ResizablePanelGroup`, `ResizablePanel`, `ResizableHandle`:
//! percent-sized horizontal or vertical split panes with a 1px hairline and
//! 12px grab strip, optional pill grip, collapsible panes, keyboard resizing
//! (arrows, Shift+arrows, Home, End, Enter), and double-click reset.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Context, Corners, CursorStyle, ElementId, Entity, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, prelude::FluentBuilder as _,
    px, quad,
};

use crate::paint::{self, Scale};
use crate::theme::RiffTheme;
use style::{GRAB_STRIP, GRIP_LONG, GRIP_SHORT, LINE_WIDTH, Look};

pub type ResizableLayoutHandler = Rc<dyn Fn(&[f32], &mut Window, &mut App) + 'static>;

const EPS: f32 = 0.01;

/// Split orientation of a [`ResizablePanelGroup`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum ResizableDirection {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PanelConfig {
    pub min: f32,
    pub max: f32,
    pub collapsible: bool,
    pub collapsed: f32,
    pub initial: Option<f32>,
}

/// Computes normalized initial percentages summing to `100.0`.
pub(crate) fn compute_initial_sizes(configs: &[PanelConfig]) -> Vec<f32> {
    if configs.is_empty() {
        return Vec::new();
    }
    let known_count = configs.iter().filter(|c| c.initial.is_some()).count();
    let given: f32 = configs.iter().filter_map(|c| c.initial).sum();
    let share = if configs.len() > known_count {
        (100. - given).max(0.) / (configs.len() - known_count) as f32
    } else {
        0.
    };
    let mut next: Vec<f32> = configs.iter().map(|c| c.initial.unwrap_or(share)).collect();
    let total: f32 = next.iter().sum();
    let denom = if total > 0. { total } else { 1. };
    for s in &mut next {
        *s = (*s * 100.) / denom;
    }
    next
}

/// Exact port of riff-uiux `resizable.tsx` `shift()`.
pub(crate) fn shift(
    start: &[f32],
    cfg: &[PanelConfig],
    at: usize,
    delta: f32,
    keyboard: bool,
) -> Vec<f32> {
    let mut next = start.to_vec();
    if delta.abs() < EPS || at + 1 >= start.len() {
        return next;
    }
    let grow = if delta > 0. { at } else { at + 1 };
    let order: Vec<usize> = if delta > 0. {
        ((at + 1)..start.len()).collect()
    } else {
        (0..=at).rev().collect()
    };
    let g = cfg[grow];
    let mut want = delta.abs();
    let opening = g.collapsible && start[grow] <= g.collapsed + EPS && g.min > g.collapsed;
    if opening {
        if !keyboard && want < (g.min - g.collapsed) / 2. {
            return next;
        }
        want = want.max(g.min - g.collapsed);
    }
    want = want.min(g.max - start[grow]);
    if want <= EPS {
        return next;
    }
    let mut taken = 0.0_f32;
    for (idx_pos, &i) in order.iter().enumerate() {
        let c = cfg[i];
        let need = want - taken;
        if need <= EPS {
            break;
        }
        let room = (start[i] - c.min).max(0.);
        let open = !(c.collapsible && start[i] <= c.collapsed + EPS);
        if idx_pos == 0
            && c.collapsible
            && open
            && need > room + (c.min - c.collapsed) / 2.
            && start[grow] + (start[i] - c.collapsed) <= g.max + EPS
        {
            taken += start[i] - c.collapsed;
            next[i] = c.collapsed;
            break;
        }
        if !open {
            continue;
        }
        let take = room.min(need);
        next[i] = start[i] - take;
        taken += take;
    }
    if opening && taken < g.min - g.collapsed - EPS {
        return start.to_vec();
    }
    next[grow] = start[grow] + taken;
    next
}

/// One pane inside a [`ResizablePanelGroup`].
pub struct ResizablePanel {
    id: SharedString,
    default_size: Option<f32>,
    min_size: f32,
    max_size: f32,
    collapsible: bool,
    collapsed_size: f32,
    child: AnyElement,
}

impl ResizablePanel {
    pub fn new(id: impl Into<SharedString>, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            default_size: None,
            min_size: 0.,
            max_size: 100.,
            collapsible: false,
            collapsed_size: 0.,
            child: child.into_any_element(),
        }
    }

    pub fn default_size(mut self, pct: f32) -> Self {
        self.default_size = Some(pct);
        self
    }

    pub fn min_size(mut self, pct: f32) -> Self {
        self.min_size = pct;
        self
    }

    pub fn max_size(mut self, pct: f32) -> Self {
        self.max_size = pct;
        self
    }

    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    pub fn collapsed_size(mut self, pct: f32) -> Self {
        self.collapsed_size = pct;
        self
    }

    fn config(&self) -> PanelConfig {
        let min = self.min_size.clamp(0., 100.);
        PanelConfig {
            min,
            max: self.max_size.clamp(min, 100.),
            collapsible: self.collapsible,
            collapsed: self.collapsed_size.clamp(0., min),
            initial: self.default_size,
        }
    }
}

/// Divider handle placed between two [`ResizablePanel`]s.
#[derive(Clone, Debug)]
pub struct ResizableHandle {
    pub with_handle: bool,
    pub accessibility_label: SharedString,
}

impl Default for ResizableHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl ResizableHandle {
    pub fn new() -> Self {
        Self {
            with_handle: false,
            accessibility_label: "Resize".into(),
        }
    }

    pub fn with_handle(mut self, with_handle: bool) -> Self {
        self.with_handle = with_handle;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = label.into();
        self
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ResizablePin {
    pub hover_handle: Option<usize>,
    pub focus_handle: Option<usize>,
}

struct DragState {
    handle_index: usize,
    start_pointer: f32,
    total_pane_px: f32,
    start_sizes: Vec<f32>,
}

struct GroupState {
    sizes: Vec<f32>,
    panel_ids: Vec<SharedString>,
    restore: HashMap<SharedString, f32>,
    hovered_handle: Option<usize>,
    drag: Option<DragState>,
    handle_focus: Vec<FocusHandle>,
    group_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl GroupState {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            sizes: Vec::new(),
            panel_ids: Vec::new(),
            restore: HashMap::new(),
            hovered_handle: None,
            drag: None,
            handle_focus: Vec::new(),
            group_bounds: Rc::new(Cell::new(Bounds::default())),
        }
    }
}

/// Split-pane layout matching riff-uiux's `ResizablePanelGroup`.
#[derive(IntoElement)]
pub struct ResizablePanelGroup {
    id: ElementId,
    direction: ResizableDirection,
    keyboard_step: f32,
    width: Option<Pixels>,
    height: Option<Pixels>,
    panels: Vec<ResizablePanel>,
    handles: Vec<Option<ResizableHandle>>,
    on_layout: Option<ResizableLayoutHandler>,
    pin: ResizablePin,
}

impl ResizablePanelGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            direction: ResizableDirection::Horizontal,
            keyboard_step: 5.,
            width: None,
            height: None,
            panels: Vec::new(),
            handles: Vec::new(),
            on_layout: None,
            pin: ResizablePin::default(),
        }
    }

    pub fn direction(mut self, direction: ResizableDirection) -> Self {
        self.direction = direction;
        self
    }

    pub fn horizontal(self) -> Self {
        self.direction(ResizableDirection::Horizontal)
    }

    pub fn vertical(self) -> Self {
        self.direction(ResizableDirection::Vertical)
    }

    pub fn keyboard_step(mut self, pct: f32) -> Self {
        self.keyboard_step = pct.max(0.5);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn h(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Appends a pane. If a handle was not explicitly added before this pane
    /// (after a prior pane), a plain handle is placed automatically.
    pub fn panel(mut self, panel: ResizablePanel) -> Self {
        if !self.panels.is_empty() && self.handles.len() < self.panels.len() {
            self.handles.push(Some(ResizableHandle::new()));
        }
        self.panels.push(panel);
        self
    }

    /// Configures the handle separating the previous pane and the next pane.
    pub fn handle(mut self, handle: ResizableHandle) -> Self {
        if !self.panels.is_empty() {
            while self.handles.len() < self.panels.len() - 1 {
                self.handles.push(Some(ResizableHandle::new()));
            }
            if self.handles.len() == self.panels.len() - 1 {
                self.handles.push(Some(handle));
            } else if let Some(slot) = self.handles.last_mut() {
                *slot = Some(handle);
            }
        }
        self
    }

    pub fn on_layout(mut self, handler: impl Fn(&[f32], &mut Window, &mut App) + 'static) -> Self {
        self.on_layout = Some(Rc::new(handler));
        self
    }

    pub fn pin(mut self, pin: ResizablePin) -> Self {
        self.pin = pin;
        self
    }
}

impl RenderOnce for ResizablePanelGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let horizontal = self.direction == ResizableDirection::Horizontal;
        let state_entity: Entity<GroupState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| GroupState::new(cx));

        let configs: Vec<PanelConfig> = self.panels.iter().map(ResizablePanel::config).collect();
        let panel_ids: Vec<SharedString> = self.panels.iter().map(|p| p.id.clone()).collect();
        let handle_count = self.panels.len().saturating_sub(1);

        let (sizes, hovered_handle, dragging_handle, handle_focus, group_bounds_cell) =
            state_entity.update(cx, |s, cx| {
                if s.panel_ids != panel_ids || s.sizes.len() != configs.len() {
                    s.panel_ids = panel_ids.clone();
                    s.sizes = compute_initial_sizes(&configs);
                }
                while s.handle_focus.len() < handle_count {
                    s.handle_focus.push(cx.focus_handle());
                }
                s.handle_focus.truncate(handle_count);
                (
                    s.sizes.clone(),
                    s.hovered_handle,
                    s.drag.as_ref().map(|d| d.handle_index),
                    s.handle_focus.clone(),
                    s.group_bounds.clone(),
                )
            });

        let measured = group_bounds_cell.get();
        let container_axis_px = if horizontal {
            if measured.size.width > px(0.) {
                measured.size.width.as_f32()
            } else {
                self.width.map(Pixels::as_f32).unwrap_or(0.)
            }
        } else if measured.size.height > px(0.) {
            measured.size.height.as_f32()
        } else {
            self.height.map(Pixels::as_f32).unwrap_or(0.)
        };
        let pane_budget_px =
            (container_axis_px - handle_count as f32 * LINE_WIDTH.as_f32()).max(0.);

        let cfg_rc = Rc::new(configs);
        let ids_rc = Rc::new(panel_ids);
        let on_layout = self.on_layout.clone();

        let mut children: Vec<AnyElement> = Vec::with_capacity(self.panels.len() + handle_count);
        for (i, panel) in self.panels.into_iter().enumerate() {
            let pct = sizes.get(i).copied().unwrap_or(0.);
            let cfg = cfg_rc[i];
            let folded = cfg.collapsible && pct <= cfg.collapsed + EPS;
            let hidden = folded && pct <= EPS;

            let pane_px = if pane_budget_px > 0. {
                Some(px(pane_budget_px * pct / 100.))
            } else {
                None
            };

            let mut pane = div()
                .id(SharedString::from(format!("{}-pane-{i}", self.id)))
                .relative()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .when(horizontal, |d| {
                    d.h_full()
                        .when_some(pane_px, |d, w| d.w(w).flex_none())
                        .when(pane_px.is_none(), |d| d.flex_1())
                })
                .when(!horizontal, |d| {
                    d.w_full()
                        .when_some(pane_px, |d, h| d.h(h).flex_none())
                        .when(pane_px.is_none(), |d| d.flex_1())
                });

            if !hidden {
                pane = pane.child(panel.child);
            }
            children.push(pane.into_any_element());

            if i < handle_count {
                let handle = self
                    .handles
                    .get(i)
                    .and_then(Clone::clone)
                    .unwrap_or_default();
                let is_hovered = hovered_handle == Some(i) || self.pin.hover_handle == Some(i);
                let is_dragging = dragging_handle == Some(i);
                let fh = handle_focus[i].clone();
                let is_focused = self.pin.focus_handle == Some(i) || fh.is_focused(window);
                let line_col = if is_hovered || is_dragging || is_focused {
                    look.line_active
                } else {
                    look.line
                };

                let st_h = state_entity.clone();
                let st_down = state_entity.clone();
                let st_key = state_entity.clone();
                let cfg_k = cfg_rc.clone();
                let ids_k = ids_rc.clone();
                let on_layout_k = on_layout.clone();
                let on_layout_dbl = on_layout.clone();
                let cfg_dbl = cfg_rc.clone();
                let step_base = self.keyboard_step;
                let gb_down = group_bounds_cell.clone();
                let fh_down = fh.clone();
                let focus_col = look.focus;
                let grip_bg = look.grip;
                let grip_shadows = look.grip_shadows.clone();
                let with_handle = handle.with_handle;

                let mut handle_el = div()
                    .id(SharedString::from(format!("{}-handle-{i}", self.id)))
                    .role(Role::Splitter)
                    .aria_label(handle.accessibility_label)
                    .track_focus(&fh)
                    .relative()
                    .flex_none()
                    .when(horizontal, |d| {
                        d.w(LINE_WIDTH)
                            .h_full()
                            .bg(line_col)
                            .cursor(CursorStyle::ResizeLeftRight)
                    })
                    .when(!horizontal, |d| {
                        d.h(LINE_WIDTH)
                            .w_full()
                            .bg(line_col)
                            .cursor(CursorStyle::ResizeUpDown)
                    })
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            let next = if *h {
                                Some(i)
                            } else if s.hovered_handle == Some(i) {
                                None
                            } else {
                                s.hovered_handle
                            };
                            if s.hovered_handle != next {
                                s.hovered_handle = next;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        fh_down.focus(window, cx);
                        if ev.click_count >= 2 {
                            // Double-click resets the pane before this handle to its defaultSize.
                            let updated = st_down.update(cx, |s, cx| {
                                let init = cfg_dbl[i].initial?;
                                let delta = init - s.sizes[i];
                                let next = shift(&s.sizes, &cfg_dbl, i, delta, true);
                                s.sizes = next.clone();
                                cx.notify();
                                Some(next)
                            });
                            if let (Some(sizes), Some(cb)) = (updated, &on_layout_dbl) {
                                cb(&sizes, window, cx);
                            }
                            return;
                        }
                        let gb = gb_down.get();
                        let total_px = if horizontal {
                            (gb.size.width.as_f32() - handle_count as f32).max(1.)
                        } else {
                            (gb.size.height.as_f32() - handle_count as f32).max(1.)
                        };
                        st_down.update(cx, |s, cx| {
                            s.drag = Some(DragState {
                                handle_index: i,
                                start_pointer: if horizontal {
                                    ev.position.x.as_f32()
                                } else {
                                    ev.position.y.as_f32()
                                },
                                total_pane_px: total_px,
                                start_sizes: s.sizes.clone(),
                            });
                            cx.notify();
                        });
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        let step = step_base * if ev.keystroke.modifiers.shift { 2. } else { 1. };
                        let back = if horizontal { "left" } else { "up" };
                        let fwd = if horizontal { "right" } else { "down" };
                        let key = ev.keystroke.key.as_str();

                        let updated = st_key.update(cx, |s, cx| {
                            let next = if key == back || key == fwd {
                                let delta = if key == fwd { step } else { -step };
                                Some(shift(&s.sizes, &cfg_k, i, delta, true))
                            } else if key == "home" || key == "end" {
                                let target = if key == "home" {
                                    cfg_k[i].min
                                } else {
                                    cfg_k[i].max
                                };
                                Some(shift(&s.sizes, &cfg_k, i, target - s.sizes[i], true))
                            } else if key == "enter" {
                                let side = if cfg_k[i].collapsible {
                                    Some(i)
                                } else if cfg_k[i + 1].collapsible {
                                    Some(i + 1)
                                } else {
                                    None
                                };
                                side.map(|side| {
                                    let c = cfg_k[side];
                                    let pid = ids_k[side].clone();
                                    let sign = if side == i { 1. } else { -1. };
                                    if s.sizes[side] <= c.collapsed + EPS {
                                        let back_sz = s
                                            .restore
                                            .get(&pid)
                                            .copied()
                                            .or(c.initial)
                                            .unwrap_or(c.min)
                                            .clamp(c.min, c.max);
                                        shift(
                                            &s.sizes,
                                            &cfg_k,
                                            i,
                                            (back_sz - s.sizes[side]) * sign,
                                            true,
                                        )
                                    } else {
                                        s.restore.insert(pid, s.sizes[side]);
                                        shift(
                                            &s.sizes,
                                            &cfg_k,
                                            i,
                                            (c.collapsed - s.sizes[side]) * sign,
                                            false,
                                        )
                                    }
                                })
                            } else {
                                None
                            };

                            if let Some(next) = next {
                                let changed =
                                    next.iter().zip(&s.sizes).any(|(a, b)| (a - b).abs() >= EPS);
                                if changed {
                                    s.sizes = next.clone();
                                    cx.notify();
                                    return Some(next);
                                }
                            }
                            None
                        });
                        if let Some(sizes) = updated {
                            cx.stop_propagation();
                            if let Some(cb) = &on_layout_k {
                                cb(&sizes, window, cx);
                            }
                        }
                    });

                // Invisible 12px hit strip over the 1px line (+ focus ring inside the strip)
                let strip = div()
                    .absolute()
                    .when(horizontal, |d| {
                        d.top_0()
                            .bottom_0()
                            .left(px(-6.))
                            .w(GRAB_STRIP + LINE_WIDTH)
                    })
                    .when(!horizontal, |d| {
                        d.left_0().right_0().top(px(-6.)).h(GRAB_STRIP + LINE_WIDTH)
                    })
                    .when(is_focused, |d| {
                        d.child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    // Focus ring inside the grab strip (outline-offset: -2px)
                                    let inner = bounds.dilate(px(-4.));
                                    paint::paint_focus_ring(
                                        inner,
                                        px(2.),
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
                        )
                    });
                handle_el = handle_el.child(strip);

                if with_handle {
                    let (gw, gh) = if horizontal {
                        (GRIP_SHORT, GRIP_LONG)
                    } else {
                        (GRIP_LONG, GRIP_SHORT)
                    };
                    let grip = div()
                        .absolute()
                        .when(horizontal, |d| {
                            d.top_1_2().left_1_2().mt(-gh / 2.).ml(-gw / 2.).w(gw).h(gh)
                        })
                        .when(!horizontal, |d| {
                            d.top_1_2().left_1_2().mt(-gh / 2.).ml(-gw / 2.).w(gw).h(gh)
                        })
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    let r = bounds.size.width.min(bounds.size.height) / 2.;
                                    paint::drop_shadows(bounds, r, &grip_shadows, window);
                                    window.paint_quad(quad(
                                        bounds,
                                        Corners::all(r),
                                        grip_bg,
                                        gpui_kit::Edges::all(px(0.)),
                                        Hsla::transparent_black(),
                                        gpui_kit::BorderStyle::Solid,
                                    ));
                                },
                            )
                            .size_full(),
                        );
                    handle_el = handle_el.child(grip);
                }

                children.push(handle_el.into_any_element());
            }
        }

        let st_move = state_entity.clone();
        let st_up = state_entity.clone();
        let cfg_move = cfg_rc;
        let on_layout_move = on_layout;
        let gb_measure = group_bounds_cell;

        div()
            .id(self.id)
            .relative()
            .flex()
            .when(horizontal, |d| d.flex_row())
            .when(!horizontal, |d| d.flex_col())
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .when_some(self.height, |d, h| d.h(h))
            .when(self.height.is_none(), |d| d.h_full())
            .when(dragging_handle.is_some(), |d| {
                d.cursor(if horizontal {
                    CursorStyle::ResizeLeftRight
                } else {
                    CursorStyle::ResizeUpDown
                })
            })
            .on_mouse_move(move |ev: &MouseMoveEvent, window, cx| {
                let updated = st_move.update(cx, |s, cx| {
                    let Some(d) = &s.drag else {
                        return None;
                    };
                    let cur = if horizontal {
                        ev.position.x.as_f32()
                    } else {
                        ev.position.y.as_f32()
                    };
                    let delta = ((cur - d.start_pointer) / d.total_pane_px) * 100.;
                    let next = shift(&d.start_sizes, &cfg_move, d.handle_index, delta, false);
                    let changed = next.iter().zip(&s.sizes).any(|(a, b)| (a - b).abs() >= EPS);
                    if changed {
                        s.sizes = next.clone();
                        cx.notify();
                        Some(next)
                    } else {
                        None
                    }
                });
                if let Some(sizes) = updated {
                    cx.stop_propagation();
                    if let Some(cb) = &on_layout_move {
                        cb(&sizes, window, cx);
                    }
                }
            })
            .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                st_up.update(cx, |s, cx| {
                    if s.drag.is_some() {
                        s.drag = None;
                        cx.notify();
                    }
                });
            })
            .children(children)
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |bounds, _, _| {
                            gb_measure.set(bounds);
                        },
                        |_, (), _, _| {},
                    )
                    .size_full(),
                ),
            )
    }
}
