//! riff-uiux `AgentGallery`: slim vertical-labelled gradient panels flanking a
//! centered open agent workspace screen, with keyboard/arrow navigation.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, div, font,
    img, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{hex, mix, tabular_figures, tracked_font_text_el};
use crate::theme::RiffTheme;
use style::{Look, NARROW_BP, rasterize_panel_art, rasterize_vertical_label};

/// One agent entry in [`AgentGallery`].
#[derive(Clone, Debug)]
pub struct GalleryItem {
    pub id: SharedString,
    pub name: SharedString,
    pub description: SharedString,
    pub colors: [Hsla; 2],
    pub trigger: Option<SharedString>,
    pub steps: Vec<SharedString>,
    pub skills: Vec<SharedString>,
    pub guardrail: Option<SharedString>,
}

impl GalleryItem {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        description: impl Into<SharedString>,
        colors: [Hsla; 2],
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: description.into(),
            colors,
            trigger: None,
            steps: Vec::new(),
            skills: Vec::new(),
            guardrail: None,
        }
    }

    pub fn trigger(mut self, trigger: impl Into<SharedString>) -> Self {
        self.trigger = Some(trigger.into());
        self
    }

    pub fn steps(mut self, steps: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.steps = steps.into_iter().map(Into::into).collect();
        self
    }

    pub fn skills(mut self, skills: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.skills = skills.into_iter().map(Into::into).collect();
        self
    }

    pub fn guardrail(mut self, guardrail: impl Into<SharedString>) -> Self {
        self.guardrail = Some(guardrail.into());
        self
    }
}

/// Built-in 7-agent playbook catalog matching riff-uiux.
pub fn default_gallery_items() -> Vec<GalleryItem> {
    vec![
        GalleryItem::new(
            "triage",
            "Support triage",
            "Sorts new tickets by urgency and routes them to the right team.",
            [hex(0xa651f0), hex(0xe9dafa)],
        )
        .trigger("Ticket created")
        .steps([
            "Read the ticket and detect the product area.",
            "Set priority from customer plan and sentiment.",
            "Assign the team and post a summary in the thread.",
        ])
        .skills(["Classify ticket", "Summarize thread"])
        .guardrail("Cannot close tickets"),
        GalleryItem::new(
            "enrich",
            "Lead enrichment",
            "Fills in company data for every new lead before sales picks it up.",
            [hex(0x4fb0fe), hex(0xc7e6ff)],
        )
        .trigger("Lead added")
        .steps([
            "Look up the company by email domain.",
            "Add size, industry and location to the record.",
            "Score the lead and notify the owner above 80.",
        ])
        .skills(["Find company", "Score lead"])
        .guardrail("Cannot change lead owner"),
        GalleryItem::new(
            "recap",
            "Meeting recap",
            "Turns call transcripts into notes, decisions and next steps.",
            [hex(0xee3e9e), hex(0xfad0e7)],
        )
        .trigger("Call ended")
        .steps([
            "Pull the transcript from the recording.",
            "Write a short recap with decisions and owners.",
            "Create follow-up tasks and share the notes.",
        ])
        .skills(["Write recap", "Create tasks"])
        .guardrail("Cannot email external guests"),
        GalleryItem::new(
            "churn",
            "Churn watch",
            "Spots accounts that go quiet and suggests a save play.",
            [hex(0xf28a2e), hex(0xfed7aa)],
        )
        .trigger("Usage drops 30%")
        .steps([
            "Compare weekly usage against the last quarter.",
            "Check open tickets and recent NPS answers.",
            "Draft a check-in for the account manager.",
        ])
        .skills(["Read usage", "Draft check-in"])
        .guardrail("Cannot offer discounts"),
        GalleryItem::new(
            "onboard",
            "Onboarding coach",
            "Guides new customers through setup and nudges when they get stuck.",
            [hex(0x13b3a0), hex(0xd6f1ee)],
        )
        .trigger("Workspace created")
        .steps([
            "Send a welcome note with the first three steps.",
            "Watch for steps that stay open for two days.",
            "Offer a short call when setup stalls.",
        ])
        .skills(["Send nudge", "Book call"])
        .guardrail("Cannot change billing"),
        GalleryItem::new(
            "review",
            "Content review",
            "Checks drafts for tone, claims and brand terms before they ship.",
            [hex(0x4fb0fe), hex(0xe0f1ff)],
        )
        .trigger("Draft submitted")
        .steps([
            "Check tone against the brand guide.",
            "Flag claims that need a source.",
            "Suggest fixes inline and tag the author.",
        ])
        .skills(["Check tone", "Flag claims"])
        .guardrail("Cannot publish"),
        GalleryItem::new(
            "release",
            "Release notes",
            "Writes customer-facing notes from merged pull requests.",
            [hex(0xa651f0), hex(0xe6d4fa)],
        )
        .trigger("Release tagged")
        .steps([
            "Collect merged pull requests since the last tag.",
            "Group them into features, fixes and changes.",
            "Draft notes in plain language for review.",
        ])
        .skills(["Group changes", "Write notes"])
        .guardrail("Cannot post without review"),
    ]
}

pub(crate) fn item_seed(id: &str) -> u32 {
    id.encode_utf16()
        .fold(7u32, |acc, unit| (acc * 31 + unit as u32) % 997)
}

pub(crate) fn avatar_initials(name: &str) -> String {
    name.split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .flat_map(char::to_uppercase)
        .collect()
}

#[derive(Hash, PartialEq, Eq)]
struct ArtCacheKey {
    w: u32,
    h: u32,
    a_bits: [u32; 4],
    b_bits: [u32; 4],
    dark: bool,
    sat_pct: u32,
}

#[derive(Hash, PartialEq, Eq)]
struct LabelCacheKey {
    text: String,
    size_tenths: u32,
    rgba_bits: [u32; 4],
    scale_tenths: u32,
}

struct GalleryState {
    active: usize,
    hovered_slot: Option<isize>,
    root_width: Cell<Pixels>,
    focus: FocusHandle,
    art_cache: HashMap<ArtCacheKey, Arc<RenderImage>>,
    label_cache: HashMap<LabelCacheKey, (Arc<RenderImage>, Pixels, Pixels)>,
}

/// Interactive agent feature-section carousel with slim gradient panels and an
/// open product workspace screen.
#[derive(IntoElement)]
pub struct AgentGallery {
    id: ElementId,
    title: SharedString,
    subtitle: Option<SharedString>,
    items: Vec<GalleryItem>,
    default_index: Option<usize>,
}

impl AgentGallery {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: "Agents that run your playbook".into(),
            subtitle: Some(
                "Give each agent its steps, tools and limits – then let it work inside the tools your team already uses."
                    .into(),
            ),
            items: default_gallery_items(),
            default_index: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn subtitle(mut self, subtitle: Option<impl Into<SharedString>>) -> Self {
        self.subtitle = subtitle.map(Into::into);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = GalleryItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    pub fn default_index(mut self, index: usize) -> Self {
        self.default_index = Some(index);
        self
    }
}

fn hsla_bits(c: Hsla) -> [u32; 4] {
    let r = c.to_rgb();
    [r.r.to_bits(), r.g.to_bits(), r.b.to_bits(), r.a.to_bits()]
}

fn mini_spark(seed: u32, color: Hsla) -> AnyElement {
    let pts: Vec<(f32, f32)> = (0..10)
        .map(|n| {
            let x = (n * 8) as f32;
            let y = 15.0 - ((seed * (n + 5) * 7 + n * 3) % 13) as f32;
            (x, y)
        })
        .collect();
    div()
        .flex_none()
        .w(px(54.))
        .h(px(20.))
        .mb(px(2.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    // viewBox="-2 -2 78 20"
                    let map = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * ((x + 2.0) / 78.0),
                            b.origin.y + b.size.height * ((y + 2.0) / 20.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.5));
                    for (i, &(x, y)) in pts.iter().enumerate() {
                        if i == 0 {
                            pb.move_to(map(x, y));
                        } else {
                            pb.line_to(map(x, y));
                        }
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    if let Some(&(lx, ly)) = pts.last() {
                        let c = map(lx, ly);
                        let r = b.size.height * (2.2 / 20.0);
                        let mut dot = PathBuilder::fill();
                        for i in 0..=14 {
                            let a = (i as f32 / 14.0) * std::f32::consts::TAU;
                            let p = point(c.x + r * a.cos(), c.y + r * a.sin());
                            if i == 0 {
                                dot.move_to(p);
                            } else {
                                dot.line_to(p);
                            }
                        }
                        if let Ok(p) = dot.build() {
                            window.paint_path(p, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn nav_arrow_icon(left: bool, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(17.))
        .h(px(17.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut shaft = PathBuilder::stroke(px(1.6));
                    shaft.move_to(pt(5.0, 12.0));
                    shaft.line_to(pt(19.0, 12.0));
                    if let Ok(p) = shaft.build() {
                        window.paint_path(p, color);
                    }
                    let mut head = PathBuilder::stroke(px(1.6));
                    if left {
                        head.move_to(pt(11.0, 6.0));
                        head.line_to(pt(5.0, 12.0));
                        head.line_to(pt(11.0, 18.0));
                    } else {
                        head.move_to(pt(13.0, 6.0));
                        head.line_to(pt(19.0, 12.0));
                        head.line_to(pt(13.0, 18.0));
                    }
                    if let Ok(p) = head.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

#[derive(Clone, Copy)]
enum MiniGlyph {
    Chevrons,
    Sync,
    Search,
    Filter,
    Clip,
    Note,
    Chart,
    File,
    Plug,
}

fn mini_glyph(kind: MiniGlyph, size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let seg = |x0: f32, y0: f32, x1: f32, y1: f32, w: &mut Window| {
                        let mut pb = PathBuilder::stroke(px(1.2));
                        pb.move_to(pt(x0, y0));
                        pb.line_to(pt(x1, y1));
                        if let Ok(p) = pb.build() {
                            w.paint_path(p, color);
                        }
                    };
                    match kind {
                        MiniGlyph::Chevrons => {
                            let mut p1 = PathBuilder::stroke(px(1.2));
                            p1.move_to(pt(8.0, 10.0));
                            p1.line_to(pt(12.0, 6.0));
                            p1.line_to(pt(16.0, 10.0));
                            if let Ok(p) = p1.build() {
                                window.paint_path(p, color);
                            }
                            let mut p2 = PathBuilder::stroke(px(1.2));
                            p2.move_to(pt(8.0, 14.0));
                            p2.line_to(pt(12.0, 18.0));
                            p2.line_to(pt(16.0, 14.0));
                            if let Ok(p) = p2.build() {
                                window.paint_path(p, color);
                            }
                        }
                        MiniGlyph::Sync => {
                            let mut c = PathBuilder::stroke(px(1.2));
                            for i in 0..=16 {
                                let a = (i as f32 / 16.0) * std::f32::consts::TAU;
                                let p = pt(12.0 + a.cos() * 6.5, 12.0 + a.sin() * 6.5);
                                if i == 0 {
                                    c.move_to(p);
                                } else {
                                    c.line_to(p);
                                }
                            }
                            if let Ok(p) = c.build() {
                                window.paint_path(p, color);
                            }
                        }
                        MiniGlyph::Search => {
                            let mut c = PathBuilder::stroke(px(1.2));
                            for i in 0..=16 {
                                let a = (i as f32 / 16.0) * std::f32::consts::TAU;
                                let p = pt(10.5 + a.cos() * 6.0, 10.5 + a.sin() * 6.0);
                                if i == 0 {
                                    c.move_to(p);
                                } else {
                                    c.line_to(p);
                                }
                            }
                            if let Ok(p) = c.build() {
                                window.paint_path(p, color);
                            }
                            seg(15.2, 15.2, 20.0, 20.0, window);
                        }
                        MiniGlyph::Filter => {
                            seg(5.0, 7.0, 19.0, 7.0, window);
                            seg(8.0, 12.0, 16.0, 12.0, window);
                            seg(11.0, 17.0, 13.0, 17.0, window);
                        }
                        MiniGlyph::Clip => {
                            let mut p = PathBuilder::stroke(px(1.2));
                            p.move_to(pt(16.5, 7.5));
                            p.line_to(pt(9.0, 15.0));
                            p.line_to(pt(12.0, 18.0));
                            p.line_to(pt(19.5, 10.5));
                            p.line_to(pt(14.5, 5.5));
                            p.line_to(pt(7.0, 13.0));
                            if let Ok(path) = p.build() {
                                window.paint_path(path, color);
                            }
                        }
                        MiniGlyph::Note => {
                            let mut p = PathBuilder::stroke(px(1.2));
                            p.move_to(pt(5.5, 5.5));
                            p.line_to(pt(18.5, 5.5));
                            p.line_to(pt(18.5, 15.5));
                            p.line_to(pt(10.0, 15.5));
                            p.line_to(pt(6.0, 18.5));
                            p.line_to(pt(6.0, 15.5));
                            p.line_to(pt(5.5, 15.5));
                            p.line_to(pt(5.5, 5.5));
                            if let Ok(path) = p.build() {
                                window.paint_path(path, color);
                            }
                        }
                        MiniGlyph::Chart => {
                            seg(6.0, 18.0, 6.0, 11.0, window);
                            seg(10.0, 18.0, 10.0, 7.0, window);
                            seg(14.0, 18.0, 14.0, 13.0, window);
                            seg(18.0, 18.0, 18.0, 9.0, window);
                        }
                        MiniGlyph::File => {
                            let mut p = PathBuilder::stroke(px(1.2));
                            p.move_to(pt(7.0, 3.5));
                            p.line_to(pt(14.0, 3.5));
                            p.line_to(pt(18.0, 7.5));
                            p.line_to(pt(18.0, 20.0));
                            p.line_to(pt(7.0, 20.0));
                            p.line_to(pt(7.0, 3.5));
                            if let Ok(path) = p.build() {
                                window.paint_path(path, color);
                            }
                            let mut f = PathBuilder::stroke(px(1.2));
                            f.move_to(pt(14.0, 3.5));
                            f.line_to(pt(14.0, 7.5));
                            f.line_to(pt(18.0, 7.5));
                            if let Ok(path) = f.build() {
                                window.paint_path(path, color);
                            }
                        }
                        MiniGlyph::Plug => {
                            seg(9.0, 4.0, 9.0, 8.0, window);
                            seg(15.0, 4.0, 15.0, 8.0, window);
                            seg(7.0, 8.0, 17.0, 8.0, window);
                            let mut cup = PathBuilder::stroke(px(1.2));
                            cup.move_to(pt(7.5, 8.0));
                            cup.line_to(pt(7.5, 12.0));
                            cup.line_to(pt(12.0, 15.5));
                            cup.line_to(pt(16.5, 12.0));
                            cup.line_to(pt(16.5, 8.0));
                            if let Ok(path) = cup.build() {
                                window.paint_path(path, color);
                            }
                            seg(12.0, 15.5, 12.0, 20.0, window);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn mini_avatar(name: &str, size: Pixels, font_size: Pixels, look: &Look) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .rounded_full()
        .bg(look.soft)
        .border_1()
        .border_color(look.chip_line)
        .flex()
        .items_center()
        .justify_center()
        .text_size(font_size)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(look.text)
        .child(avatar_initials(name))
        .into_any_element()
}

fn underlined_token(text: &str, look: &Look) -> AnyElement {
    div()
        .pb(px(1.))
        .border_b_1()
        .border_color(look.chip_line)
        .text_color(look.ink)
        .child(text.to_owned())
        .into_any_element()
}

fn build_workspace_screen(
    item: &GalleryItem,
    open_w: f32,
    narrow: bool,
    look: &Look,
    tnum_font: &gpui_kit::Font,
    font_family: &SharedString,
    window: &mut Window,
) -> AnyElement {
    let seed = item_seed(item.id.as_ref());
    let steps: Vec<&SharedString> = item.steps.iter().filter(|s| !s.is_empty()).collect();
    let kpis = [
        ("Runs", format!("{}", 40 + (seed % 160)), hex(0x1e8a4f)),
        ("Success", format!("{}%", 94 + (seed % 6)), hex(0x14b3f0)),
        (
            "Time saved",
            format!("{:.1}h", 2.0 + (seed % 70) as f32 / 10.0),
            hex(0xa651f0),
        ),
        ("Escalated", format!("{}", 1 + (seed % 7)), hex(0xee3e9e)),
    ];

    let screen_w = (open_w - 88.0).max(640.0);
    let page_px = ((screen_w - 560.0) / 2.0).max(28.0);
    let grad_mark = linear_gradient(
        135.,
        linear_color_stop(item.colors[0], 0.),
        linear_color_stop(item.colors[1], 1.),
    );

    // Top bar
    let bar = div()
        .w_full()
        .h(px(48.))
        .px(px(14.))
        .bg(look.screen)
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .flex_none()
                .w(px(18.))
                .h(px(18.))
                .rounded(px(5.))
                .bg(look.ink),
        )
        .child(
            div()
                .h(px(28.))
                .pl(px(6.))
                .pr(px(8.))
                .rounded(px(8.))
                .border_1()
                .border_color(look.chip_line)
                .flex()
                .items_center()
                .gap(px(7.))
                .min_w_0()
                .child(
                    div()
                        .flex_none()
                        .w(px(16.))
                        .h(px(16.))
                        .rounded(px(5.))
                        .bg(grad_mark),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(item.name.clone()),
                )
                .child(mini_glyph(MiniGlyph::Chevrons, px(12.), look.muted)),
        )
        .child(div().flex_1())
        .child(
            div()
                .flex_none()
                .py(px(5.))
                .px(px(10.))
                .rounded(px(8.))
                .shadow(look.new_shadow.clone())
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .child("+ New agent"),
        )
        .child(mini_avatar("Lena Hart", px(26.), px(9.), look));

    // KPI row: 4 equal columns matching CSS `grid-template-columns: repeat(4, minmax(0, 1fr))`
    let kpi_col_w = (screen_w - 2.0 * page_px) / 4.0;
    let mut kpi_row = div().mb(px(12.)).w_full().flex();
    let mut kpi_num_font = tnum_font.clone();
    kpi_num_font.weight = FontWeight::SEMIBOLD;
    for (idx, (lbl, val, col)) in kpis.into_iter().enumerate() {
        let val_el = tracked_font_text_el(
            val,
            kpi_num_font.clone(),
            px(15.),
            px(18.),
            px(15. * -0.02),
            look.ink,
            window,
        );
        kpi_row = kpi_row.child(
            div()
                .flex_none()
                .w(px(kpi_col_w))
                .when(idx == 0, |d| d.pr(px(12.)))
                .when(idx > 0, |d| {
                    d.px(px(12.)).border_l_1().border_color(look.screen_line)
                })
                .flex()
                .items_end()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(10.5))
                                .line_height(px(13.))
                                .text_color(look.muted)
                                .whitespace_nowrap()
                                .child(lbl),
                        )
                        .child(val_el),
                )
                .child(mini_spark(seed + idx as u32 * 13, col)),
        );
    }

    // Tabs
    let tabs = div()
        .mb(px(14.))
        .mx(px(-page_px))
        .px(px(page_px))
        .border_b_1()
        .border_color(look.screen_line)
        .flex()
        .gap(px(16.))
        .text_size(px(11.5))
        .line_height(px(14.))
        .child(div().pb(px(8.)).text_color(look.muted).child("Runs"))
        .child(div().pb(px(8.)).text_color(look.muted).child("Tools"))
        .child(
            div()
                .relative()
                .pb(px(8.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .child("Context")
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(1.5))
                        .bg(look.ink),
                ),
        )
        .child(div().pb(px(8.)).text_color(look.muted).child("Settings"));

    // Toolbar
    let toolbar = div()
        .mb(px(14.))
        .w_full()
        .flex()
        .gap(px(6.))
        .child(
            div()
                .flex_1()
                .h(px(30.))
                .px(px(10.))
                .rounded(px(10.))
                .bg(look.screen)
                .border_1()
                .border_color(look.chip_line)
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(11.))
                .text_color(look.muted)
                .child(mini_glyph(MiniGlyph::Search, px(13.), look.muted))
                .child("Search context…"),
        )
        .child(
            div()
                .flex_none()
                .h(px(30.))
                .px(px(10.))
                .rounded(px(10.))
                .bg(look.screen)
                .border_1()
                .border_color(look.chip_line)
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(11.))
                .text_color(look.ink)
                .child(mini_glyph(MiniGlyph::Filter, px(13.), look.ink))
                .child("All"),
        );

    let feed_dot = |g: MiniGlyph, app_grad: bool| -> AnyElement {
        div()
            .flex_none()
            .w(px(25.))
            .h(px(25.))
            .rounded_full()
            .when(app_grad, |d| d.bg(grad_mark))
            .when(!app_grad, |d| {
                d.bg(look.page).border_1().border_color(look.chip_line)
            })
            .flex()
            .items_center()
            .justify_center()
            .child(mini_glyph(
                g,
                px(12.),
                if app_grad { hex(0xffffff) } else { look.muted },
            ))
            .into_any_element()
    };

    let guardrail_ph = match &item.guardrail {
        Some(g) => format!("Add context, e.g. “{g}”"),
        None => "Add context…".to_owned(),
    };

    let mut feed = div()
        .relative()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .absolute()
                .left(px(12.))
                .top(px(24.))
                .bottom(px(8.))
                .w(px(1.))
                .bg(look.screen_line),
        )
        // Compose row
        .child(
            div()
                .relative()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(mini_avatar("Lena Hart", px(25.), px(8.5), look))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pt(px(10.))
                        .pr(px(10.))
                        .pb(px(8.))
                        .pl(px(12.))
                        .rounded(px(12.))
                        .bg(look.screen)
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .flex_col()
                        .gap(px(18.))
                        .text_size(px(11.5))
                        .text_color(look.muted)
                        .child(guardrail_ph)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(mini_glyph(MiniGlyph::Clip, px(13.), look.muted))
                                .child(
                                    div()
                                        .py(px(4.))
                                        .px(px(9.))
                                        .rounded(px(8.))
                                        .bg(look.soft)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child("Add context"),
                                ),
                        ),
                ),
        );

    if let Some(first_step) = steps.first() {
        feed = feed.child(
            div()
                .relative()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(feed_dot(MiniGlyph::Note, false))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .mt(px(3.))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .child(mini_avatar("Jonas Weber", px(18.), px(7.5), look))
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child("Jonas Weber"),
                                )
                                .child("added context · today"),
                        )
                        .child(
                            div()
                                .mt(px(7.))
                                .py(px(9.))
                                .px(px(12.))
                                .rounded(px(10.))
                                .bg(look.screen)
                                .shadow(look.card_shadow.clone())
                                .text_size(px(11.5))
                                .line_height(px(17.))
                                .text_color(look.ink)
                                .child((*first_step).clone()),
                        ),
                ),
        );
    }

    feed = feed
        .child(
            div()
                .relative()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(feed_dot(MiniGlyph::Chart, false))
                .child(
                    div()
                        .flex_1()
                        .mt(px(3.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(11.5))
                        .text_color(look.muted)
                        .child(mini_avatar("Mara Lindqvist", px(18.), px(7.5), look))
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child("Mara Lindqvist"),
                        )
                        .child("generated a")
                        .child(underlined_token("Weekly summary", look))
                        .child("· 1d ago"),
                ),
        )
        .child(
            div()
                .relative()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(feed_dot(MiniGlyph::File, false))
                .child(
                    div()
                        .flex_1()
                        .mt(px(3.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(11.5))
                        .text_color(look.muted)
                        .child(mini_avatar("Mara Lindqvist", px(18.), px(7.5), look))
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child("Mara Lindqvist"),
                        )
                        .child("added")
                        .child(underlined_token("playbook.pdf", look))
                        .child(div().w(px(9.)).h(px(11.)).rounded(px(2.)).bg(look.red))
                        .child("and")
                        .child(underlined_token("accounts.csv", look))
                        .child(
                            div()
                                .w(px(9.))
                                .h(px(11.))
                                .rounded(px(2.))
                                .bg(look.csv_green),
                        )
                        .child("· 2d ago"),
                ),
        );

    if steps.len() > 1 {
        let rest: String = steps[1..]
            .iter()
            .map(|s| s.as_ref())
            .collect::<Vec<_>>()
            .join(" ");
        feed = feed.child(
            div()
                .relative()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(feed_dot(MiniGlyph::Note, false))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .mt(px(3.))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .child(mini_avatar("Jonas Weber", px(18.), px(7.5), look))
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child("Jonas Weber"),
                                )
                                .child("added context · 2d ago"),
                        )
                        .child(
                            div()
                                .mt(px(7.))
                                .py(px(9.))
                                .px(px(12.))
                                .rounded(px(10.))
                                .bg(look.screen)
                                .shadow(look.card_shadow.clone())
                                .text_size(px(11.5))
                                .line_height(px(17.))
                                .text_color(look.ink)
                                .child(rest),
                        ),
                ),
        );
    }

    feed = feed.child(
        div()
            .relative()
            .flex()
            .items_start()
            .gap(px(10.))
            .child(feed_dot(MiniGlyph::Plug, true))
            .child(
                div()
                    .flex_1()
                    .mt(px(3.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(11.5))
                    .text_color(look.muted)
                    .child("Connected")
                    .child(underlined_token("Slack", look))
                    .child("and")
                    .child(underlined_token("HubSpot", look))
                    .child("· 3d ago"),
            ),
    );

    let sub_line = match &item.trigger {
        Some(t) => format!("Triggered by “{t}” · Owner Lena Hart"),
        None => "Owner Lena Hart".to_owned(),
    };
    let mut h3_font = font(font_family.clone());
    h3_font.weight = FontWeight::SEMIBOLD;
    let h3_el = tracked_font_text_el(
        item.name.clone(),
        h3_font,
        px(15.),
        px(18.),
        px(15. * -0.01),
        look.ink,
        window,
    );

    let page = div()
        .w_full()
        .pt(px(16.))
        .px(px(page_px))
        .pb(px(24.))
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .child(div().w(px(30.)).h(px(30.)).rounded(px(8.)).bg(grad_mark))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(11.))
                        .line_height(px(13.5))
                        .text_color(look.muted)
                        .child("3m ago")
                        .child(mini_glyph(MiniGlyph::Sync, px(13.), look.muted)),
                ),
        )
        .child(div().mt(px(8.)).mb(px(2.)).child(h3_el))
        .child(
            div()
                .mb(px(12.))
                .text_size(px(11.))
                .line_height(px(13.5))
                .text_color(look.muted)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(sub_line),
        )
        .child(kpi_row)
        .child(tabs)
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.ink)
                .child("Agent context"),
        )
        .child(
            div()
                .mt(px(3.))
                .mb(px(12.))
                .text_size(px(11.))
                .line_height(px(13.5))
                .text_color(look.muted)
                .child("Goals, files and rules the agent uses on every run."),
        )
        .child(toolbar)
        .child(feed);

    div()
        .absolute()
        .top(if narrow { px(40.) } else { px(44.) })
        .left(if narrow { px(22.) } else { px(44.) })
        .w(px(screen_w))
        .min_h(px(620.))
        .rounded(px(16.))
        .bg(look.page)
        .shadow(look.screen_shadow.clone())
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(bar)
        .child(page)
        .into_any_element()
}

impl RenderOnce for AgentGallery {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let dark = theme.mode.is_dark();
        let count = self.items.len();

        let init_idx = self
            .default_index
            .filter(|&i| i < count)
            .unwrap_or(count / 2);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                GalleryState {
                    active: init_idx,
                    hovered_slot: None,
                    root_width: Cell::new(px(0.)),
                    focus: cx.focus_handle(),
                    art_cache: HashMap::new(),
                    label_cache: HashMap::new(),
                }
            });

        let (active_raw, hovered_slot, root_w, focus) = {
            let s = state.read(cx);
            (
                s.active,
                s.hovered_slot,
                s.root_width.get(),
                s.focus.clone(),
            )
        };
        let active = if count == 0 { 0 } else { active_raw % count };
        let measured_w = if root_w > px(0.) {
            root_w.as_f32()
        } else {
            1100.0
        };
        let narrow = measured_w <= NARROW_BP.as_f32();

        // Heading
        let h2_size = if narrow { 24.0 } else { 30.0 };
        let mut h2_font = font(theme.font_family.clone());
        h2_font.weight = FontWeight::SEMIBOLD;
        let h2_el = tracked_font_text_el(
            self.title.clone(),
            h2_font,
            px(h2_size),
            px(h2_size * 1.15),
            px(h2_size * -0.025),
            look.page_ink,
            window,
        );

        let head = div()
            .w_full()
            .max_w(px(620.))
            .mx_auto()
            .mb(px(36.))
            .px(px(20.))
            .flex()
            .flex_col()
            .items_center()
            .child(h2_el)
            .when_some(self.subtitle, |d, sub| {
                d.child(
                    div()
                        .mt(px(12.))
                        .text_size(px(16.))
                        .line_height(px(24.))
                        .text_color(look.page_muted)
                        .text_center()
                        .child(sub),
                )
            });

        if count == 0 {
            return div()
                .id(self.id)
                .w_full()
                .py(px(8.))
                .font_family(theme.font_family)
                .text_color(look.page_ink)
                .flex()
                .flex_col()
                .child(head)
                .child(
                    div()
                        .py(px(48.))
                        .px(px(20.))
                        .text_size(px(15.))
                        .text_color(look.page_muted)
                        .text_center()
                        .child("No agents yet."),
                );
        }

        let panel_h = if narrow { 400.0f32 } else { 560.0 };
        let side_w = if narrow { 56.0f32 } else { 104.0 };
        let gap = if narrow { 10.0f32 } else { 14.0 };
        let open_w = if narrow {
            (measured_w - 2.0 * (side_w + gap) - 24.0).max(200.0)
        } else {
            (measured_w * 0.70).min(1120.0)
        };

        // Determine how many side panels on each side cover the viewport
        let side_space = ((measured_w - open_w) * 0.5).max(0.0);
        let side_count = ((side_space / (side_w + gap)).ceil() as isize + 1).clamp(1, 4);
        let step = side_w + gap;
        let center_left = (measured_w - open_w) * 0.5;
        let scale = window.scale_factor().clamp(1.0, 2.0);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let mut panels_layer = div().relative().w_full().h(px(panel_h)).overflow_hidden();

        for rel in -side_count..=side_count {
            let dist = rel.unsigned_abs();
            let item_idx = ((active as isize + rel).rem_euclid(count as isize)) as usize;
            let item = &self.items[item_idx];
            let is_open = rel == 0;
            let is_far = dist >= 2;
            let is_hov = hovered_slot == Some(rel);

            let w = if is_open { open_w } else { side_w };
            let x = if is_open {
                center_left
            } else if rel < 0 {
                center_left + (rel as f32) * step
            } else {
                center_left + open_w + gap + ((rel - 1) as f32) * step
            };

            let sat = if is_open || is_hov {
                1.0f32
            } else if is_far {
                0.12
            } else {
                0.35
            };
            // Rasterize art at ~0.5x resolution (smooth gradients scale cleanly on GPU)
            let art_w = ((w * 0.5).round() as u32).clamp(28, 400);
            let art_h = ((panel_h * 0.5).round() as u32).clamp(120, 280);
            let art_key = ArtCacheKey {
                w: art_w,
                h: art_h,
                a_bits: hsla_bits(item.colors[0]),
                b_bits: hsla_bits(item.colors[1]),
                dark,
                sat_pct: (sat * 100.0).round() as u32,
            };
            let art_img = state.update(cx, |s, _| {
                s.art_cache
                    .entry(art_key)
                    .or_insert_with(|| {
                        rasterize_panel_art(
                            (art_w, art_h),
                            item.colors[0],
                            item.colors[1],
                            look.base_top,
                            look.base_bottom,
                            look.shine,
                            sat,
                        )
                    })
                    .clone()
            });

            let mut panel = div()
                .absolute()
                .top_0()
                .left(px(x))
                .w(px(w))
                .h(px(panel_h))
                .rounded(look.panel_radius)
                .overflow_hidden()
                .child(img(art_img).absolute().inset_0().size_full());

            if is_open {
                panel = panel.child(build_workspace_screen(
                    item,
                    open_w,
                    narrow,
                    &look,
                    &tnum_font,
                    &theme.font_family,
                    window,
                ));
            } else {
                let lbl_size = if narrow { 14.0f32 } else { 17.0 };
                let lbl_color = if is_far {
                    look.page_muted
                } else {
                    let mixed = mix(look.text, item.colors[0], 0.70);
                    Hsla {
                        a: mixed.a * 0.85,
                        ..mixed
                    }
                };
                let lkey = LabelCacheKey {
                    text: item.name.to_string(),
                    size_tenths: (lbl_size * 10.0).round() as u32,
                    rgba_bits: hsla_bits(lbl_color),
                    scale_tenths: (scale * 10.0).round() as u32,
                };
                let lbl_entry = state.update(cx, |s, _| {
                    if let Some(cached) = s.label_cache.get(&lkey) {
                        return Some(cached.clone());
                    }
                    let built = rasterize_vertical_label(
                        item.name.as_ref(),
                        lbl_size,
                        lbl_size * -0.01,
                        lbl_color,
                        scale,
                    )?;
                    s.label_cache.insert(lkey, built.clone());
                    Some(built)
                });

                let st_pick = state.clone();
                let st_hov = state.clone();
                panel = panel.child(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("slot-{rel}"))))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("Show {}", item.name)))
                        .test_support()
                        .absolute()
                        .inset_0()
                        .pb(if narrow { px(16.) } else { px(22.) })
                        .pl(if narrow { px(10.) } else { px(16.) })
                        .flex()
                        .items_end()
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_hov.update(cx, |s, cx| {
                                let next = if *h {
                                    Some(rel)
                                } else if s.hovered_slot == Some(rel) {
                                    None
                                } else {
                                    return;
                                };
                                s.hovered_slot = next;
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_pick.update(cx, |s, cx| {
                                s.active = item_idx;
                                s.hovered_slot = None;
                                cx.notify();
                            });
                        })
                        .when_some(lbl_entry, |d, (im, lw, lh)| {
                            d.child(img(im).w(lw).h(lh).max_h(px(panel_h - 44.0)))
                        }),
                );
            }

            panels_layer = panels_layer.child(panel);
        }

        let st_key = state.clone();
        let viewport = div()
            .id(ElementId::from((self.id.clone(), "viewport")))
            .w_full()
            .overflow_hidden()
            .when(count > 1, |d| {
                d.track_focus(&focus)
                    .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                        let next = match ev.keystroke.key.as_str() {
                            "right" => Some((active + 1) % count),
                            "left" => Some((active + count - 1) % count),
                            "home" => Some(0),
                            "end" => Some(count - 1),
                            _ => None,
                        };
                        if let Some(idx) = next {
                            st_key.update(cx, |s, cx| {
                                s.active = idx;
                                cx.notify();
                            });
                        }
                    })
            })
            .child(panels_layer);

        // Footer: caption + prev/next arrows
        let cur = &self.items[active];
        let cap_size = if narrow { 16.0 } else { 19.0 };
        let cap_lh = cap_size * 1.45;
        let foot_w = if narrow {
            (measured_w - 40.0).max(200.0)
        } else {
            open_w
        };

        let st_prev = state.clone();
        let st_next = state.clone();
        let btn_hov = look.btn_hover;

        // Styled caption with bold prefix using StyledText
        let bold_len = cur.name.len() + 1;
        let full_cap = format!("{}. {}", cur.name, cur.description);
        let styled_cap = gpui_kit::StyledText::new(full_cap).with_highlights([(
            0..bold_len,
            gpui_kit::HighlightStyle {
                color: Some(look.page_ink),
                font_weight: Some(FontWeight::MEDIUM),
                ..Default::default()
            },
        )]);
        let mut foot = div()
            .w(px(foot_w))
            .mx_auto()
            .mt(px(26.))
            .flex()
            .items_start()
            .justify_between()
            .gap(px(24.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .max_w(px(520.))
                    .text_size(px(cap_size))
                    .line_height(px(cap_lh))
                    .text_color(look.page_muted)
                    .child(styled_cap),
            );

        if count >= 2 {
            foot = foot.child(
                div()
                    .flex_none()
                    .rounded(look.arrows_radius)
                    .bg(look.btn)
                    .shadow(look.arrows_shadow)
                    .overflow_hidden()
                    .flex()
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "prev")))
                            .role(Role::Button)
                            .aria_label("Previous agent")
                            .test_support()
                            .w(px(42.))
                            .h(px(38.))
                            .border_r_1()
                            .border_color(look.btn_line)
                            .hover(move |s| s.bg(btn_hov))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_prev.update(cx, |s, cx| {
                                    s.active = (s.active + count - 1) % count;
                                    cx.notify();
                                });
                            })
                            .child(nav_arrow_icon(true, look.page_ink)),
                    )
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "next")))
                            .role(Role::Button)
                            .aria_label("Next agent")
                            .test_support()
                            .w(px(42.))
                            .h(px(38.))
                            .hover(move |s| s.bg(btn_hov))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_next.update(cx, |s, cx| {
                                    s.active = (s.active + 1) % count;
                                    cx.notify();
                                });
                            })
                            .child(nav_arrow_icon(false, look.page_ink)),
                    ),
            );
        }

        let st_root = state.clone();
        let width_probe = canvas(
            move |b, window, cx| {
                let prev = st_root.read(cx).root_width.get();
                if (prev - b.size.width).abs() > px(0.5) {
                    st_root.update(cx, |s, _| s.root_width.set(b.size.width));
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .py(px(8.))
            .overflow_hidden()
            .font_family(theme.font_family)
            .text_color(look.page_ink)
            .flex()
            .flex_col()
            .child(width_probe)
            .child(head)
            .child(viewport)
            .child(foot)
    }
}
