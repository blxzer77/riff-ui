//! BlurCrossfade: story cells matching `stories/blur-crossfade.json` plus the
//! Release 2.4 interactive demo (status button with `morph="both"` + cycling
//! release notes with `morph="height"`).

use gpui_kit::*;
use riff_ui::blur_crossfade::{BlurCrossfade, BlurCrossfadeAs, BlurCrossfadeMorph};
use riff_ui::button::Button;
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "contentKey",
    "morph",
    "as",
    "duration",
    "blur",
    "width",
    "variant",
    "title",
    "body",
    "label",
    "tone",
];

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let content_key = props.str("contentKey").unwrap_or("default").to_owned();
    let morph = match props.str("morph").unwrap_or("height") {
        "height" => BlurCrossfadeMorph::Height,
        "both" => BlurCrossfadeMorph::Both,
        "none" => BlurCrossfadeMorph::None,
        other => return Err(format!("unknown morph {other:?}")),
    };
    let as_el = match props.str("as").unwrap_or("div") {
        "div" => BlurCrossfadeAs::Div,
        "span" => BlurCrossfadeAs::Span,
        other => return Err(format!("unknown as {other:?}")),
    };
    let duration_ms = props.i64("duration").unwrap_or(420).max(0) as u64;
    let blur = props.f32("blur").unwrap_or(10.0);
    let width = props.f32("width");

    let variant = props.str("variant").unwrap_or("note").to_owned();
    let title = props.str("title").unwrap_or("").to_owned();
    let body = props.str("body").unwrap_or("").to_owned();
    let label = props.str("label").unwrap_or("").to_owned();
    let tone = props.str("tone").unwrap_or("neutral").to_owned();

    if !matches!(variant.as_str(), "note" | "pill" | "inline") {
        return Err(format!("unknown variant {variant:?}"));
    }
    if !matches!(tone.as_str(), "neutral" | "info" | "success") {
        return Err(format!("unknown tone {tone:?}"));
    }

    let bcf = BlurCrossfade::new(SharedString::from(format!("story-bcf-{id}")), content_key)
        .morph(morph)
        .as_element(as_el)
        .duration_ms(duration_ms)
        .blur(px(blur))
        .content(move |_, cx| {
            let theme = RiffTheme::global(cx);
            render_inner(theme, &variant, &title, &body, &label, &tone)
        });

    if let Some(w) = width {
        Ok(div().w(px(w)).child(bcf).into_any_element())
    } else {
        Ok(bcf.into_any_element())
    }
}

fn render_inner(
    theme: &RiffTheme,
    variant: &str,
    title: &str,
    body: &str,
    label: &str,
    tone: &str,
) -> AnyElement {
    match variant {
        "pill" => {
            let (bg, fg) = match tone {
                "info" => (theme.info_soft, theme.info),
                "success" => (theme.success_soft, theme.success),
                _ => (theme.subtle, theme.ink),
            };
            div()
                .flex_none()
                .h(px(28.))
                .px(px(12.))
                .rounded_full()
                .bg(bg)
                .flex()
                .items_center()
                .font_family(theme.font_family.clone())
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(18.))
                .text_color(fg)
                .whitespace_nowrap()
                .child(label.to_owned())
                .into_any_element()
        }
        "inline" => div()
            .flex_none()
            .font_family(theme.font_family.clone())
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(18.))
            .text_color(theme.muted)
            .whitespace_nowrap()
            .child(label.to_owned())
            .into_any_element(),
        _ => div()
            .py(px(12.))
            .px(px(14.))
            .rounded(px(10.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border)
            .flex()
            .flex_col()
            .gap(px(4.))
            .font_family(theme.font_family.clone())
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(18.))
                    .text_color(theme.ink)
                    .child(title.to_owned()),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::NORMAL)
                    .line_height(px(19.))
                    .text_color(theme.muted)
                    .child(body.to_owned()),
            )
            .into_any_element(),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

const NOTES: [(&str, &str); 3] = [
    (
        "Faster instant search",
        "Workspace queries now stream matching threads, commands, and files as you type.",
    ),
    (
        "Unified keyboard navigation",
        "Jump between projects, filter active views, and trigger quick actions without leaving the keyboard. Press ? anywhere to review every shortcut and customize bindings per workspace.",
    ),
    (
        "Cleaner notifications",
        "Low-priority alerts now collapse automatically.",
    ),
];

const STATUSES: [(&str, &str); 3] = [
    ("idle", "Publish"),
    ("busy", "Publishing…"),
    ("done", "Published"),
];

#[derive(Default)]
struct Demo {
    status_idx: usize,
    note_idx: usize,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let (status_key, status_label) = STATUSES[self.status_idx];
        let (note_title, note_body) = NOTES[self.note_idx];
        let note_key = format!("note-{}", self.note_idx);
        let note_counter = format!("{} / {}", self.note_idx + 1, NOTES.len());

        let w_status = cx.entity().downgrade();
        let w_next = cx.entity().downgrade();
        let status_idx = self.status_idx;

        let status_pill = div()
            .id("bcf-demo-status-btn")
            .role(Role::Button)
            .aria_label(status_label)
            .cursor(CursorStyle::PointingHand)
            .h(px(30.))
            .px(px(12.))
            .rounded_full()
            .bg(match status_idx {
                1 => theme.info_soft,
                2 => theme.success_soft,
                _ => theme.primary,
            })
            .flex()
            .items_center()
            .on_click(move |_, _, cx| {
                let _ = w_status.update(cx, |this, cx| {
                    this.status_idx = (this.status_idx + 1) % STATUSES.len();
                    cx.notify();
                });
            })
            .child(
                BlurCrossfade::new("bcf-demo-status", status_key)
                    .morph(BlurCrossfadeMorph::Both)
                    .as_element(BlurCrossfadeAs::Span)
                    .content(move |_, cx| {
                        let t = RiffTheme::global(cx);
                        let fg = match status_idx {
                            1 => t.info,
                            2 => t.success,
                            _ => t.on_primary,
                        };
                        div()
                            .flex_none()
                            .font_family(t.font_family.clone())
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(18.))
                            .text_color(fg)
                            .whitespace_nowrap()
                            .child(status_label)
                            .into_any_element()
                    }),
            );

        div()
            .w(px(420.))
            .p(px(16.))
            .rounded(theme.radius_lg)
            .bg(theme.surface)
            .shadow(theme.shadow_card.clone())
            .font_family(theme.font_family.clone())
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(20.))
                            .text_color(theme.ink)
                            .child("Release 2.4"),
                    )
                    .child(status_pill),
            )
            .child(
                BlurCrossfade::new("bcf-demo-notes", note_key)
                    .morph(BlurCrossfadeMorph::Height)
                    .content(move |_, cx| {
                        let t = RiffTheme::global(cx);
                        div()
                            .p(px(12.))
                            .rounded(px(8.))
                            .bg(t.subtle)
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .line_height(px(18.))
                                    .text_color(t.ink)
                                    .child(note_title),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(19.))
                                    .text_color(t.muted)
                                    .child(note_body),
                            )
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted)
                            .child(note_counter),
                    )
                    .child(
                        Button::new("bcf-demo-next")
                            .secondary()
                            .small()
                            .label("Next")
                            .on_click(move |_, _, cx| {
                                let _ = w_next.update(cx, |this, cx| {
                                    this.note_idx = (this.note_idx + 1) % NOTES.len();
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }
}
