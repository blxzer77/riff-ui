//! Built-in 16×16 action icons matching `src/components/text-field.tsx`.

use gpui_kit::{
    App, Bounds, Hsla, IntoElement, ParentElement as _, PathBuilder, Pixels, RenderOnce, Styled,
    Window, canvas, div, point, px,
};

use super::style::ACTION_GLYPH_SIZE;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ActionGlyphKind {
    Clear,
    Eye,
    EyeOff,
    Copy,
    Check(f32),
}

#[derive(IntoElement)]
pub(super) struct ActionGlyph {
    kind: ActionGlyphKind,
    color: Hsla,
}

impl ActionGlyph {
    pub fn new(kind: ActionGlyphKind, color: Hsla) -> Self {
        Self { kind, color }
    }
}

impl RenderOnce for ActionGlyph {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let color = self.color;
        let kind = self.kind;
        div().size(ACTION_GLYPH_SIZE).flex_none().child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| match kind {
                    ActionGlyphKind::Clear => paint_clear(bounds, color, window),
                    ActionGlyphKind::Eye => paint_eye(bounds, color, window),
                    ActionGlyphKind::EyeOff => paint_eye_off(bounds, color, window),
                    ActionGlyphKind::Copy => paint_copy(bounds, color, window),
                    ActionGlyphKind::Check(p) => paint_check(bounds, color, p, window),
                },
            )
            .size_full(),
        )
    }
}

fn pt(bounds: Bounds<Pixels>, scale: f32, vx: f32, vy: f32) -> gpui_kit::Point<Pixels> {
    point(
        bounds.left() + px(scale * vx),
        bounds.top() + px(scale * vy),
    )
}

/// Filled circle (`cx=12, cy=12, r=9.75`) with even-odd × cut-out, matching ClearIcon.
fn paint_clear(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| pt(bounds, s, vx, vy);

    let mut b = PathBuilder::fill();
    b.move_to(p(12., 2.25));
    b.cubic_bezier_to(p(21.75, 12.), p(17.385, 2.25), p(21.75, 6.615));
    b.cubic_bezier_to(p(12., 21.75), p(21.75, 17.385), p(17.385, 21.75));
    b.cubic_bezier_to(p(2.25, 12.), p(6.615, 21.75), p(2.25, 17.385));
    b.cubic_bezier_to(p(12., 2.25), p(2.25, 6.615), p(6.615, 2.25));

    // Inner × cut-out (rounded end caps matching SVG `m 15.53 14.47 ...`)
    b.move_to(p(15.53, 14.47));
    b.cubic_bezier_to(p(14.47, 15.53), p(15.94, 14.88), p(15.53, 15.53));
    b.line_to(p(12., 13.06));
    b.line_to(p(9.53, 15.53));
    b.cubic_bezier_to(p(8.47, 14.47), p(9.12, 15.94), p(8.47, 15.53));
    b.line_to(p(10.94, 12.));
    b.line_to(p(8.47, 9.53));
    b.cubic_bezier_to(p(9.53, 8.47), p(8.06, 9.12), p(8.47, 8.47));
    b.line_to(p(12., 10.94));
    b.line_to(p(14.47, 8.47));
    b.cubic_bezier_to(p(15.53, 9.53), p(14.88, 8.06), p(15.53, 8.47));
    b.line_to(p(13.06, 12.));
    b.line_to(p(15.53, 14.47));

    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_eye(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| pt(bounds, s, vx, vy);
    let mut b = PathBuilder::stroke(px(s * 1.6));

    // Eye outline from text-field.tsx
    b.move_to(p(21.544, 11.045));
    b.cubic_bezier_to(p(22., 12.), p(21.848, 11.471), p(22., 11.685));
    b.cubic_bezier_to(p(21.544, 12.955), p(22., 12.316), p(21.848, 12.529));
    b.cubic_bezier_to(p(12., 19.), p(20.178, 14.871), p(16.689, 19.));
    b.cubic_bezier_to(p(2.456, 12.955), p(7.31, 19.), p(3.822, 14.87));
    b.cubic_bezier_to(p(2., 12.), p(2.152, 12.529), p(2., 12.315));
    b.cubic_bezier_to(p(2.456, 11.045), p(2., 11.684), p(2.152, 11.471));
    b.cubic_bezier_to(p(12., 5.), p(3.822, 9.129), p(7.311, 5.));
    b.cubic_bezier_to(p(21.544, 11.045), p(16.689, 5.), p(20.178, 9.13));

    // Pupil circle center (12, 12), r=3
    let r = 3.0_f32;
    let k = 0.552_284_7 * r;
    b.move_to(p(15., 12.));
    b.cubic_bezier_to(p(12., 9.), p(15., 12. - k), p(12. + k, 9.));
    b.cubic_bezier_to(p(9., 12.), p(12. - k, 9.), p(9., 12. - k));
    b.cubic_bezier_to(p(12., 15.), p(9., 12. + k), p(12. - k, 15.));
    b.cubic_bezier_to(p(15., 12.), p(12. + k, 15.), p(15., 12. + k));

    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

#[allow(clippy::approx_constant)]
fn paint_eye_off(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| pt(bounds, s, vx, vy);
    let mut b = PathBuilder::stroke(px(s * 1.6));

    // Upper-right curve segment
    b.move_to(p(19.439, 15.439));
    b.cubic_bezier_to(p(21.544, 13.079), p(20.435, 14.529), p(21.158, 13.619));
    b.cubic_bezier_to(p(22., 12.124), p(21.848, 12.653), p(22., 12.439));
    b.cubic_bezier_to(p(21.544, 11.169), p(22., 11.808), p(21.848, 11.595));
    b.cubic_bezier_to(p(12., 5.124), p(20.178, 9.253), p(16.689, 5.124));
    b.cubic_bezier_to(p(9.418, 5.542), p(11.092, 5.124), p(10.23, 5.279));

    // Lower-left curve segment
    b.move_to(p(6.74, 6.869));
    b.cubic_bezier_to(p(2.456, 10.909), p(4.65, 8.136), p(3.141, 9.952));
    b.cubic_bezier_to(p(2., 11.864), p(2.152, 11.335), p(2., 11.549));
    b.cubic_bezier_to(p(2.456, 12.819), p(2., 12.18), p(2.152, 12.393));
    b.cubic_bezier_to(p(12., 18.864), p(3.822, 14.735), p(7.311, 18.864));
    b.cubic_bezier_to(p(17.26, 17.118), p(14.008, 18.864), p(15.786, 18.107));

    // Partial pupil arc
    b.move_to(p(9.858, 10.));
    b.cubic_bezier_to(p(9., 12.124), p(9.3, 10.55), p(9., 11.3));
    b.cubic_bezier_to(p(12., 15.124), p(9., 13.78), p(10.34, 15.124));
    b.cubic_bezier_to(p(14.124, 14.244), p(12.95, 15.124), p(13.7, 14.75));

    // Slash line: M 3 3 l 18 18
    b.move_to(p(3., 3.));
    b.line_to(p(21., 21.));

    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_copy(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| pt(bounds, s, vx, vy);
    let mut b = PathBuilder::stroke(px(s * 1.6));

    let r = 3.0_f32;
    let k = 0.552_284_7 * r;
    b.move_to(p(9. + r, 9.));
    b.line_to(p(22. - r, 9.));
    b.cubic_bezier_to(p(22., 9. + r), p(22. - r + k, 9.), p(22., 9. + r - k));
    b.line_to(p(22., 22. - r));
    b.cubic_bezier_to(p(22. - r, 22.), p(22., 22. - r + k), p(22. - r + k, 22.));
    b.line_to(p(9. + r, 22.));
    b.cubic_bezier_to(p(9., 22. - r), p(9. + r - k, 22.), p(9., 22. - r + k));
    b.line_to(p(9., 9. + r));
    b.cubic_bezier_to(p(9. + r, 9.), p(9., 9. + r - k), p(9. + r - k, 9.));

    b.move_to(p(17., 9.));
    b.line_to(p(17., 5.));
    b.cubic_bezier_to(p(14., 2.), p(17., 3.3), p(15.7, 2.));
    b.line_to(p(5., 2.));
    b.cubic_bezier_to(p(2., 5.), p(3.3, 2.), p(2., 3.3));
    b.line_to(p(2., 14.));
    b.cubic_bezier_to(p(5., 17.), p(2., 15.7), p(3.3, 17.));
    b.line_to(p(9., 17.));

    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_check(bounds: Bounds<Pixels>, color: Hsla, progress: f32, window: &mut Window) {
    let progress = progress.clamp(0., 1.);
    if progress <= 0.01 {
        return;
    }
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| pt(bounds, s, vx, vy);

    let l1 = (9.5_f32 - 5.).hypot(17. - 12.5);
    let l2 = (19.0_f32 - 9.5).hypot(7. - 17.);
    let drawn = (l1 + l2) * progress;

    let mut b = PathBuilder::stroke(px(s * 1.8));
    b.move_to(p(5., 12.5));
    if drawn <= l1 {
        let f = drawn / l1;
        b.line_to(p(5. + (9.5 - 5.) * f, 12.5 + (17. - 12.5) * f));
    } else {
        b.line_to(p(9.5, 17.));
        let f = ((drawn - l1) / l2).clamp(0., 1.);
        b.line_to(p(9.5 + (19. - 9.5) * f, 17. + (7. - 17.) * f));
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}
