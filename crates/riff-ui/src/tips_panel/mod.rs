//! riff-uiux `TipsPanel`: grid of actionable tips framed in a tray + card,
//! where taking an action transitions a tip into a checked done state.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, div, font, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px,
};

use crate::paint::{format_grouped, hex, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_CARD_HEIGHT, MAX_WIDTH, ONE_COL_BP, TWO_COL_BP};

/// Piece of a [`Tip`] description — plain text or an inline `<Kbd>` cap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TipTextPart {
    Text(SharedString),
    Kbd(SharedString),
}

pub type TipActionHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// One tip card inside [`TipsPanel`].
#[derive(Clone)]
pub struct Tip {
    pub id: SharedString,
    pub title: SharedString,
    pub description: Vec<TipTextPart>,
    pub action: SharedString,
    pub done_label: SharedString,
    pub primary: bool,
    pub on_action: Option<TipActionHandler>,
}

impl Tip {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
        action: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: vec![TipTextPart::Text(description.into())],
            action: action.into(),
            done_label: "Done".into(),
            primary: false,
            on_action: None,
        }
    }

    pub fn description_parts(mut self, parts: impl IntoIterator<Item = TipTextPart>) -> Self {
        self.description = parts.into_iter().collect();
        self
    }

    pub fn done_label(mut self, label: impl Into<SharedString>) -> Self {
        self.done_label = label.into();
        self
    }

    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    pub fn on_action(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }
}

struct PanelState {
    done: BTreeSet<String>,
    card_width: Cell<Pixels>,
}

/// Grid of short actionable tips framed in a gray tray with a scrollable white card.
#[derive(IntoElement)]
pub struct TipsPanel {
    id: ElementId,
    title: SharedString,
    tips: Vec<Tip>,
    close_label: SharedString,
    on_close: Option<TipActionHandler>,
    width: Option<Pixels>,
    initial_done: Vec<SharedString>,
}

impl TipsPanel {
    pub fn new(id: impl Into<ElementId>, tips: Vec<Tip>) -> Self {
        Self {
            id: id.into(),
            title: "Tips".into(),
            tips,
            close_label: "Close".into(),
            on_close: None,
            width: None,
            initial_done: Vec::new(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = label.into();
        self
    }

    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn initial_done(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.initial_done = ids.into_iter().map(Into::into).collect();
        self
    }
}

impl RenderOnce for TipsPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let init_done: BTreeSet<String> = self.initial_done.iter().map(|s| s.to_string()).collect();

        let state: Entity<PanelState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                PanelState {
                    done: init_done,
                    card_width: Cell::new(MAX_WIDTH),
                }
            });

        let snap = state.read(cx);
        let done_set = snap.done.clone();
        let card_w = self
            .width
            .map(|w| (w - px(12.)).max(px(0.)))
            .unwrap_or_else(|| snap.card_width.get());

        // Deduplicate keys identically to `tips-panel.tsx` (`id`, `id#1`, ...)
        let mut seen: HashMap<String, usize> = HashMap::new();
        let keyed: Vec<(String, Tip)> = self
            .tips
            .into_iter()
            .map(|tip| {
                let raw = tip.id.to_string();
                let n = *seen.get(&raw).unwrap_or(&0);
                seen.insert(raw.clone(), n + 1);
                let key = if n == 0 { raw } else { format!("{raw}#{n}") };
                (key, tip)
            })
            .collect();

        let total = keyed.len();
        let done_count = keyed.iter().filter(|(k, _)| done_set.contains(k)).count();

        let cols = if card_w <= ONE_COL_BP {
            1
        } else if card_w <= TWO_COL_BP {
            2
        } else {
            3
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let head = div()
            .w_full()
            .pt(px(13.))
            .px(px(20.))
            .pb(px(12.))
            .flex()
            .items_baseline()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .min_w_0()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(22.))
                    .text_color(look.ink)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .font(tnum_font)
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child(format!(
                        "{}/{} done",
                        format_grouped(done_count as u64),
                        format_grouped(total as u64)
                    )),
            );

        let mut grid = div().w_full().p(px(14.)).flex().flex_col().gap(px(12.));

        for chunk in keyed.chunks(cols) {
            let mut row = div().w_full().flex().items_stretch().gap(px(12.));
            for (key, tip) in chunk {
                let is_done = done_set.contains(key);
                let st_click = state.clone();
                let key_click = key.clone();
                let on_action = tip.on_action.clone();

                let desc_el = render_tip_description(&tip.description, &look);

                let footer_el: AnyElement = if is_done {
                    div()
                        .min_h(px(30.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(20.))
                        .text_color(look.ok)
                        .child(check_circle_icon(look.ok))
                        .child(tip.done_label.clone())
                        .into_any_element()
                } else {
                    action_button_el(
                        ElementId::from((self.id.clone(), format!("act-{key}"))),
                        tip.action.clone(),
                        tip.primary,
                        &look,
                        move |window, cx| {
                            st_click.update(cx, |s, cx| {
                                s.done.insert(key_click.clone());
                                cx.notify();
                            });
                            if let Some(cb) = &on_action {
                                cb(window, cx);
                            }
                        },
                    )
                };

                let tile = div()
                    .flex_1()
                    .min_w_0()
                    .pt(px(16.))
                    .px(px(16.))
                    .pb(px(14.))
                    .border_1()
                    .border_color(look.line)
                    .rounded(look.tip_radius)
                    .when(is_done, |d| d.bg(look.done_bg))
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(
                        div()
                            .w_full()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(20.))
                            .text_color(look.ink)
                            .child(tip.title.clone()),
                    )
                    .child(desc_el)
                    .child(footer_el);

                row = row.child(tile);
            }
            for _ in chunk.len()..cols {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px(px(16.))
                        .border_1()
                        .border_color(Hsla::transparent_black()),
                );
            }
            grid = grid.child(row);
        }

        let st_measure = state;
        let card = div()
            .id(ElementId::from((self.id.clone(), "scroll")))
            .relative()
            .w_full()
            .max_h(MAX_CARD_HEIGHT)
            .overflow_y_scroll()
            .bg(look.card)
            .border_1()
            .border_color(look.line)
            .rounded(look.card_radius)
            .shadow(look.card_shadow.clone())
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b, _, cx| {
                            if b.size.width > px(0.) {
                                st_measure.update(cx, |s, _| s.card_width.set(b.size.width));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(grid);

        let has_foot = self.on_close.is_some();
        let foot = self.on_close.map(|on_close| {
            div()
                .w_full()
                .pt(px(8.))
                .px(px(10.))
                .pb(px(10.))
                .flex()
                .items_center()
                .child(action_button_el(
                    ElementId::from((self.id.clone(), "close")),
                    self.close_label.clone(),
                    false,
                    &look,
                    move |window, cx| on_close(window, cx),
                ))
        });

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .bg(look.tray)
            .p(px(6.))
            .when(!has_foot, |d| d.pb(px(8.)))
            .rounded(look.tray_radius)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(head)
            .child(card)
            .when_some(foot, |d, f| d.child(f))
    }
}

fn render_tip_description(parts: &[TipTextPart], look: &Look) -> gpui_kit::Div {
    let has_kbd = parts.iter().any(|p| matches!(p, TipTextPart::Kbd(_)));
    if !has_kbd {
        let joined: String = parts
            .iter()
            .map(|p| match p {
                TipTextPart::Text(s) | TipTextPart::Kbd(s) => s.as_ref(),
            })
            .collect();
        return div()
            .flex_1()
            .w_full()
            .mt(px(6.))
            .mb(px(14.))
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.muted)
            .child(joined);
    }

    let mut flow = div()
        .flex_1()
        .w_full()
        .mt(px(6.))
        .mb(px(14.))
        .flex()
        .flex_wrap()
        .items_center()
        .content_start();

    for part in parts {
        match part {
            TipTextPart::Text(s) => {
                // Split into word tokens preserving spaces so inline Kbd wraps naturally
                let mut rest = s.as_ref();
                while !rest.is_empty() {
                    let word_end = rest
                        .find(|c: char| c.is_whitespace())
                        .map(|i| {
                            let after = &rest[i..];
                            let ws_len = after
                                .find(|c: char| !c.is_whitespace())
                                .unwrap_or(after.len());
                            i + ws_len
                        })
                        .unwrap_or(rest.len());
                    let tok = &rest[..word_end];
                    flow = flow.child(
                        div()
                            .h(px(20.))
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(look.muted)
                            .child(tok.to_owned()),
                    );
                    rest = &rest[word_end..];
                }
            }
            TipTextPart::Kbd(cap) => {
                flow = flow.child(
                    div()
                        .min_w(px(20.))
                        .h(px(20.))
                        .px(px(5.))
                        .mx(px(1.))
                        .rounded(look.kbd_radius)
                        .bg(look.btn_bg)
                        .shadow(look.kbd_shadow.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(11.))
                        .text_color(look.ink)
                        .child(cap.clone()),
                );
            }
        }
    }
    flow
}

fn action_button_el(
    id: ElementId,
    label: SharedString,
    primary: bool,
    look: &Look,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover_bg = look.btn_hover;
    let p_top = look.primary_top;
    let p_bot = look.primary_bot;
    let ph_top = look.primary_hover_top;
    let ph_bot = look.primary_hover_bot;

    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .test_support()
        .min_h(px(30.))
        .py(px(5.))
        .px(px(12.))
        .rounded(look.btn_radius)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .line_height(px(20.))
        .cursor(CursorStyle::PointingHand)
        .when(primary, |d| {
            d.bg(linear_gradient(
                180.,
                linear_color_stop(p_top, 0.),
                linear_color_stop(p_bot, 1.),
            ))
            .text_color(look.primary_fg)
            .shadow(look.primary_shadow.clone())
            .hover(move |s| {
                s.bg(linear_gradient(
                    180.,
                    linear_color_stop(ph_top, 0.),
                    linear_color_stop(ph_bot, 1.),
                ))
            })
        })
        .when(!primary, |d| {
            d.bg(look.btn_bg)
                .text_color(look.ink)
                .shadow(look.btn_shadow.clone())
                .hover(move |s| s.bg(hover_bg))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label)
        .into_any_element()
}

fn check_circle_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| (),
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let s = b.size.width / 16.0;
                    let pt = |x: f32, y: f32| point(b.origin.x + s * x, b.origin.y + s * y);
                    // Filled circle r=7 at (8,8) via 4 quarter arcs
                    let mut fb = PathBuilder::fill();
                    fb.move_to(pt(15., 8.));
                    fb.arc_to(point(s * 7., s * 7.), px(0.), false, true, pt(8., 15.));
                    fb.arc_to(point(s * 7., s * 7.), px(0.), false, true, pt(1., 8.));
                    fb.arc_to(point(s * 7., s * 7.), px(0.), false, true, pt(8., 1.));
                    fb.arc_to(point(s * 7., s * 7.), px(0.), false, true, pt(15., 8.));
                    fb.close();
                    if let Ok(p) = fb.build() {
                        window.paint_path(p, color);
                    }
                    let mut sb = PathBuilder::stroke(s * 1.6);
                    sb.move_to(pt(5.0, 8.2));
                    sb.line_to(pt(7.0, 10.2));
                    sb.line_to(pt(11.0, 6.0));
                    if let Ok(p) = sb.build() {
                        window.paint_path(p, hex(0xffffff));
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
