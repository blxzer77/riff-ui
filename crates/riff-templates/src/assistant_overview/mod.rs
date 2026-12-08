//! riff-uiux `AI Chat / Overview` (`assistant-overview`): workspace start page
//! with brand mark, `ChatComposer`, and a 5-card bento board underneath
//! (Activity 40-week heatmap, Recent chats, Usage meter, Files made for you,
//! and This month comparison).

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Bounds, Corners, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, RenderOnce, Rgba, SharedString, Styled as _, Window,
    canvas, div, fill, point, px, relative, size, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::chat_composer::{ChatComposer, default_apps, default_folders, default_models};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout, ShellUser, WorkAreaOptions};
use crate::assistant_home::assistant_default_chats;

const WEEKS: usize = 40;
const DAYS: usize = WEEKS * 7;

fn activity_counts() -> Vec<u32> {
    (0..DAYS)
        .map(|t| {
            let n = (t / 7) as f64;
            let r = t % 7;
            let i = ((t as f64 * 12.9898).sin() * 43758.5453) % 1.0;
            let a = (n / WEEKS as f64) * 5.0 + if r >= 5 { -2.5 } else { 1.0 };
            (a + i.abs() * 4.0 - 1.5).round().max(0.0) as u32
        })
        .collect()
}

fn activity_level(count: u32) -> u8 {
    match count {
        0 => 0,
        1..=2 => 1,
        3..=4 => 2,
        5..=6 => 3,
        _ => 4,
    }
}

fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

fn mix(fg: Hsla, bg: Hsla, fg_weight: f32) -> Hsla {
    let a = fg.to_rgb();
    let b = bg.to_rgb();
    let w = fg_weight.clamp(0.0, 1.0);
    Rgba {
        r: a.r * w + b.r * (1.0 - w),
        g: a.g * w + b.g * (1.0 - w),
        b: a.b * w + b.b * (1.0 - w),
        a: 1.0,
    }
    .into()
}

fn format_commas_u32(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    let len = s.len();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

const RECENT_CHATS: &[(&str, &str)] = &[
    ("Q3 launch messaging", "2 hours ago"),
    ("Ad hooks for the linen overshirt", "Yesterday"),
    ("Logo usage on partner sites", "3 days ago"),
];

const MADE_FILES: &[(&str, &str, &str)] = &[
    ("q3-launch-plan.md", "icons/file-text.svg", "1 hour ago"),
    (
        "budget-by-channel.csv",
        "icons/file-spreadsheet.svg",
        "Yesterday",
    ),
    (
        "competitor-pricing.csv",
        "icons/file-spreadsheet.svg",
        "Tue",
    ),
];

#[derive(Default)]
struct OverviewState {
    toast: Option<SharedString>,
}

/// AI Assistant Overview screen (`assistant-overview`).
#[derive(IntoElement)]
pub struct AssistantOverviewScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AssistantOverviewScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Acme".into(),
            loading: false,
            empty: false,
            layout: ShellLayout::Inset,
            width: None,
            height: None,
            freeze: None,
        }
    }

    pub fn workspace(mut self, name: impl Into<SharedString>) -> Self {
        self.workspace = name.into();
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn empty(mut self, empty: bool) -> Self {
        self.empty = empty;
        self
    }

    pub fn layout(mut self, layout: ShellLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze = Some(at);
        self
    }
}

impl RenderOnce for AssistantOverviewScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| OverviewState::default());
        let toast = state.read(cx).toast.clone();

        let is_empty = self.empty && !self.loading;
        let blue = hex(0x0190fe);
        let counts = activity_counts();
        let total_chats: u32 = counts.iter().sum();

        let brand_header = div()
            .flex()
            .items_center()
            .gap(px(9.))
            .child(
                div()
                    .size(px(22.))
                    .rounded(px(5.))
                    .bg(look.ink)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().size(px(8.)).rounded(px(2.)).bg(look.panel)),
            )
            .child(
                div()
                    .text_size(px(22.))
                    .line_height(px(28.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child("riff-uiux"),
            );

        let state_send = state.clone();
        let composer = ChatComposer::new(SharedString::from(format!("{id_str}-composer")))
            .placeholder("Help me brainstorm ideas for…")
            .models(default_models())
            .folders(default_folders())
            .apps(default_apps())
            .connected_apps(["gmail"])
            .width(px(672.))
            .on_send(move |text, _model, _, cx| {
                if !text.trim().is_empty() {
                    state_send.update(cx, |st, cx| {
                        st.toast = Some(SharedString::from(format!("Sent: {}", text.trim())));
                        cx.notify();
                    });
                }
            });

        let card_shell = |look: &ShellLook| {
            div()
                .px(px(12.))
                .py(px(10.))
                .rounded(px(12.))
                .bg(look.panel)
                .border_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(8.))
                .min_w_0()
        };

        let card_head = |icon: &'static str, title: &'static str, look: &ShellLook| {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .child(svg().path(icon).size(px(14.)).text_color(look.muted))
                .child(title)
        };

        let below = if is_empty {
            div().w_full().mt(px(28.)).child(
                EmptyState::new("Nothing here yet")
                    .icon(ButtonIcon::path("icons/sparkles.svg"))
                    .text("Your activity, recent chats, usage and the files made for you show up here after your first chat.")
                    .action(
                        Button::new(SharedString::from(format!("{id_str}-start-chat"))).label("Start a chat")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/message-square.svg")),
                    ),
            )
        } else {
            // Card 1: Activity heatmap (40 cols × 7 rows).
            let chip_color = look.chip;
            let panel_color = look.panel;
            let levels: Vec<u8> = counts.iter().copied().map(activity_level).collect();
            let heatmap = if self.loading {
                Skeleton::new()
                    .height(px(68.))
                    .radius(px(4.))
                    .into_any_element()
            } else {
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<Pixels>, _, window, _| {
                        let gap = 2.0f32;
                        let w: f32 = bounds.size.width.into();
                        let cell = ((w - gap * (WEEKS as f32 - 1.0)) / WEEKS as f32).max(2.0);
                        let ox: f32 = bounds.origin.x.into();
                        let oy: f32 = bounds.origin.y.into();
                        let palette = [
                            chip_color,
                            mix(blue, panel_color, 0.22),
                            mix(blue, panel_color, 0.45),
                            mix(blue, panel_color, 0.70),
                            blue,
                        ];
                        for wk in 0..WEEKS {
                            for day in 0..7 {
                                let lvl = levels[wk * 7 + day] as usize;
                                let x = ox + wk as f32 * (cell + gap);
                                let y = oy + day as f32 * (cell + gap);
                                window.paint_quad(
                                    fill(
                                        Bounds::new(point(px(x), px(y)), size(px(cell), px(cell))),
                                        palette[lvl],
                                    )
                                    .corner_radii(Corners::all(px(2.))),
                                );
                            }
                        }
                    },
                )
                .w_full()
                .h(px(68.))
                .into_any_element()
            };

            let activity_card = card_shell(&look)
                .flex_1()
                .child(card_head("icons/activity.svg", "Activity", &look))
                .child(heatmap)
                .child(if self.loading {
                    div()
                        .mt_auto()
                        .flex()
                        .justify_between()
                        .child(Skeleton::new().width(px(180.)).height(px(8.)))
                        .child(Skeleton::new().width(px(56.)).height(px(8.)))
                } else {
                    div()
                        .mt_auto()
                        .flex()
                        .justify_between()
                        .gap(px(8.))
                        .text_size(px(11.5))
                        .line_height(px(16.))
                        .child(div().text_color(look.text).truncate().child(format!(
                            "{} chats · 214 files · 38 automations",
                            format_commas_u32(total_chats)
                        )))
                        .child(div().flex_none().text_color(look.muted).child("Feb – Nov"))
                });

            // Card 2: Recent chats.
            let mut recent_list = div().mx(px(-6.)).flex().flex_col().gap(px(2.));
            if self.loading {
                for (i, w) in [180., 212., 156.].into_iter().enumerate() {
                    let mw = [40., 48., 36.][i];
                    recent_list = recent_list.child(
                        div()
                            .px(px(6.))
                            .py(px(3.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Skeleton::new()
                                    .width(px(18.))
                                    .height(px(18.))
                                    .radius(px(6.)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(Skeleton::new().width(px(w)).height(px(10.))),
                            )
                            .child(Skeleton::new().width(px(mw)).height(px(8.))),
                    );
                }
            } else {
                for (i, (title, at)) in RECENT_CHATS.iter().enumerate() {
                    recent_list = recent_list.child(
                        div()
                            .id((SharedString::from(format!("{id_str}-recent")), i))
                            .px(px(6.))
                            .py(px(3.))
                            .rounded(px(8.))
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(look.hover))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .size(px(18.))
                                    .flex_none()
                                    .rounded(px(6.))
                                    .bg(look.chip)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/message-square.svg")
                                            .size(px(11.))
                                            .text_color(look.muted),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.5))
                                    .line_height(px(18.))
                                    .text_color(look.ink)
                                    .child(*title),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(11.))
                                    .line_height(px(15.))
                                    .text_color(look.muted)
                                    .child(*at),
                            ),
                    );
                }
            }

            let recent_card = card_shell(&look)
                .flex_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(card_head("icons/message-square.svg", "Recent chats", &look))
                        .when(!self.loading, |el| {
                            el.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(look.text)
                                    .child("6 more"),
                            )
                        }),
                )
                .child(recent_list);

            // Card 3: Usage (1/4 width).
            let usage_card = card_shell(&look)
                .flex_1()
                .child(card_head("icons/sparkles.svg", "Usage", &look))
                .child(if self.loading {
                    div()
                        .mt_auto()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(Skeleton::new().width(px(120.)).height(px(14.)))
                        .child(Skeleton::new().height(px(4.)).radius(px(2.)))
                        .child(Skeleton::new().width(px(72.)).height(px(8.)))
                } else {
                    div()
                        .mt_auto()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .text_size(px(18.))
                                        .line_height(px(24.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child("1,284"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child("/ 2,000 credits"),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(4.))
                                .rounded(px(2.))
                                .bg(look.chip)
                                .overflow_hidden()
                                .child(div().w(relative(1284. / 2000.)).h_full().bg(blue)),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .child("Resets Dec 1"),
                        )
                });

            // Card 4: Files made for you (2/4 width).
            let mut files_list = div().mx(px(-6.)).flex().flex_col().gap(px(2.));
            if self.loading {
                for (i, w) in [136., 164., 148.].into_iter().enumerate() {
                    let mw = [40., 48., 36.][i];
                    files_list = files_list.child(
                        div()
                            .px(px(6.))
                            .py(px(3.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Skeleton::new()
                                    .width(px(18.))
                                    .height(px(18.))
                                    .radius(px(6.)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(Skeleton::new().width(px(w)).height(px(10.))),
                            )
                            .child(Skeleton::new().width(px(mw)).height(px(8.))),
                    );
                }
            } else {
                for (i, (name, icon, at)) in MADE_FILES.iter().enumerate() {
                    files_list = files_list.child(
                        div()
                            .id((SharedString::from(format!("{id_str}-file")), i))
                            .px(px(6.))
                            .py(px(3.))
                            .rounded(px(8.))
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(look.hover))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .size(px(18.))
                                    .flex_none()
                                    .rounded(px(6.))
                                    .bg(look.chip)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(svg().path(*icon).size(px(11.)).text_color(look.muted)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.5))
                                    .line_height(px(18.))
                                    .text_color(look.ink)
                                    .child(*name),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(11.))
                                    .line_height(px(15.))
                                    .text_color(look.muted)
                                    .child(*at),
                            ),
                    );
                }
            }

            let files_card = card_shell(&look)
                .w(px(420.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(card_head(
                            "icons/file-text.svg",
                            "Files made for you",
                            &look,
                        ))
                        .when(!self.loading, |el| {
                            el.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(look.text)
                                    .child("11 more"),
                            )
                        }),
                )
                .child(files_list);

            // Card 5: This month (1/4 width).
            let month_card = card_shell(&look)
                .flex_1()
                .child(card_head("icons/trending-up.svg", "This month", &look))
                .child(
                    div()
                        .mt_auto()
                        .flex()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(look.muted)
                                        .child("Chats"),
                                )
                                .child(if self.loading {
                                    Skeleton::new()
                                        .width(px(36.))
                                        .height(px(14.))
                                        .into_any_element()
                                } else {
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .text_size(px(18.))
                                                .line_height(px(24.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child("36"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(look.success)
                                                .child("+12"),
                                        )
                                        .into_any_element()
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(look.muted)
                                        .child("Files made"),
                                )
                                .child(if self.loading {
                                    Skeleton::new()
                                        .width(px(28.))
                                        .height(px(14.))
                                        .into_any_element()
                                } else {
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .text_size(px(18.))
                                                .line_height(px(24.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child("14"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(look.danger)
                                                .child("−3"),
                                        )
                                        .into_any_element()
                                }),
                        ),
                );

            div()
                .w_full()
                .mt(px(28.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_stretch()
                        .gap(px(8.))
                        .child(activity_card)
                        .child(recent_card),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_stretch()
                        .gap(px(8.))
                        .child(usage_card)
                        .child(files_card)
                        .child(month_card),
                )
        };

        let body = div()
            .w_full()
            .min_h_full()
            .px(px(24.))
            .py(px(40.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(880.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(brand_header)
                    .child(div().mt(px(24.)).child(composer))
                    .child(below),
            );

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active("New chat")
            .chats(assistant_default_chats())
            .work_area(WorkAreaOptions::demo())
            .default_panel_open(false)
            .no_header()
            .child(body);
        if let Some(msg) = toast {
            shell = shell.toast(msg);
        }
        if let Some(w) = self.width {
            shell = shell.width(w);
        }
        if let Some(h) = self.height {
            shell = shell.height(h);
        }
        shell
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Context, Render, TestAppContext, Window};
    use riff_ui::theme::{ThemeMode, set_mode};

    use super::*;

    struct Host {
        empty: bool,
        loading: bool,
    }

    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            AssistantOverviewScreen::new("assistant-overview-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_assistant_overview_light_dark_and_empty(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            for (empty, loading) in [(false, false), (true, false), (false, true)] {
                let (_view, vcx) = cx.add_window_view(|_, _| Host { empty, loading });
                vcx.run_until_parked();
            }
        }
    }
}
