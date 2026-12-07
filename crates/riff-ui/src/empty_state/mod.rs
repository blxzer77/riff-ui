//! riff-uiux `EmptyState`: placeholder for an empty list, table, or panel —
//! an icon on a soft tile, a title, one balanced line of text, and optional
//! actions, framed in a dashed drop area or bare inside a panel.

mod style;
#[cfg(test)]
mod tests;

use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, Corners, Edges, FontWeight, Hsla, IntoElement,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, SharedString, Styled as _, Window, canvas,
    div, point, prelude::FluentBuilder as _, px, quad, svg,
};

use crate::button::ButtonIcon;
use crate::paint;
use crate::theme::RiffTheme;
use style::{
    ACTION_GAP_TOP, ACTION_ITEM_GAP, COMPACT_BREAKPOINT, COMPACT_PAD_BOTTOM, COMPACT_PAD_TOP,
    COMPACT_PAD_X, ICON_SIZE, Look, PAD_BOTTOM, PAD_TOP, PAD_X, TEXT_FONT_SIZE, TEXT_GAP,
    TEXT_LINE_HEIGHT, TEXT_MAX_WIDTH, TILE_RADIUS, TILE_SIZE, TITLE_FONT_SIZE, TITLE_GAP,
    TITLE_LINE_HEIGHT,
};

/// What appears in the 44×44 icon tile above the title.
pub enum EmptyStateIcon {
    /// The default 20px document outline icon.
    Default,
    /// A Lucide icon or SVG asset path.
    Icon(ButtonIcon),
    /// A custom element rendered inside the 44×44 tile.
    Custom(AnyElement),
    /// Omit the icon tile completely so the title moves up.
    None,
}

/// An empty-state placeholder matching riff-uiux's `EmptyState`.
///
/// ```ignore
/// EmptyState::new("No schedules yet")
///     .text("Runs you ask an agent to repeat show up here, with their next time.")
///     .action(Button::new("new", "New schedule").secondary().small());
/// ```
#[derive(IntoElement)]
pub struct EmptyState {
    title: SharedString,
    text: Option<SharedString>,
    actions: Vec<AnyElement>,
    icon: EmptyStateIcon,
    bare: bool,
    tall: bool,
    width: Option<Pixels>,
    height: Option<Pixels>,
    min_height: Option<Pixels>,
    max_width: Option<Pixels>,
}

impl EmptyState {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            text: None,
            actions: Vec::new(),
            icon: EmptyStateIcon::Default,
            bare: false,
            tall: false,
            width: None,
            height: None,
            min_height: None,
            max_width: None,
        }
    }

    /// Supporting description shown beneath the title (max 430px wide).
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        let t = text.into();
        self.text = (!t.is_empty()).then_some(t);
        self
    }

    /// Appends one primary/secondary action control beneath the description.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Appends multiple actions laid out in a centered wrapping row.
    pub fn actions(mut self, actions: impl IntoIterator<Item = AnyElement>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// Replaces the default file glyph with a Lucide icon or SVG asset.
    pub fn icon(mut self, icon: impl Into<ButtonIcon>) -> Self {
        self.icon = EmptyStateIcon::Icon(icon.into());
        self
    }

    /// Replaces the glyph with a custom element inside the 44×44 tile.
    pub fn custom_icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = EmptyStateIcon::Custom(icon.into_any_element());
        self
    }

    /// Removes the icon tile (`icon={null}`).
    pub fn no_icon(mut self) -> Self {
        self.icon = EmptyStateIcon::None;
        self
    }

    /// Removes the dashed frame and background padding.
    pub fn bare(mut self, bare: bool) -> Self {
        self.bare = bare;
        self
    }

    /// Fills its parent's height and centers vertically.
    pub fn tall(mut self, tall: bool) -> Self {
        self.tall = tall;
        self
    }

    /// Explicit width.
    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Explicit height.
    pub fn h(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Explicit minimum height.
    pub fn min_h(mut self, min_height: Pixels) -> Self {
        self.min_height = Some(min_height);
        self
    }

    /// Explicit maximum width.
    pub fn max_w(mut self, max_width: Pixels) -> Self {
        self.max_width = Some(max_width);
        self
    }
}

/// Paints the default riff-uiux 24×24 document glyph (strokeWidth 1.75) inside `bounds`.
fn paint_default_file_icon(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 24.;
    let sy = bounds.size.height / 24.;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);
    let sw = sx * 1.75;

    // Outer document body with folded top-right corner (24×24 viewBox).
    let mut body = PathBuilder::stroke(sw);
    body.move_to(p(13., 2.5));
    body.line_to(p(13., 6.));
    body.curve_to(p(16., 9.), p(13., 8.5));
    body.line_to(p(19.5, 9.));
    if let Ok(path) = body.build() {
        window.paint_path(path, color);
    }

    let mut outline = PathBuilder::stroke(sw);
    outline.move_to(p(20., 10.66));
    outline.line_to(p(20., 18.));
    outline.curve_to(p(16., 22.), p(20., 21.8));
    outline.line_to(p(8., 22.));
    outline.curve_to(p(4., 18.), p(4., 21.8));
    outline.line_to(p(4., 6.));
    outline.curve_to(p(8., 2.), p(4., 2.2));
    outline.line_to(p(12., 2.));
    outline.curve_to(p(14.1, 3.1), p(13.2, 2.));
    outline.line_to(p(18.83, 7.83));
    outline.curve_to(p(20., 10.66), p(20., 9.0));
    if let Ok(path) = outline.build() {
        window.paint_path(path, color);
    }

    // Two inner text lines: M8 13 H12 and M8 17 H16.
    let mut l1 = PathBuilder::stroke(sw);
    l1.move_to(p(8., 13.));
    l1.line_to(p(12., 13.));
    if let Ok(path) = l1.build() {
        window.paint_path(path, color);
    }

    let mut l2 = PathBuilder::stroke(sw);
    l2.move_to(p(8., 17.));
    l2.line_to(p(16., 17.));
    if let Ok(path) = l2.build() {
        window.paint_path(path, color);
    }
}

impl RenderOnce for EmptyState {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let compact = window.viewport_size().width <= COMPACT_BREAKPOINT;
        let has_icon = !matches!(self.icon, EmptyStateIcon::None);

        let icon_el: Option<AnyElement> = match self.icon {
            EmptyStateIcon::None => None,
            EmptyStateIcon::Default => {
                let col = look.icon;
                Some(
                    div()
                        .flex_none()
                        .size(ICON_SIZE)
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    paint_default_file_icon(bounds, col, window);
                                },
                            )
                            .size_full(),
                        )
                        .into_any_element(),
                )
            }
            EmptyStateIcon::Icon(icon) => Some(
                svg()
                    .path(icon.0)
                    .size(ICON_SIZE)
                    .text_color(look.icon)
                    .flex_none()
                    .into_any_element(),
            ),
            EmptyStateIcon::Custom(el) => Some(el),
        };

        let tile_el = icon_el.map(|glyph| {
            div()
                .flex_none()
                .size(TILE_SIZE)
                .flex()
                .items_center()
                .justify_center()
                .rounded(TILE_RADIUS)
                .bg(look.tile)
                .border_1()
                .border_color(look.tile_line)
                .shadow(vec![look.tile_shadow.clone()])
                .text_color(look.icon)
                .child(glyph)
        });

        let (pad_top, pad_x, pad_bottom) = if self.bare {
            (px(0.), px(0.), px(0.))
        } else if compact {
            (
                COMPACT_PAD_TOP + px(1.),
                COMPACT_PAD_X + px(1.),
                COMPACT_PAD_BOTTOM + px(1.),
            )
        } else {
            (PAD_TOP + px(1.), PAD_X + px(1.), PAD_BOTTOM + px(1.))
        };

        let frame_bg = look.frame;
        let frame_line = look.line;
        let frame_radius = look.radius;
        let bare = self.bare;

        let title_el = if self.title.contains('\n') || self.title.len() > 60 {
            div()
                .w_full()
                .text_center()
                .text_size(TITLE_FONT_SIZE)
                .line_height(TITLE_LINE_HEIGHT)
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.title)
                .child(self.title)
                .into_any_element()
        } else {
            paint::tracked_text_el(
                self.title,
                theme.font_family.clone(),
                TITLE_FONT_SIZE,
                TITLE_LINE_HEIGHT,
                FontWeight::MEDIUM,
                paint::tracking(TITLE_FONT_SIZE),
                look.title,
                window,
            )
        };

        div()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .min_w_0()
            .font_family(theme.font_family.clone())
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .when_some(self.height, |d, h| d.h(h))
            .when_some(self.min_height, |d, mh| d.min_h(mh))
            .when_some(self.max_width, |d, mw| d.max_w(mw))
            .when(self.tall, |d| {
                d.justify_center()
                    .when(self.height.is_none() && self.min_height.is_none(), |d| {
                        d.min_h_full().h_full()
                    })
            })
            .when(!bare, |d| {
                d.pt(pad_top)
                    .px(pad_x)
                    .pb(pad_bottom)
                    .rounded(frame_radius)
                    .child(
                        div().absolute().inset_0().child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    window.paint_quad(quad(
                                        bounds,
                                        Corners::all(frame_radius),
                                        frame_bg,
                                        Edges::all(px(1.)),
                                        frame_line,
                                        BorderStyle::Dashed,
                                    ));
                                },
                            )
                            .size_full(),
                        ),
                    )
            })
            .when_some(tile_el, |d, tile| d.child(tile))
            .child(
                div()
                    .max_w_full()
                    .flex()
                    .justify_center()
                    .when(has_icon, |d| d.mt(TITLE_GAP))
                    .child(title_el),
            )
            .when_some(self.text, |d, text| {
                let mut f = gpui_kit::font(theme.font_family.clone());
                f.weight = FontWeight::NORMAL;
                let run = gpui_kit::TextRun {
                    len: text.len(),
                    font: f,
                    color: look.text,
                    ..Default::default()
                };
                let natural_w = window
                    .text_system()
                    .shape_line(text.clone(), TEXT_FONT_SIZE, &[run], None)
                    .width;
                let text_el: AnyElement =
                    if !text.contains('\n') && natural_w <= TEXT_MAX_WIDTH - px(4.) {
                        paint::tracked_text_el(
                            text,
                            theme.font_family.clone(),
                            TEXT_FONT_SIZE,
                            TEXT_LINE_HEIGHT,
                            FontWeight::NORMAL,
                            paint::tracking(TEXT_FONT_SIZE),
                            look.text,
                            window,
                        )
                    } else {
                        div()
                            .w_full()
                            .text_center()
                            .text_size(TEXT_FONT_SIZE)
                            .line_height(TEXT_LINE_HEIGHT)
                            .text_color(look.text)
                            .child(text)
                            .into_any_element()
                    };
                d.child(
                    div()
                        .max_w(TEXT_MAX_WIDTH)
                        .w_full()
                        .mt(TEXT_GAP)
                        .flex()
                        .justify_center()
                        .child(text_el),
                )
            })
            .when(!self.actions.is_empty(), |d| {
                d.child(
                    div()
                        .mt(ACTION_GAP_TOP)
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(ACTION_ITEM_GAP)
                        .children(self.actions),
                )
            })
    }
}
