//! riff-uiux `CitedAnswer`: an AI answer wired to its sources — hovering a
//! citation marker or source chip lights up its citing sentences and chip,
//! and clicking unfolds the quoted passage with highlighted matching phrases.

mod style;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, Context, CursorStyle, ElementId, Entity, FontWeight,
    HighlightStyle, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledText, Task, Window, canvas, div, font,
    point, prelude::FluentBuilder as _, px, svg,
};

use crate::paint::{format_grouped, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    ACTION_HEIGHT, BTN_HEIGHT, CHIP_HEIGHT, CLOSE_SIZE, FOOT_MIN_HEIGHT, GLYPH_SIZE, Look,
    MARKER_MIN_SIZE, MAX_WIDTH, SourceTone,
};

const STOP_WORDS: &[&str] = &[
    "about", "after", "again", "their", "there", "these", "those", "which", "while", "would",
    "could", "should", "every", "other", "being", "still", "where", "until", "since", "under",
    "first", "people", "thing", "things",
];

/// One source entry referenced by [`CitedAnswer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CitedSource {
    pub id: SharedString,
    pub site: SharedString,
    pub title: SharedString,
    pub url: Option<SharedString>,
    pub date: Option<SharedString>,
    pub quote: Option<SharedString>,
    pub highlight: Vec<SharedString>,
    pub icon: Option<SharedString>,
}

impl CitedSource {
    pub fn new(
        id: impl Into<SharedString>,
        site: impl Into<SharedString>,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            site: site.into(),
            title: title.into(),
            url: None,
            date: None,
            quote: None,
            highlight: Vec::new(),
            icon: None,
        }
    }

    pub fn url(mut self, url: impl Into<SharedString>) -> Self {
        self.url = Some(url.into());
        self
    }

    pub fn date(mut self, date: impl Into<SharedString>) -> Self {
        self.date = Some(date.into());
        self
    }

    pub fn quote(mut self, quote: impl Into<SharedString>) -> Self {
        self.quote = Some(quote.into());
        self
    }

    pub fn highlight(mut self, phrases: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.highlight = phrases.into_iter().map(Into::into).collect();
        self
    }

    pub fn icon_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(path.into());
        self
    }

    fn initial(&self) -> String {
        for s in [self.site.as_ref(), self.title.as_ref()] {
            if let Some(ch) = s.chars().find(|c| c.is_alphanumeric()) {
                return ch.to_uppercase().to_string();
            }
        }
        String::new()
    }

    fn domain(&self) -> String {
        let Some(url) = &self.url else {
            return self.site.to_string();
        };
        let stripped = url
            .as_ref()
            .strip_prefix("https://")
            .or_else(|| url.as_ref().strip_prefix("http://"))
            .unwrap_or(url.as_ref());
        let host = stripped.split('/').next().unwrap_or(stripped);
        host.strip_prefix("www.").unwrap_or(host).to_owned()
    }
}

/// One text span inside [`CitedAnswer`], optionally citing one or more source IDs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CitedSegment {
    pub text: SharedString,
    pub cite: Vec<SharedString>,
    pub paragraph: bool,
}

impl CitedSegment {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            cite: Vec::new(),
            paragraph: false,
        }
    }

    pub fn cite(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.cite = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn paragraph(mut self, paragraph: bool) -> Self {
        self.paragraph = paragraph;
        self
    }
}

pub type ActionClickHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Optional footer action button on [`CitedAnswer`]'s bottom tray (e.g. `"Follow up"`).
#[derive(Clone)]
pub struct CitedAction {
    pub label: SharedString,
    pub on_click: ActionClickHandler,
}

impl CitedAction {
    pub fn new(
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            on_click: Rc::new(on_click),
        }
    }
}

pub type OpenSourceHandler = Rc<dyn Fn(&CitedSource, &mut Window, &mut App) + 'static>;
pub type PreviewChangeHandler = Rc<dyn Fn(Option<&str>, &mut Window, &mut App) + 'static>;

/// Visual/state pin overrides for stories and deterministic tests.
#[derive(Clone, Debug, Default)]
pub struct CitedAnswerPin {
    pub hovered_source: Option<SharedString>,
    pub hovered_segment: Option<usize>,
    pub copied_source: Option<SharedString>,
}

/// Finds case-insensitive byte highlight ranges inside `quote`, matching
/// `cited-answer.tsx`: explicit `phrases` when provided, otherwise shared words
/// of length >= 5 or containing digits (excluding `STOP_WORDS`).
pub fn find_quote_highlights(
    quote: &str,
    phrases: &[SharedString],
    citing_text: &str,
) -> Vec<Range<usize>> {
    let lower_quote = quote.to_ascii_lowercase();
    if lower_quote.len() != quote.len() {
        return Vec::new();
    }
    let mut ranges: Vec<Range<usize>> = Vec::new();

    let active_phrases: Vec<String> = phrases
        .iter()
        .map(|p| p.trim().to_ascii_lowercase())
        .filter(|p| !p.is_empty())
        .collect();

    if !active_phrases.is_empty() {
        for phrase in &active_phrases {
            let mut offset = 0;
            while let Some(pos) = lower_quote[offset..].find(phrase.as_str()) {
                let start = offset + pos;
                let end = start + phrase.len();
                ranges.push(start..end);
                offset = end;
            }
        }
    } else {
        let mut words: BTreeSet<String> = BTreeSet::new();
        for tok in citing_text
            .to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '%')
        {
            if (tok.len() >= 5 || tok.chars().any(|c| c.is_ascii_digit()))
                && !STOP_WORDS.contains(&tok)
            {
                words.insert(tok.to_owned());
            }
        }
        let bytes = lower_quote.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i].is_ascii_alphanumeric() || bytes[i] == b'%' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'%') {
                    i += 1;
                }
                if words.contains(&lower_quote[start..i]) {
                    ranges.push(start..i);
                }
            } else {
                i += 1;
            }
        }
    }

    ranges.sort_by_key(|r| (r.start, r.end));
    let mut merged: Vec<Range<usize>> = Vec::new();
    for r in ranges {
        if let Some(last) = merged.last_mut()
            && r.start <= last.end
        {
            last.end = last.end.max(r.end);
            continue;
        }
        merged.push(r);
    }
    merged
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct HotTarget {
    source: SharedString,
    segment: Option<usize>,
}

struct State {
    hot: Option<HotTarget>,
    open_id: Option<SharedString>,
    copied_source: Option<SharedString>,
    _copy_task: Option<Task<()>>,
}

impl State {
    fn new(default_open: Option<SharedString>) -> Self {
        Self {
            hot: None,
            open_id: default_open,
            copied_source: None,
            _copy_task: None,
        }
    }

    fn trigger_copied(&mut self, source_id: SharedString, cx: &mut Context<Self>) {
        self.copied_source = Some(source_id);
        cx.notify();
        self._copy_task = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1800))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.copied_source = None;
                cx.notify();
            });
        }));
    }
}

/// Answer card wired to numbered source citations, bidirectional hover
/// highlighting, expandable passage preview with marked words, and source chips.
#[derive(IntoElement)]
pub struct CitedAnswer {
    id: ElementId,
    segments: Vec<CitedSegment>,
    sources: Vec<CitedSource>,
    pages_read: Option<u64>,
    default_open: Option<SharedString>,
    action: Option<CitedAction>,
    width: Option<Pixels>,
    on_open_source: Option<OpenSourceHandler>,
    on_preview_change: Option<PreviewChangeHandler>,
    pin: Option<CitedAnswerPin>,
}

impl CitedAnswer {
    pub fn new(
        id: impl Into<ElementId>,
        segments: impl IntoIterator<Item = CitedSegment>,
        sources: impl IntoIterator<Item = CitedSource>,
    ) -> Self {
        Self {
            id: id.into(),
            segments: segments.into_iter().collect(),
            sources: sources.into_iter().collect(),
            pages_read: None,
            default_open: None,
            action: None,
            width: None,
            on_open_source: None,
            on_preview_change: None,
            pin: None,
        }
    }

    pub fn pages_read(mut self, pages: u64) -> Self {
        self.pages_read = Some(pages);
        self
    }

    pub fn default_open(mut self, source_id: impl Into<SharedString>) -> Self {
        self.default_open = Some(source_id.into());
        self
    }

    pub fn action(mut self, action: CitedAction) -> Self {
        self.action = Some(action);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_open_source(
        mut self,
        f: impl Fn(&CitedSource, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_source = Some(Rc::new(f));
        self
    }

    pub fn on_preview_change(
        mut self,
        f: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_preview_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: CitedAnswerPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for CitedAnswer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();

        let source_index: BTreeMap<SharedString, usize> = self
            .sources
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id.clone(), i))
            .collect();

        let valid_default = self
            .default_open
            .as_ref()
            .filter(|id| source_index.contains_key(*id))
            .cloned();

        let state: Entity<State> = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            let mut s = State::new(valid_default);
            if let Some(p) = &pin
                && let Some(c) = &p.copied_source
            {
                s.copied_source = Some(c.clone());
            }
            s
        });

        let (state_hot, open_id, copied_source) = {
            let s = state.read(cx);
            (s.hot.clone(), s.open_id.clone(), s.copied_source.clone())
        };

        let hot = pin
            .as_ref()
            .and_then(|p| {
                p.hovered_source.as_ref().map(|src| HotTarget {
                    source: src.clone(),
                    segment: p.hovered_segment,
                })
            })
            .or(state_hot);

        let hot_source_id = hot.as_ref().map(|h| h.source.clone());

        // Group segments into paragraphs
        let mut paragraphs: Vec<Vec<(usize, &CitedSegment)>> = Vec::new();
        for (idx, seg) in self.segments.iter().enumerate() {
            if seg.paragraph || paragraphs.is_empty() {
                paragraphs.push(Vec::new());
            }
            if let Some(p) = paragraphs.last_mut() {
                p.push((idx, seg));
            }
        }

        let non_empty_count = self
            .segments
            .iter()
            .filter(|s| !s.text.trim().is_empty())
            .count();
        let cited_count = self
            .segments
            .iter()
            .filter(|s| {
                !s.text.trim().is_empty() && s.cite.iter().any(|id| source_index.contains_key(id))
            })
            .count();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Card header: stacked source glyphs + meta count
        let stack_els: Vec<AnyElement> = self
            .sources
            .iter()
            .take(3)
            .enumerate()
            .map(|(i, src)| {
                div()
                    .when(i > 0, |d| d.ml(px(-4.)))
                    .rounded(px(5.))
                    .shadow(vec![gpui_kit::BoxShadow {
                        color: look.card,
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(1.5),
                        inset: false,
                    }])
                    .child(source_glyph_el(src, &look))
                    .into_any_element()
            })
            .collect();

        let mut meta_parts = vec![format!(
            "{} {}",
            format_grouped(self.sources.len() as u64),
            if self.sources.len() == 1 {
                "source"
            } else {
                "sources"
            }
        )];
        if let Some(pages) = self.pages_read {
            meta_parts.push(format!(
                "{} {} read",
                format_grouped(pages),
                if pages == 1 { "page" } else { "pages" }
            ));
        }

        let head = div()
            .w_full()
            .min_h(px(22.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().flex().items_center().flex_none().children(stack_els))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font(tnum_font.clone())
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(meta_parts.join(" · ")),
            );

        // Paragraphs with inline citation markers
        let mut para_els: Vec<AnyElement> = Vec::with_capacity(paragraphs.len());
        for (p_idx, segs) in paragraphs.into_iter().enumerate() {
            let mut flow_children: Vec<AnyElement> = Vec::new();
            for (seg_idx, seg) in segs {
                // Valid unique citations for this segment
                let mut marks: Vec<(SharedString, usize)> = Vec::new();
                for cid in &seg.cite {
                    if let Some(&s_idx) = source_index.get(cid)
                        && !marks.iter().any(|(id, _)| id == cid)
                    {
                        marks.push((cid.clone(), s_idx + 1));
                    }
                }

                let seg_state = if let Some(h) = &hot {
                    if h.segment.is_none() {
                        if seg.cite.iter().any(|id| id == &h.source) {
                            Some(true) // hl
                        } else {
                            Some(false) // dim
                        }
                    } else if h.segment == Some(seg_idx) {
                        Some(true)
                    } else {
                        None
                    }
                } else if let Some(oid) = &open_id
                    && seg.cite.iter().any(|id| id == oid)
                {
                    Some(true)
                } else {
                    None
                };

                let is_hl = seg_state == Some(true);
                let is_dim = seg_state == Some(false);
                let text_col = if is_hl {
                    look.ink
                } else if is_dim {
                    look.faded
                } else {
                    look.text
                };

                let trimmed = seg.text.trim();
                let words: Vec<&str> = trimmed.split_whitespace().collect();
                let last_idx = words.len().saturating_sub(1);

                for (w_idx, word) in words.iter().enumerate() {
                    let is_last_word = w_idx == last_idx;
                    let trailing_space = if is_last_word && !marks.is_empty() {
                        ""
                    } else {
                        " "
                    };

                    if is_last_word && !marks.is_empty() {
                        let first_mark = &marks[0];
                        let first_badge = marker_btn_el(
                            &self.id,
                            seg_idx,
                            0,
                            &first_mark.0,
                            first_mark.1,
                            &hot,
                            &open_id,
                            &look,
                            tnum_font.clone(),
                            state.clone(),
                            self.on_preview_change.clone(),
                        );
                        flow_children.push(
                            div()
                                .flex()
                                .items_center()
                                .when(is_hl, |d| d.bg(look.hl).rounded(px(3.)))
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .line_height(px(23.))
                                        .text_color(text_col)
                                        .child((*word).to_owned()),
                                )
                                .child(first_badge)
                                .into_any_element(),
                        );
                        for (m_idx, (mid, num)) in marks.iter().enumerate().skip(1) {
                            flow_children.push(marker_btn_el(
                                &self.id,
                                seg_idx,
                                m_idx,
                                mid,
                                *num,
                                &hot,
                                &open_id,
                                &look,
                                tnum_font.clone(),
                                state.clone(),
                                self.on_preview_change.clone(),
                            ));
                        }
                        // Space after final marker if another segment follows
                        flow_children.push(div().w(px(3.5)).h(px(23.)).into_any_element());
                    } else {
                        flow_children.push(
                            div()
                                .h(px(23.))
                                .flex()
                                .items_center()
                                .when(is_hl, |d| d.bg(look.hl))
                                .text_size(px(13.5))
                                .line_height(px(23.))
                                .text_color(text_col)
                                .child(format!("{word}{trailing_space}"))
                                .into_any_element(),
                        );
                    }
                }
            }

            para_els.push(
                div()
                    .w_full()
                    .when(p_idx > 0, |d| d.mt(px(10.)))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .children(flow_children)
                    .into_any_element(),
            );
        }

        let state_text_leave = state.clone();
        let text_block = div()
            .id(ElementId::Name(format!("{}-text", self.id).into()))
            .mt(px(8.))
            .w_full()
            .flex()
            .flex_col()
            .on_hover(move |hovered, _, cx| {
                if !*hovered {
                    state_text_leave.update(cx, |s, cx| {
                        if s.hot.is_some() {
                            s.hot = None;
                            cx.notify();
                        }
                    });
                }
            })
            .children(para_els);

        // Source preview panel (unfolded when open_id is set)
        let preview_panel = open_id
            .as_ref()
            .and_then(|oid| source_index.get(oid).map(|&idx| (idx, &self.sources[idx])))
            .map(|(s_idx, src)| {
                let state_close = state.clone();
                let on_pv_close = self.on_preview_change.clone();
                let line_col = look.line;
                let ink_col = look.ink;

                let close_btn = div()
                    .id(ElementId::Name(format!("{}-pv-close", self.id).into()))
                    .role(Role::Button)
                    .flex_none()
                    .size(CLOSE_SIZE)
                    .mr(px(-4.))
                    .rounded(look.close_radius)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .text_color(look.muted)
                    .hover(move |s| s.bg(line_col).text_color(ink_col))
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.prevent_default();
                    })
                    .on_click(move |_, window, cx| {
                        state_close.update(cx, |s, cx| {
                            s.open_id = None;
                            cx.notify();
                        });
                        if let Some(cb) = &on_pv_close {
                            cb(None, window, cx);
                        }
                    })
                    .child(glyph_close(look.muted));

                let pv_head = div()
                    .w_full()
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(source_glyph_el(src, &look))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_color(look.text)
                                    .child(src.domain()),
                            )
                            .when_some(src.date.clone(), |d, date| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .whitespace_nowrap()
                                        .text_color(look.muted)
                                        .child(format!(" · {date}")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(18.))
                            .h(px(18.))
                            .px(px(5.))
                            .rounded(look.marker_radius)
                            .bg(look.card)
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .justify_center()
                            .font(tnum_font.clone())
                            .text_size(px(10.5))
                            .line_height(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.text)
                            .child(format_grouped((s_idx + 1) as u64)),
                    )
                    .child(close_btn);

                let pv_title = div()
                    .mt(px(6.))
                    .text_size(px(13.5))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child(src.title.clone());

                let pv_quote = src.quote.as_ref().map(|q| {
                    let citing_text: String = self
                        .segments
                        .iter()
                        .filter(|seg| seg.cite.iter().any(|c| c == &src.id))
                        .map(|seg| seg.text.as_ref())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let hl_ranges = find_quote_highlights(q.as_ref(), &src.highlight, &citing_text);
                    let hl_style = HighlightStyle {
                        background_color: Some(look.mark),
                        color: Some(look.ink),
                        ..Default::default()
                    };
                    let highlights: Vec<(Range<usize>, HighlightStyle)> =
                        hl_ranges.into_iter().map(|r| (r, hl_style)).collect();
                    div()
                        .mt(px(8.))
                        .pl(px(10.))
                        .border_l_2()
                        .border_color(look.line)
                        .text_size(px(12.5))
                        .line_height(px(20.))
                        .text_color(look.text)
                        .child(StyledText::new(q.clone()).with_highlights(highlights))
                });

                let mut action_btns: Vec<AnyElement> = Vec::new();
                if src.url.is_some() || self.on_open_source.is_some() {
                    let src_clone = src.clone();
                    let on_open = self.on_open_source.clone();
                    action_btns.push(
                        div()
                            .id(ElementId::Name(format!("{}-pv-open", self.id).into()))
                            .role(Role::Link)
                            .h(BTN_HEIGHT)
                            .pl(px(10.))
                            .pr(px(8.))
                            .rounded(look.btn_radius)
                            .bg(look.card)
                            .shadow(look.chip_shadow.clone())
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                window.prevent_default();
                            })
                            .on_click(move |_, window, cx| {
                                if let Some(cb) = &on_open {
                                    cb(&src_clone, window, cx);
                                }
                            })
                            .child("Open source")
                            .child(glyph_external(look.ink))
                            .into_any_element(),
                    );
                }

                if let Some(q) = &src.quote {
                    let is_copied = copied_source.as_ref() == Some(&src.id);
                    let copy_payload = format!(
                        "“{}” – {}, {}{}",
                        q,
                        src.title,
                        src.site,
                        src.url
                            .as_ref()
                            .map(|u| format!(" ({u})"))
                            .unwrap_or_default()
                    );
                    let sid = src.id.clone();
                    let state_cp = state.clone();
                    let line_c = look.line;
                    let ink_c = look.ink;
                    action_btns.push(
                        div()
                            .id(ElementId::Name(format!("{}-pv-copy", self.id).into()))
                            .role(Role::Button)
                            .h(BTN_HEIGHT)
                            .px(px(9.))
                            .rounded(look.btn_radius)
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if is_copied { look.ok } else { look.text })
                            .hover(move |s| s.bg(line_c).text_color(ink_c))
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                window.prevent_default();
                            })
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    copy_payload.clone(),
                                ));
                                state_cp.update(cx, |s, cx| s.trigger_copied(sid.clone(), cx));
                            })
                            .child(if is_copied {
                                glyph_check(look.ok)
                            } else {
                                glyph_copy(look.text)
                            })
                            .child(if is_copied { "Copied" } else { "Copy quote" })
                            .into_any_element(),
                    );
                }

                div()
                    .w_full()
                    .mt(px(12.))
                    .pt(px(10.))
                    .px(px(12.))
                    .pb(px(12.))
                    .rounded(look.preview_radius)
                    .bg(look.well)
                    .flex()
                    .flex_col()
                    .child(pv_head)
                    .child(pv_title)
                    .when_some(pv_quote, |d, q| d.child(q))
                    .when(!action_btns.is_empty(), |d| {
                        d.child(
                            div()
                                .mt(px(12.))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.))
                                .children(action_btns),
                        )
                    })
            });

        let card = div()
            .w_full()
            .pt(px(12.))
            .px(px(16.))
            .pb(px(14.))
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .child(head)
            .child(text_block)
            .when_some(preview_panel, |d, pv| d.child(pv));

        // Source chips tray row
        let mut chip_els: Vec<AnyElement> = Vec::with_capacity(self.sources.len());
        for (idx, src) in self.sources.iter().enumerate() {
            let is_lit = hot_source_id.as_ref() == Some(&src.id);
            let is_dim = hot_source_id.is_some() && !is_lit;
            let is_open = open_id.as_ref() == Some(&src.id);
            let sid = src.id.clone();
            let sid_click = src.id.clone();
            let state_h = state.clone();
            let state_c = state.clone();
            let on_pv = self.on_preview_change.clone();
            let card_bg = look.card;
            let ink_c = look.ink;

            let mut chip = div()
                .id(ElementId::Name(format!("{}-chip-{idx}", self.id).into()))
                .role(Role::Button)
                .h(CHIP_HEIGHT)
                .pl(px(6.))
                .pr(px(8.))
                .rounded(look.btn_radius)
                .flex()
                .items_center()
                .gap(px(6.))
                .max_w_full()
                .cursor(CursorStyle::PointingHand)
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(if is_lit || is_open {
                    look.ink
                } else {
                    look.text
                })
                .when(is_open, |d| {
                    d.bg(look.card).shadow(look.chip_open_shadow.clone())
                })
                .when(!is_open && is_lit, |d| {
                    d.bg(look.card).shadow(look.chip_shadow.clone())
                })
                .when(is_dim, |d| d.opacity(0.45))
                .on_hover(move |hovered, _, cx| {
                    state_h.update(cx, |s, cx| {
                        let next = if *hovered {
                            Some(HotTarget {
                                source: sid.clone(),
                                segment: None,
                            })
                        } else if s
                            .hot
                            .as_ref()
                            .is_some_and(|h| h.source == sid && h.segment.is_none())
                        {
                            None
                        } else {
                            return;
                        };
                        if s.hot != next {
                            s.hot = next;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.prevent_default();
                })
                .on_click(move |_, window, cx| {
                    let next = state_c.update(cx, |s, cx| {
                        let n = if s.open_id.as_ref() == Some(&sid_click) {
                            None
                        } else {
                            Some(sid_click.clone())
                        };
                        s.open_id = n.clone();
                        cx.notify();
                        n
                    });
                    if let Some(cb) = &on_pv {
                        cb(next.as_deref(), window, cx);
                    }
                })
                .child(source_glyph_el(src, &look))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(src.site.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .font(tnum_font.clone())
                        .text_size(px(11.5))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .child(format_grouped((idx + 1) as u64)),
                );

            if !is_open {
                chip = chip.hover(move |s| s.bg(card_bg).text_color(ink_c));
            }
            chip_els.push(chip.into_any_element());
        }

        let chips_row = div()
            .w_full()
            .pt(px(6.))
            .px(px(4.))
            .flex()
            .flex_wrap()
            .gap(px(4.))
            .children(chip_els);

        // Footer caption + optional action
        let bold_style = HighlightStyle {
            color: Some(look.ink),
            font_weight: Some(FontWeight::MEDIUM),
            ..Default::default()
        };
        let caption_el: AnyElement = if copied_source.is_some() {
            div()
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(look.ok)
                .child("Quote copied")
                .into_any_element()
        } else if let Some(h) = &hot
            && let Some(&s_idx) = source_index.get(&h.source)
        {
            let src = &self.sources[s_idx];
            if h.segment.is_some() {
                let text = format!("{} · {}", src.site, src.title);
                div()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(StyledText::new(text).with_highlights([(0..src.site.len(), bold_style)]))
                    .into_any_element()
            } else {
                let n = self
                    .segments
                    .iter()
                    .filter(|seg| seg.cite.iter().any(|c| c == &src.id))
                    .count();
                let text = if n > 0 {
                    format!(
                        "{} · cited in {} {}",
                        src.site,
                        format_grouped(n as u64),
                        if n == 1 { "sentence" } else { "sentences" }
                    )
                } else {
                    format!("{} · read, not cited", src.site)
                };
                div()
                    .font(tnum_font.clone())
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(StyledText::new(text).with_highlights([(0..src.site.len(), bold_style)]))
                    .into_any_element()
            }
        } else if let Some(oid) = &open_id
            && let Some(&s_idx) = source_index.get(oid)
        {
            let src = &self.sources[s_idx];
            let prefix = "Quote from ";
            let text = format!("{prefix}{}", src.site);
            let text_len = text.len();
            div()
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(look.muted)
                .child(
                    StyledText::new(text).with_highlights([(prefix.len()..text_len, bold_style)]),
                )
                .into_any_element()
        } else {
            let cited_str = format_grouped(cited_count as u64);
            let total_str = format_grouped(non_empty_count as u64);
            let word = if non_empty_count == 1 {
                "sentence"
            } else {
                "sentences"
            };
            let text = format!("{cited_str} of {total_str} {word} backed by a source");
            div()
                .font(tnum_font.clone())
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(look.muted)
                .child(StyledText::new(text).with_highlights([(0..cited_str.len(), bold_style)]))
                .into_any_element()
        };

        let action_btn = self.action.map(|act| {
            let card_bg = look.card;
            let ink_c = look.ink;
            div()
                .id(ElementId::Name(format!("{}-action", self.id).into()))
                .role(Role::Button)
                .flex_none()
                .h(ACTION_HEIGHT)
                .pl(px(8.))
                .pr(px(6.))
                .rounded(look.action_radius)
                .flex()
                .items_center()
                .gap(px(4.))
                .cursor(CursorStyle::PointingHand)
                .text_size(px(12.5))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.text)
                .hover(move |s| s.bg(card_bg).text_color(ink_c))
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.prevent_default();
                })
                .on_click(move |_, window, cx| (act.on_click)(window, cx))
                .child(act.label)
                .child(glyph_arrow_right(look.text))
        });

        let foot = div()
            .w_full()
            .min_h(FOOT_MIN_HEIGHT)
            .pt(px(2.))
            .pr(px(4.))
            .pl(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().min_w_0().overflow_hidden().child(caption_el))
            .when_some(action_btn, |d, b| d.child(b));

        let state_esc = state.clone();
        let on_pv_esc = self.on_preview_change.clone();
        let mut root = div()
            .id(self.id.clone())
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family.clone())
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.text)
            .flex()
            .flex_col()
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    let was_open = state_esc.update(cx, |s, cx| {
                        let was = s.open_id.take().is_some();
                        if was {
                            cx.notify();
                        }
                        was
                    });
                    if was_open {
                        cx.stop_propagation();
                        if let Some(cb) = &on_pv_esc {
                            cb(None, window, cx);
                        }
                    }
                }
            });

        if let Some(w) = self.width {
            root = root.w(w).max_w(MAX_WIDTH);
        } else {
            root = root.w_full().max_w(MAX_WIDTH);
        }

        root.child(card).child(chips_row).child(foot)
    }
}

#[allow(clippy::too_many_arguments)]
fn marker_btn_el(
    root_id: &ElementId,
    seg_idx: usize,
    mark_idx: usize,
    source_id: &SharedString,
    num: usize,
    hot: &Option<HotTarget>,
    open_id: &Option<SharedString>,
    look: &Look,
    tnum_font: gpui_kit::Font,
    state: Entity<State>,
    on_preview: Option<PreviewChangeHandler>,
) -> AnyElement {
    let is_open = open_id.as_ref() == Some(source_id);
    let is_lit = hot.as_ref().is_some_and(|h| {
        &h.source == source_id && (h.segment.is_none() || h.segment == Some(seg_idx))
    });
    let is_dimmed = hot.is_some() && !is_lit && !is_open;

    let (bg, border, fg) = if is_open {
        (look.ink, look.ink, look.card)
    } else if is_lit {
        (look.accent, look.accent, gpui_kit::white())
    } else {
        (look.well, look.line, look.text)
    };

    let sid_h = source_id.clone();
    let sid_c = source_id.clone();
    let state_h = state.clone();
    let accent = look.accent;

    div()
        .id(ElementId::Name(
            format!("{root_id}-m-{seg_idx}-{mark_idx}").into(),
        ))
        .role(Role::Button)
        .min_w(MARKER_MIN_SIZE)
        .h(MARKER_MIN_SIZE)
        .ml(if mark_idx == 0 { px(3.) } else { px(2.) })
        .px(px(4.))
        .rounded(look.marker_radius)
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .justify_center()
        .cursor(CursorStyle::PointingHand)
        .font(tnum_font)
        .text_size(px(10.5))
        .line_height(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .when(is_dimmed, |d| d.opacity(0.5))
        .when(!is_open, |d| {
            d.hover(move |s| {
                s.bg(accent)
                    .border_color(accent)
                    .text_color(gpui_kit::white())
            })
        })
        .on_hover(move |hovered, _, cx| {
            state_h.update(cx, |s, cx| {
                let next = if *hovered {
                    Some(HotTarget {
                        source: sid_h.clone(),
                        segment: Some(seg_idx),
                    })
                } else if s
                    .hot
                    .as_ref()
                    .is_some_and(|h| h.source == sid_h && h.segment == Some(seg_idx))
                {
                    None
                } else {
                    return;
                };
                if s.hot != next {
                    s.hot = next;
                    cx.notify();
                }
            });
        })
        .on_mouse_down(MouseButton::Left, |_, window, _| {
            window.prevent_default();
        })
        .on_click(move |_, window, cx| {
            let next = state.update(cx, |s, cx| {
                let n = if s.open_id.as_ref() == Some(&sid_c) {
                    None
                } else {
                    Some(sid_c.clone())
                };
                s.open_id = n.clone();
                cx.notify();
                n
            });
            if let Some(cb) = &on_preview {
                cb(next.as_deref(), window, cx);
            }
        })
        .child(format_grouped(num as u64))
        .into_any_element()
}

fn source_glyph_el(source: &CitedSource, look: &Look) -> AnyElement {
    let tone = SourceTone::from_site(source.site.as_ref());
    let (fg, bg) = look.tone_colors(tone);
    let content: AnyElement = if let Some(icon) = &source.icon {
        svg()
            .path(icon.clone())
            .size(px(11.))
            .text_color(fg)
            .into_any_element()
    } else {
        div()
            .text_size(px(9.5))
            .line_height(px(9.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg)
            .child(source.initial())
            .into_any_element()
    };

    div()
        .flex_none()
        .size(GLYPH_SIZE)
        .rounded(px(5.))
        .overflow_hidden()
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(content)
        .into_any_element()
}

fn glyph_close(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 10.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(p(2.5, 2.5));
            pb.line_to(p(7.5, 7.5));
            pb.move_to(p(7.5, 2.5));
            pb.line_to(p(2.5, 7.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(10.))
    .into_any_element()
}

fn glyph_external(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 12.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(p(4.5, 3.));
            pb.line_to(p(9., 3.));
            pb.line_to(p(9., 7.5));
            pb.move_to(p(8.8, 3.2));
            pb.line_to(p(3., 9.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(12.))
    .into_any_element()
}

fn glyph_copy(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 12.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let sw = px(1.4 * s);
            let r = point(px(1.4 * s), px(1.4 * s));
            let mut pb1 = PathBuilder::stroke(sw);
            pb1.move_to(p(5.6, 4.2));
            pb1.line_to(p(8.6, 4.2));
            pb1.arc_to(r, px(0.), false, true, p(10., 5.6));
            pb1.line_to(p(10., 8.6));
            pb1.arc_to(r, px(0.), false, true, p(8.6, 10.));
            pb1.line_to(p(5.6, 10.));
            pb1.arc_to(r, px(0.), false, true, p(4.2, 8.6));
            pb1.line_to(p(4.2, 5.6));
            pb1.arc_to(r, px(0.), false, true, p(5.6, 4.2));
            pb1.close();
            if let Ok(path) = pb1.build() {
                window.paint_path(path, color);
            }

            let r2 = point(px(1.2 * s), px(1.2 * s));
            let mut pb2 = PathBuilder::stroke(sw);
            pb2.move_to(p(7.8, 2.6));
            pb2.arc_to(r2, px(0.), false, false, p(6.6, 2.));
            pb2.line_to(p(3.2, 2.));
            pb2.arc_to(r2, px(0.), false, false, p(2., 3.2));
            pb2.line_to(p(2., 6.6));
            pb2.arc_to(r2, px(0.), false, false, p(2.6, 7.6));
            if let Ok(path) = pb2.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(12.))
    .into_any_element()
}

fn glyph_check(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 12.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.6 * s));
            pb.move_to(p(2.6, 6.3));
            pb.line_to(p(4.8, 8.5));
            pb.line_to(p(9.4, 3.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(12.))
    .into_any_element()
}

fn glyph_arrow_right(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 12.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(p(2.5, 6.));
            pb.line_to(p(9.5, 6.));
            pb.move_to(p(6.5, 3.));
            pb.line_to(p(9.5, 6.));
            pb.line_to(p(6.5, 9.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(12.))
    .into_any_element()
}
