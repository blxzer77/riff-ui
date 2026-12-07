//! riff-uiux `CodeBlock`: code on a white card inside a light-gray tray, with
//! filename/language header, animated copy button, optional line numbers,
//! highlighted lines, horizontal scroll or wrapping, max height scrolling, and
//! built-in syntax highlighting for JS/TS, JSON, Bash, and Python.

pub(crate) mod highlight;
mod style;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, Context, Corners, ElementId, Entity, FontWeight,
    HighlightStyle, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledText, Task, Window, canvas, div, point, prelude::FluentBuilder as _, px,
    size,
};

use crate::paint::{self, Scale};
use crate::theme::RiffTheme;
use highlight::{TokenKind, language_name, normalize_source, resolve_lang, to_lines, tokenize};
use style::{
    CODE_FONT_SIZE, CODE_LINE_HEIGHT, COPY_ICON_SIZE, COPY_SIZE, HEAD_GAP, HEAD_HEIGHT,
    HEAD_PAD_LEFT, HEAD_PAD_RIGHT, LABEL_FONT_SIZE, LABEL_LINE_HEIGHT, LINE_PAD_X, LN_PAD_LEFT,
    LN_PAD_RIGHT, Look, MARK_EDGE_WIDTH, PAD, PRE_PAD_Y,
};

pub type CodeCopyHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

const COPIED_DURATION: Duration = Duration::from_millis(1400);

#[derive(Clone, Copy, Debug, Default)]
pub struct CodeBlockPin {
    pub copy_hover: bool,
    pub copy_focus: bool,
    pub copied: bool,
}

struct CodeBlockState {
    copy_hovered: bool,
    copied_until: Option<Instant>,
    _reset_task: Option<Task<()>>,
}

impl CodeBlockState {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            copy_hovered: false,
            copied_until: None,
            _reset_task: None,
        }
    }

    fn is_copied(&self) -> bool {
        self.copied_until.is_some_and(|t| Instant::now() < t)
    }
}

/// Syntax-highlighted code block matching riff-uiux's `CodeBlock`.
#[derive(IntoElement)]
pub struct CodeBlock {
    id: ElementId,
    code: SharedString,
    language: Option<SharedString>,
    filename: Option<SharedString>,
    show_line_numbers: bool,
    highlight_lines: Vec<usize>,
    wrap: bool,
    max_height: Option<Pixels>,
    copyable: bool,
    width: Option<Pixels>,
    on_copy: Option<CodeCopyHandler>,
    pin: CodeBlockPin,
}

impl CodeBlock {
    pub fn new(id: impl Into<ElementId>, code: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            code: code.into(),
            language: None,
            filename: None,
            show_line_numbers: false,
            highlight_lines: Vec::new(),
            wrap: false,
            max_height: None,
            copyable: true,
            width: None,
            on_copy: None,
            pin: CodeBlockPin::default(),
        }
    }

    pub fn language(mut self, language: impl Into<SharedString>) -> Self {
        let l = language.into();
        self.language = (!l.is_empty()).then_some(l);
        self
    }

    pub fn filename(mut self, filename: impl Into<SharedString>) -> Self {
        let f = filename.into();
        self.filename = (!f.is_empty()).then_some(f);
        self
    }

    pub fn show_line_numbers(mut self, show: bool) -> Self {
        self.show_line_numbers = show;
        self
    }

    pub fn highlight_lines(mut self, lines: impl IntoIterator<Item = usize>) -> Self {
        self.highlight_lines = lines.into_iter().collect();
        self
    }

    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    pub fn max_height(mut self, max_height: Pixels) -> Self {
        self.max_height = Some(max_height);
        self
    }

    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_copy(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Rc::new(handler));
        self
    }

    pub fn pin(mut self, pin: CodeBlockPin) -> Self {
        self.pin = pin;
        self
    }
}

fn paint_copy_icon(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 16.;
    let sy = bounds.size.height / 16.;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);
    let sw = sx * 1.4;

    // Front rounded rect: x=5.5, y=5.5, w=8.5, h=8.5, rx=2
    let rect_bounds = Bounds::new(p(5.5, 5.5), size(sx * 8.5, sy * 8.5));
    let r = sx * 2.;
    let mut b = PathBuilder::stroke(sw);
    let (l, t, rt, bt) = (
        rect_bounds.left(),
        rect_bounds.top(),
        rect_bounds.right(),
        rect_bounds.bottom(),
    );
    let radii = point(r, r);
    b.move_to(point(l + r, t));
    b.line_to(point(rt - r, t));
    b.arc_to(radii, px(0.), false, true, point(rt, t + r));
    b.line_to(point(rt, bt - r));
    b.arc_to(radii, px(0.), false, true, point(rt - r, bt));
    b.line_to(point(l + r, bt));
    b.arc_to(radii, px(0.), false, true, point(l, bt - r));
    b.line_to(point(l, t + r));
    b.arc_to(radii, px(0.), false, true, point(l + r, t));
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }

    // Back L-shaped outline: M10.5 3.75 v-.25 A1.5 1.5 0 0 0 9 2 H3.5 A1.5 1.5 0 0 0 2 3.5 V9 A1.5 1.5 0 0 0 3.5 10.5 h.25
    let r2 = sx * 1.5;
    let radii2 = point(r2, r2);
    let mut back = PathBuilder::stroke(sw);
    back.move_to(p(10.5, 3.75));
    back.line_to(p(10.5, 3.5));
    back.arc_to(radii2, px(0.), false, false, p(9., 2.));
    back.line_to(p(3.5, 2.));
    back.arc_to(radii2, px(0.), false, false, p(2., 3.5));
    back.line_to(p(2., 9.));
    back.arc_to(radii2, px(0.), false, false, p(3.5, 10.5));
    back.line_to(p(3.75, 10.5));
    if let Ok(path) = back.build() {
        window.paint_path(path, color);
    }
}

fn paint_check_icon(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 16.;
    let sy = bounds.size.height / 16.;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);
    let mut b = PathBuilder::stroke(sx * 1.7);
    b.move_to(p(3.5, 8.4));
    b.line_to(p(6.6, 11.3));
    b.line_to(p(12.5, 4.9));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn token_color(kind: TokenKind, look: &Look) -> Hsla {
    match kind {
        TokenKind::Com => look.tok_com,
        TokenKind::Str => look.tok_str,
        TokenKind::Kw => look.tok_kw,
        TokenKind::Num => look.tok_num,
        TokenKind::Lit => look.tok_lit,
        TokenKind::Fn => look.tok_fn,
        TokenKind::Key => look.tok_key,
        TokenKind::Var => look.tok_var,
    }
}

fn measure_mono_ch(font_mono: &SharedString, window: &mut Window) -> Pixels {
    let mut f = gpui_kit::font(font_mono.clone());
    f.weight = FontWeight::NORMAL;
    let run = gpui_kit::TextRun {
        len: 1,
        font: f,
        color: Hsla::black(),
        ..Default::default()
    };
    window
        .text_system()
        .shape_line("0".into(), CODE_FONT_SIZE, &[run], None)
        .width
}

impl RenderOnce for CodeBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::from_theme(&theme);
        let state_entity: Entity<CodeBlockState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| CodeBlockState::new(cx));

        let (copy_hovered, is_copied_live) = {
            let st = state_entity.read(cx);
            (st.copy_hovered, st.is_copied())
        };
        let is_copied = self.pin.copied || is_copied_live;

        let shown = normalize_source(self.code.as_ref());
        let lang = resolve_lang(self.language.as_deref());
        let lines = to_lines(tokenize(&shown, lang));
        let marked: HashSet<usize> = self.highlight_lines.into_iter().collect();

        let label = self
            .filename
            .clone()
            .or_else(|| language_name(self.language.as_deref()).map(SharedString::from));
        let show_header = label.is_some() || self.copyable;

        let digits = lines.len().max(1).to_string().len();
        let ch_w = measure_mono_ch(&theme.font_mono, window);
        let gutter_w = ch_w * digits as f32 + LN_PAD_LEFT + LN_PAD_RIGHT;

        // Build header
        let header_el = show_header.then(|| {
            let copy_el = self.copyable.then(|| {
                let hovered = copy_hovered || self.pin.copy_hover;
                let focused = self.pin.copy_focus;
                let bg = if hovered {
                    look.wash
                } else {
                    Hsla::transparent_black()
                };
                let fg = if is_copied || hovered {
                    look.ink
                } else {
                    look.icon
                };
                let copy_r = look.copy_radius;
                let focus_col = look.focus;
                let st_h = state_entity.clone();
                let st_c = state_entity.clone();
                let source_copy = self.code.clone();
                let on_copy = self.on_copy.clone();

                div()
                    .id((self.id.clone(), "copy"))
                    .role(Role::Button)
                    .aria_label(if is_copied { "Copied" } else { "Copy code" })
                    .relative()
                    .flex_none()
                    .size(COPY_SIZE)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(copy_r)
                    .bg(bg)
                    .cursor_pointer()
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            if s.copy_hovered != *h {
                                s.copy_hovered = *h;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(source_copy.to_string()));
                        st_c.update(cx, |s, cx| {
                            s.copied_until = Some(Instant::now() + COPIED_DURATION);
                            s._reset_task = Some(cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(COPIED_DURATION).await;
                                let _ = this.update(cx, |s, cx| {
                                    s.copied_until = None;
                                    cx.notify();
                                });
                            }));
                            cx.notify();
                        });
                        if let Some(cb) = &on_copy {
                            cb(source_copy.as_ref(), window, cx);
                        }
                    })
                    .child(
                        div().size(COPY_ICON_SIZE).flex_none().child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    if is_copied {
                                        paint_check_icon(bounds, fg, window);
                                    } else {
                                        paint_copy_icon(bounds, fg, window);
                                    }
                                },
                            )
                            .size_full(),
                        ),
                    )
                    .when(focused, |d| {
                        d.child(
                            div().absolute().inset_0().child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        paint::paint_focus_ring(
                                            bounds,
                                            copy_r,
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
            });

            div()
                .flex_none()
                .h(HEAD_HEIGHT)
                .pl(HEAD_PAD_LEFT)
                .pr(HEAD_PAD_RIGHT)
                .flex()
                .items_center()
                .gap(HEAD_GAP)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(LABEL_FONT_SIZE)
                        .line_height(LABEL_LINE_HEIGHT)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .when_some(label, |d, l| d.child(l)),
                )
                .when_some(copy_el, |d, btn| d.child(btn))
        });

        // Build highlighted lines
        let line_els: Vec<AnyElement> = lines
            .into_iter()
            .enumerate()
            .map(|(i, toks)| {
                let line_no = i + 1;
                let is_marked = marked.contains(&line_no);
                let mut line_text = String::new();
                let mut highlights: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
                for (kind, part) in toks {
                    let start = line_text.len();
                    line_text.push_str(&part);
                    let end = line_text.len();
                    if let Some(k) = kind {
                        highlights.push((
                            start..end,
                            HighlightStyle {
                                color: Some(token_color(k, &look)),
                                ..Default::default()
                            },
                        ));
                    }
                }
                if line_text.is_empty() {
                    line_text.push(' ');
                }
                let styled = StyledText::new(line_text).with_highlights(highlights);

                let mark_edge = look.mark_edge;

                div()
                    .relative()
                    .w_full()
                    .min_h(CODE_LINE_HEIGHT)
                    .flex()
                    .items_start()
                    .when(!self.show_line_numbers, |d| d.px(LINE_PAD_X))
                    .when(self.show_line_numbers, |d| d.pr(LINE_PAD_X))
                    .when(is_marked, |d| {
                        d.bg(look.mark).child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(MARK_EDGE_WIDTH)
                                .bg(mark_edge),
                        )
                    })
                    .when(self.show_line_numbers, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .w(gutter_w)
                                .pl(LN_PAD_LEFT)
                                .pr(LN_PAD_RIGHT)
                                .flex()
                                .justify_end()
                                .text_size(CODE_FONT_SIZE)
                                .line_height(CODE_LINE_HEIGHT)
                                .text_color(if is_marked { look.muted } else { look.faint })
                                .child(line_no.to_string()),
                        )
                    })
                    .child(
                        div()
                            .when(self.wrap, |d| d.flex_1().min_w_0())
                            .when(!self.wrap, |d| d.flex_1().whitespace_nowrap())
                            .text_size(CODE_FONT_SIZE)
                            .line_height(CODE_LINE_HEIGHT)
                            .text_color(look.ink)
                            .child(styled),
                    )
                    .into_any_element()
            })
            .collect();

        let card_r = look.card_radius;
        let card_shadows = look.card_shadows.clone();
        let card_bg = look.bg;

        let scroll_content = div()
            .w_full()
            .py(PRE_PAD_Y)
            .font_family(theme.font_mono.clone())
            .text_size(CODE_FONT_SIZE)
            .line_height(CODE_LINE_HEIGHT)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .children(line_els);

        let card = div()
            .relative()
            .w_full()
            .min_w_0()
            .rounded(card_r)
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| {
                            paint::drop_shadows(bounds, card_r, &card_shadows, window);
                            window.paint_quad(gpui_kit::quad(
                                bounds,
                                Corners::all(card_r),
                                card_bg,
                                gpui_kit::Edges::all(px(0.)),
                                Hsla::transparent_black(),
                                gpui_kit::BorderStyle::Solid,
                            ));
                        },
                    )
                    .size_full(),
                ),
            )
            .child(
                div()
                    .id((self.id.clone(), "scroll"))
                    .w_full()
                    .min_w_0()
                    .rounded(card_r)
                    .overflow_hidden()
                    .when_some(self.max_height, |d, mh| d.max_h(mh).overflow_y_scroll())
                    .when(!self.wrap, |d| d.overflow_x_scroll())
                    .child(scroll_content),
            );

        div()
            .id(self.id)
            .relative()
            .min_w_0()
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .p(PAD)
            .rounded(look.radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .flex()
            .flex_col()
            .when_some(header_el, |d, head| d.child(head))
            .child(card)
    }
}
