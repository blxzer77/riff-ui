//! riff-uiux `TextReveal`: staggered word- or grapheme-level entrance reveal
//! with vertical rise (`0.35em`), opacity fade, and real Gaussian blur
//! (`swash` + separable Gaussian) resolving into crisp inherited typography.

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, Corners, Element, ElementId, Entity, FontWeight, GlobalElementId, Hsla,
    InspectorElementId, IntoElement, LayoutId, ParentElement as _, Pixels, Refineable as _,
    RenderOnce, Role, ShapedLine, SharedString, StyleRefinement, Styled, TextRun, Window, div,
    point, px, size,
};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::a11y::A11yLabel;
use crate::theme::RiffTheme;
use style::{
    BlurPieceSpec, BlurredPatch, DEFAULT_DELAY_MS, DEFAULT_DURATION_MS, DEFAULT_STAGGER_MS,
    MotionTiming, PieceMotion, piece_motion, rasterize_blurred_piece, total_duration_ms,
};

/// Granularity of [`TextReveal`] staggered entrance.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum TextRevealBy {
    #[default]
    Word,
    Char,
}

/// Semantic element kind for [`TextReveal`], matching `as` in riff-uiux.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum TextRevealAs {
    #[default]
    P,
    H1,
    H2,
    H3,
    Span,
}

impl TextRevealAs {
    fn role(self) -> Role {
        match self {
            Self::P => Role::Paragraph,
            Self::H1 | Self::H2 | Self::H3 => Role::Heading,
            Self::Span => Role::Label,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WordPiece {
    pub byte_range: Range<usize>,
    pub piece_index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WordSpec {
    pub word: SharedString,
    pub trailing_space: bool,
    pub pieces: Vec<WordPiece>,
}

/// Splits `text` by newline into visual lines, and each line into unbreakable
/// word specs whose pieces are either whole words or grapheme clusters.
pub(crate) fn split_lines_and_words(text: &str, by: TextRevealBy) -> (Vec<Vec<WordSpec>>, usize) {
    let mut piece_index = 0usize;
    let mut lines_out = Vec::new();

    for raw_line in text.split('\n') {
        let mut raw_words: Vec<&str> = Vec::new();
        let mut word_start: Option<usize> = None;
        for (idx, ch) in raw_line.char_indices() {
            if ch.is_whitespace() {
                if let Some(start) = word_start.take() {
                    raw_words.push(&raw_line[start..idx]);
                }
            } else if word_start.is_none() {
                word_start = Some(idx);
            }
        }
        if let Some(start) = word_start {
            raw_words.push(&raw_line[start..]);
        }

        let mut words_out = Vec::with_capacity(raw_words.len());
        let word_count = raw_words.len();
        for (wi, &word) in raw_words.iter().enumerate() {
            let pieces = match by {
                TextRevealBy::Word => {
                    let p = WordPiece {
                        byte_range: 0..word.len(),
                        piece_index,
                    };
                    piece_index += 1;
                    vec![p]
                }
                TextRevealBy::Char => {
                    let mut list = Vec::new();
                    for (start, g) in word.grapheme_indices(true) {
                        list.push(WordPiece {
                            byte_range: start..(start + g.len()),
                            piece_index,
                        });
                        piece_index += 1;
                    }
                    list
                }
            };
            words_out.push(WordSpec {
                word: SharedString::from(word.to_owned()),
                trailing_space: wi + 1 < word_count,
                pieces,
            });
        }
        lines_out.push(words_out);
    }

    (lines_out, piece_index)
}

/// Staggered word/character text reveal matching riff-uiux's `TextReveal`.
///
/// Inherits font family, size, weight, line height, and ink color from its
/// enclosing element or its own [`Styled`] setters.
#[derive(Clone, IntoElement)]
pub struct TextReveal {
    id: Option<ElementId>,
    text: SharedString,
    by: TextRevealBy,
    stagger_ms: f32,
    delay_ms: f32,
    duration_ms: f32,
    as_el: TextRevealAs,
    once: bool,
    reduce_motion: bool,
    frozen_at: Option<Duration>,
    style: StyleRefinement,
}

impl TextReveal {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            text: text.into(),
            by: TextRevealBy::default(),
            stagger_ms: DEFAULT_STAGGER_MS,
            delay_ms: DEFAULT_DELAY_MS,
            duration_ms: DEFAULT_DURATION_MS,
            as_el: TextRevealAs::default(),
            once: true,
            reduce_motion: false,
            frozen_at: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn by(mut self, by: TextRevealBy) -> Self {
        self.by = by;
        self
    }

    /// Delay between consecutive pieces in milliseconds (default `40`).
    pub fn stagger_ms(mut self, ms: f32) -> Self {
        self.stagger_ms = if ms.is_finite() && ms >= 0.0 {
            ms
        } else {
            DEFAULT_STAGGER_MS
        };
        self
    }

    /// Initial delay before the first piece starts in milliseconds (default `0`).
    pub fn delay_ms(mut self, ms: f32) -> Self {
        self.delay_ms = if ms.is_finite() && ms >= 0.0 {
            ms
        } else {
            DEFAULT_DELAY_MS
        };
        self
    }

    /// Per-piece reveal duration in milliseconds (default `700`).
    pub fn duration_ms(mut self, ms: f32) -> Self {
        self.duration_ms = if ms.is_finite() && ms >= 0.0 {
            ms
        } else {
            DEFAULT_DURATION_MS
        };
        self
    }

    pub fn as_element(mut self, as_el: TextRevealAs) -> Self {
        self.as_el = as_el;
        self
    }

    /// Mirrors riff-uiux's `once` prop (kept for API parity; default `true`).
    pub fn once(mut self, once: bool) -> Self {
        self.once = once;
        self
    }

    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }

    /// Holds the reveal animation at a deterministic elapsed instant.
    pub fn freeze_motion_at(mut self, elapsed: Duration) -> Self {
        self.frozen_at = Some(elapsed);
        self
    }
}

impl Styled for TextReveal {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone, Eq, PartialEq, Hash)]
struct BlurCacheKey {
    piece_index: usize,
    word: String,
    start: usize,
    end: usize,
    font_size_bits: u32,
    weight_bits: u32,
    sf_bits: u32,
    blur_tenths: u32,
    opacity_milli: u32,
    color_bits: [u32; 4],
}

struct RevealState {
    mounted_at: Instant,
    blur_cache: HashMap<BlurCacheKey, BlurredPatch>,
}

impl RevealState {
    fn new(mounted_at: Instant) -> Self {
        Self {
            mounted_at,
            blur_cache: HashMap::new(),
        }
    }
}

#[derive(Clone, Copy)]
struct RevealConfig {
    timing: MotionTiming,
    total_pieces: usize,
    frozen_at: Option<Duration>,
    reduce_motion: bool,
}

impl RenderOnce for TextReveal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state_id = self.id.clone().unwrap_or_else(|| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            self.text.hash(&mut h);
            self.by.hash(&mut h);
            self.as_el.hash(&mut h);
            self.once.hash(&mut h);
            self.stagger_ms.to_bits().hash(&mut h);
            self.delay_ms.to_bits().hash(&mut h);
            self.duration_ms.to_bits().hash(&mut h);
            ElementId::Integer(h.finish())
        });
        let state = window.use_keyed_state(
            ElementId::NamedChild(state_id.into(), "riff-text-reveal".into()),
            cx,
            |_, cx| RevealState::new(cx.background_executor().now()),
        );

        let (lines, total_pieces) = split_lines_and_words(self.text.as_ref(), self.by);
        let config = RevealConfig {
            timing: MotionTiming {
                delay_ms: self.delay_ms,
                stagger_ms: self.stagger_ms,
                duration_ms: self.duration_ms,
            },
            total_pieces,
            frozen_at: self.frozen_at,
            reduce_motion: self.reduce_motion,
        };

        let make_line_div = |words: Vec<WordSpec>| {
            let els = words.into_iter().map(|spec| WordRevealElement {
                spec,
                config,
                state: state.clone(),
            });
            div().flex().flex_wrap().items_baseline().children(els)
        };

        let mut root = if lines.len() <= 1 {
            make_line_div(lines.into_iter().next().unwrap_or_default())
        } else {
            div()
                .flex()
                .flex_col()
                .children(lines.into_iter().map(make_line_div))
        };
        root.style().refine(&self.style);

        let label = (!self.text.is_empty()).then(|| self.text.clone());
        A11yLabel::with_role(root, self.as_el.role(), label)
    }
}

struct WordRevealElement {
    spec: WordSpec,
    config: RevealConfig,
    state: Entity<RevealState>,
}

impl IntoElement for WordRevealElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

struct WordLayout {
    line: ShapedLine,
    font_size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
    color: Hsla,
}

struct WordPrepaint {
    line: ShapedLine,
    font_size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
    color: Hsla,
    motions: Vec<PieceMotion>,
}

impl Element for WordRevealElement {
    type RequestLayoutState = WordLayout;
    type PrepaintState = WordPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let resolved = window.text_style();
        let font_size = resolved.font_size.to_pixels(window.rem_size());
        let line_height = resolved
            .line_height
            .to_pixels(font_size.into(), window.rem_size());
        let weight = resolved.font_weight;
        let color = resolved.color;

        let mut f = gpui_kit::font(resolved.font_family);
        f.weight = weight;
        f.features = resolved.font_features;

        let run = TextRun {
            len: self.spec.word.len(),
            font: f.clone(),
            color,
            ..Default::default()
        };
        let line = window
            .text_system()
            .shape_line(self.spec.word.clone(), font_size, &[run], None);

        let space_w = if self.spec.trailing_space {
            let space_run = TextRun {
                len: 1,
                font: f,
                color,
                ..Default::default()
            };
            window
                .text_system()
                .shape_line(SharedString::from(" "), font_size, &[space_run], None)
                .width
        } else {
            px(0.)
        };

        let mut style = gpui_kit::Style::default();
        style.size.width = (line.width + space_w).ceil().max(px(0.)).into();
        style.size.height = line_height.into();
        style.flex_shrink = 0.;

        let layout_id = window.request_layout(style, [], cx);
        (
            layout_id,
            WordLayout {
                line,
                font_size,
                line_height,
                weight,
                color,
            },
        )
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let dark = RiffTheme::global(cx).mode.is_dark();
        let reduce = self.config.reduce_motion || cx.reduce_motion();

        let elapsed_ms = if reduce {
            f32::INFINITY
        } else if let Some(at) = self.config.frozen_at {
            at.as_secs_f32() * 1000.0
        } else {
            let mounted = self.state.read(cx).mounted_at;
            let ms = cx
                .background_executor()
                .now()
                .saturating_duration_since(mounted)
                .as_secs_f32()
                * 1000.0;
            let end_ms = total_duration_ms(self.config.total_pieces, self.config.timing);
            if ms < end_ms {
                window.request_animation_frame();
            }
            ms
        };

        let fs = layout.font_size.as_f32();
        let motions = self
            .spec
            .pieces
            .iter()
            .map(|p| {
                piece_motion(
                    p.piece_index,
                    elapsed_ms,
                    self.config.timing,
                    fs,
                    dark,
                    reduce,
                )
            })
            .collect();

        WordPrepaint {
            line: layout.line.clone(),
            font_size: layout.font_size,
            line_height: layout.line_height,
            weight: layout.weight,
            color: layout.color,
            motions,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let sf = window.scale_factor();
        let ascent = prepaint.line.ascent.round();
        let descent = prepaint.line.descent.round();
        let half_leading = ((prepaint.line_height - (ascent + descent)) / 2.).floor();
        let baseline_offset = half_leading + ascent;
        let baseline = bounds.top() + baseline_offset;
        let baseline_snapped = px((baseline.as_f32() * sf + 0.5).floor() / sf);
        let baseline_rel = baseline_snapped - bounds.top();

        let color_rgb = prepaint.color.to_rgb();
        let color_bits = [
            color_rgb.r.to_bits(),
            color_rgb.g.to_bits(),
            color_rgb.b.to_bits(),
            color_rgb.a.to_bits(),
        ];

        for (piece, motion) in self.spec.pieces.iter().zip(prepaint.motions.iter()) {
            if motion.opacity <= 0.002 {
                continue;
            }

            if motion.blur_px < 0.12 {
                let y_base = if motion.rise_px.abs() < 0.01 {
                    baseline_snapped
                } else {
                    baseline + px(motion.rise_px)
                };
                let glyph_color = prepaint.color.opacity(motion.opacity);
                let origin = point(bounds.left(), y_base);
                for run in &prepaint.line.runs {
                    for glyph in &run.glyphs {
                        if !piece.byte_range.contains(&glyph.index) {
                            continue;
                        }
                        let at = origin + glyph.position;
                        if glyph.is_emoji {
                            let _ =
                                window.paint_emoji(at, run.font_id, glyph.id, prepaint.font_size);
                        } else {
                            let _ = window.paint_glyph(
                                at,
                                run.font_id,
                                glyph.id,
                                prepaint.font_size,
                                glyph_color,
                            );
                        }
                    }
                }
                continue;
            }

            // Real Gaussian-blurred glyph patch via swash + separable Gaussian
            let blur_tenths = (motion.blur_px * 10.0).round() as u32;
            let opacity_milli = (motion.opacity * 500.0).round() as u32;
            let cache_key = BlurCacheKey {
                piece_index: piece.piece_index,
                word: self.spec.word.to_string(),
                start: piece.byte_range.start,
                end: piece.byte_range.end,
                font_size_bits: prepaint.font_size.as_f32().to_bits(),
                weight_bits: prepaint.weight.0.to_bits(),
                sf_bits: sf.to_bits(),
                blur_tenths,
                opacity_milli,
                color_bits,
            };

            let mut stale = Vec::new();
            let patch = self.state.update(cx, |s, _| {
                if let Some(cached) = s.blur_cache.get(&cache_key) {
                    return Some(cached.clone());
                }
                let built = rasterize_blurred_piece(&BlurPieceSpec {
                    line: &prepaint.line,
                    byte_range: piece.byte_range.clone(),
                    font_size: prepaint.font_size,
                    weight: prepaint.weight,
                    baseline_rel,
                    color: prepaint.color,
                    opacity: (opacity_milli as f32) / 500.0,
                    blur_px: (blur_tenths as f32) / 10.0,
                    scale_factor: sf,
                })?;
                if s.blur_cache.len() >= 64 {
                    stale.extend(s.blur_cache.drain().map(|(_, entry)| entry.image));
                }
                s.blur_cache.insert(cache_key, built.clone());
                Some(built)
            });
            for old in stale {
                let _ = window.drop_image(old);
            }

            if let Some(p) = patch {
                let img_bounds = Bounds::new(
                    point(
                        bounds.left() + p.rel_left,
                        bounds.top() + p.rel_top + px(motion.rise_px),
                    ),
                    size(p.width, p.height),
                );
                let _ = window.paint_image(
                    img_bounds,
                    img_bounds,
                    Corners::all(px(0.)),
                    p.image,
                    0,
                    false,
                );
            }
        }
    }
}
