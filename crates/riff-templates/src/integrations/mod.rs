//! riff-uiux `Integrations` (`integrations`): app directory with sticky
//! category/search/request bar, 2-column sections, brand badges, and connect
//! toggles.

use std::collections::HashSet;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Rgba, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout, ShellUser};

struct AppEntry {
    id: &'static str,
    name: &'static str,
    desc: &'static str,
    letter: &'static str,
    tile: Option<u32>,
    accent: u32,
    official: bool,
}

struct AppSection {
    title: &'static str,
    items: &'static [AppEntry],
    more_label: Option<&'static str>,
}

const POPULAR_APPS: &[AppEntry] = &[
    AppEntry {
        id: "slack",
        name: "Slack",
        desc: "Get alerts in your channels and act on them without leaving the conversation.",
        letter: "S",
        tile: None,
        accent: 0xe01e5a,
        official: true,
    },
    AppEntry {
        id: "notion",
        name: "Notion",
        desc: "Turn records into pages and keep project docs in sync both ways.",
        letter: "N",
        tile: None,
        accent: 0x171717,
        official: true,
    },
    AppEntry {
        id: "linear",
        name: "Linear",
        desc: "Create issues from customer feedback and track them to release.",
        letter: "L",
        tile: Some(0x5e6ad2),
        accent: 0xffffff,
        official: true,
    },
    AppEntry {
        id: "figma",
        name: "Figma",
        desc: "Preview designs inline and link frames to the work they belong to.",
        letter: "F",
        tile: None,
        accent: 0xa259ff,
        official: true,
    },
    AppEntry {
        id: "github",
        name: "GitHub",
        desc: "Link pull requests and see deploy status next to every task.",
        letter: "G",
        tile: Some(0x171717),
        accent: 0xffffff,
        official: true,
    },
    AppEntry {
        id: "hubspot",
        name: "HubSpot",
        desc: "Keep contacts, companies and deals matched across both tools.",
        letter: "H",
        tile: None,
        accent: 0xff7a59,
        official: true,
    },
];

const GOOGLE_APPS: &[AppEntry] = &[
    AppEntry {
        id: "google-drive",
        name: "Google Drive",
        desc: "Pick files from Drive and preview them without downloading.",
        letter: "D",
        tile: None,
        accent: 0x1fa463,
        official: false,
    },
    AppEntry {
        id: "google-calendar",
        name: "Google Calendar",
        desc: "See upcoming meetings with every contact in one timeline.",
        letter: "C",
        tile: None,
        accent: 0x4285f4,
        official: false,
    },
    AppEntry {
        id: "google-analytics",
        name: "Google Analytics",
        desc: "Attribute signups to the campaigns and pages that brought them.",
        letter: "A",
        tile: None,
        accent: 0xe37400,
        official: false,
    },
];

const COMM_APPS: &[AppEntry] = &[
    AppEntry {
        id: "zoom",
        name: "Zoom",
        desc: "Start meetings from any record and save the recording link.",
        letter: "Z",
        tile: Some(0x0b5cff),
        accent: 0xffffff,
        official: false,
    },
    AppEntry {
        id: "discord",
        name: "Discord",
        desc: "Post updates to community channels when something ships.",
        letter: "D",
        tile: Some(0x5865f2),
        accent: 0xffffff,
        official: false,
    },
    AppEntry {
        id: "intercom",
        name: "Intercom",
        desc: "See conversations next to the customer and reply from one place.",
        letter: "I",
        tile: Some(0x1f8ded),
        accent: 0xffffff,
        official: false,
    },
    AppEntry {
        id: "calendly",
        name: "Calendly",
        desc: "Log booked meetings and the answers people gave when booking.",
        letter: "C",
        tile: Some(0x006bff),
        accent: 0xffffff,
        official: false,
    },
    AppEntry {
        id: "typeform",
        name: "Typeform",
        desc: "Create records from form answers the moment they come in.",
        letter: "T",
        tile: Some(0x262627),
        accent: 0xffffff,
        official: false,
    },
    AppEntry {
        id: "dropbox",
        name: "Dropbox",
        desc: "Attach files from Dropbox and keep shared folders linked.",
        letter: "D",
        tile: None,
        accent: 0x0061ff,
        official: false,
    },
];

const SECTIONS: &[AppSection] = &[
    AppSection {
        title: "Popular",
        items: POPULAR_APPS,
        more_label: Some("Stripe, Zapier and 2 more"),
    },
    AppSection {
        title: "Google",
        items: GOOGLE_APPS,
        more_label: None,
    },
    AppSection {
        title: "Communication",
        items: COMM_APPS,
        more_label: Some("Mixpanel, Make and 1 more"),
    },
];

fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

struct IntegrationsState {
    tab: &'static str,
    connected: HashSet<&'static str>,
    toast: Option<SharedString>,
}

impl Default for IntegrationsState {
    fn default() -> Self {
        let mut connected = HashSet::new();
        connected.insert("slack");
        Self {
            tab: "All",
            connected,
            toast: None,
        }
    }
}

/// App integrations directory screen (`integrations`).
#[derive(IntoElement)]
pub struct IntegrationsScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl IntegrationsScreen {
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

impl RenderOnce for IntegrationsScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state =
            window.use_keyed_state(self.id.clone(), cx, |_, _| IntegrationsState::default());
        let snap = state.read(cx);
        let tab = snap.tab;
        let connected = snap.connected.clone();
        let toast = snap.toast.clone();

        let is_empty = self.empty && !self.loading;

        let st_req = state.clone();
        let toolbar = div()
            .mt(px(24.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div().flex().gap(px(2.)).children(
                    ["All", "Connected", "Available"]
                        .into_iter()
                        .enumerate()
                        .map(|(i, lbl)| {
                            let active = lbl == tab;
                            let st_t = state.clone();
                            div()
                                .id((SharedString::from(format!("{id_str}-tab")), i))
                                .h(px(28.))
                                .px(px(10.))
                                .rounded(px(7.))
                                .cursor(CursorStyle::PointingHand)
                                .when(active, |el| el.bg(look.chip).text_color(look.ink))
                                .when(!active, |el| {
                                    el.text_color(look.muted)
                                        .hover(|s| s.bg(look.hover).text_color(look.ink))
                                })
                                .flex()
                                .items_center()
                                .text_size(px(12.5))
                                .when(active, |el| el.font_weight(FontWeight::MEDIUM))
                                .on_click(move |_, _, cx| {
                                    st_t.update(cx, |st, cx| {
                                        st.tab = lbl;
                                        cx.notify();
                                    });
                                })
                                .child(lbl)
                        }),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(240.))
                            .h(px(28.))
                            .px(px(9.))
                            .rounded(px(8.))
                            .bg(look.card)
                            .shadow(look.card_shadow.clone())
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                svg()
                                    .path("icons/search.svg")
                                    .size(px(13.))
                                    .text_color(look.muted),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(look.placeholder)
                                    .child("Search integrations"),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-request")))
                            .label("Request")
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/plus.svg"))
                            .on_click(move |_, _, cx| {
                                st_req.update(cx, |st, cx| {
                                    st.toast = Some("Request sent – thanks!".into());
                                    cx.notify();
                                });
                            }),
                    ),
            );

        let mut sections_body = div().mt(px(32.)).flex().flex_col().gap(px(36.));
        if self.loading {
            for count in [6usize, 4usize] {
                let mut rows = div().mt(px(12.)).flex().flex_wrap().gap(px(16.));
                for _ in 0..count {
                    rows = rows.child(
                        div()
                            .w(px(380.))
                            .h(px(58.))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                Skeleton::new()
                                    .width(px(30.))
                                    .height(px(30.))
                                    .radius(px(8.)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .child(Skeleton::new().width(px(96.)).height(px(10.)))
                                    .child(Skeleton::new().width(px(200.)).height(px(8.))),
                            )
                            .child(
                                Skeleton::new()
                                    .width(px(28.))
                                    .height(px(28.))
                                    .radius(px(8.)),
                            ),
                    );
                }
                sections_body = sections_body.child(
                    div()
                        .flex()
                        .flex_col()
                        .child(Skeleton::new().width(px(120.)).height(px(12.)))
                        .child(rows),
                );
            }
        } else if is_empty {
            sections_body = sections_body.child(
                EmptyState::new("No integrations yet")
                    .icon(ButtonIcon::path("icons/blocks.svg"))
                    .text(
                        "The tools you can connect show up here – ask for the one your team uses.",
                    )
                    .action(
                        Button::new(SharedString::from(format!("{id_str}-empty-req")))
                            .label("Request integration")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/plus.svg")),
                    ),
            );
        } else {
            for (s_idx, sec) in SECTIONS.iter().enumerate() {
                let items: Vec<&AppEntry> = sec
                    .items
                    .iter()
                    .filter(|app| {
                        tab == "All" || (tab == "Connected") == connected.contains(app.id)
                    })
                    .collect();
                if items.is_empty() {
                    continue;
                }

                let mut grid = div().mt(px(12.)).flex().flex_col().gap(px(2.));
                for pair in items.chunks(2) {
                    let mut pair_row = div().w_full().flex().gap(px(32.));
                    for app in pair {
                        let is_on = connected.contains(app.id);
                        let st_tog = state.clone();
                        let aid = app.id;
                        let aname = app.name;
                        let tile_bg = app.tile.map(hex).unwrap_or(look.card);
                        let tile_fg = if app.tile.is_some() {
                            hex(0xffffff)
                        } else if app.accent == 0x171717 && look.is_dark {
                            look.ink
                        } else {
                            hex(app.accent)
                        };

                        pair_row = pair_row.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .h(px(58.))
                                .px(px(8.))
                                .mx(px(-8.))
                                .rounded(px(12.))
                                .hover(|s| s.bg(look.subtle))
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .size(px(30.))
                                        .flex_none()
                                        .rounded(px(8.))
                                        .bg(tile_bg)
                                        .when(app.tile.is_none(), |el| {
                                            el.shadow(look.card_shadow.clone())
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(tile_fg)
                                        .child(app.letter),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(5.))
                                                .child(
                                                    div()
                                                        .text_size(px(14.))
                                                        .line_height(px(19.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(look.ink)
                                                        .truncate()
                                                        .child(app.name),
                                                )
                                                .when(app.official, |el| {
                                                    el.child(
                                                        svg()
                                                            .path("icons/circle-check.svg")
                                                            .size(px(13.))
                                                            .text_color(look.faint),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .line_height(px(18.))
                                                .text_color(look.muted)
                                                .truncate()
                                                .child(app.desc),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "{id_str}-tog-{s_idx}-{aid}"
                                        )))
                                        .size(px(28.))
                                        .flex_none()
                                        .rounded(px(8.))
                                        .cursor(CursorStyle::PointingHand)
                                        .when(is_on, |el| el.bg(look.ink))
                                        .when(!is_on, |el| {
                                            el.bg(look.card).shadow(look.card_shadow.clone())
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_click(move |_, _, cx| {
                                            st_tog.update(cx, |st, cx| {
                                                if st.connected.contains(aid) {
                                                    st.connected.remove(aid);
                                                    st.toast = Some(SharedString::from(format!(
                                                        "{aname} disconnected"
                                                    )));
                                                } else {
                                                    st.connected.insert(aid);
                                                    st.toast = Some(SharedString::from(format!(
                                                        "{aname} connected"
                                                    )));
                                                }
                                                cx.notify();
                                            });
                                        })
                                        .child(
                                            svg()
                                                .path(if is_on {
                                                    "icons/check.svg"
                                                } else {
                                                    "icons/plus.svg"
                                                })
                                                .size(px(14.))
                                                .text_color(if is_on {
                                                    look.on_ink
                                                } else {
                                                    look.text
                                                }),
                                        ),
                                ),
                        );
                    }
                    if pair.len() == 1 {
                        pair_row = pair_row.child(div().flex_1());
                    }
                    grid = grid.child(pair_row);
                }

                let mut sec_el = div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(15.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(sec.title),
                    )
                    .child(grid);

                if let Some(more) = sec.more_label {
                    sec_el = sec_el.child(
                        div()
                            .mt(px(8.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(13.))
                            .text_color(look.text)
                            .child(more)
                            .child(
                                svg()
                                    .path("icons/chevron-down.svg")
                                    .size(px(13.))
                                    .text_color(look.faint),
                            ),
                    );
                }
                sections_body = sections_body.child(sec_el);
            }
        }

        let page = div()
            .w_full()
            .max_w(px(860.))
            .mx_auto()
            .px(px(28.))
            .py(px(36.))
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(22.))
                    .line_height(px(28.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child("Integrations"),
            )
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px(13.5))
                    .text_color(look.muted)
                    .child("Connect the tools your team already uses and work with them right in the chat."),
            )
            .child(toolbar)
            .child(sections_body);

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active("Integrations")
            .no_header()
            .child(page);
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
            IntegrationsScreen::new("integrations-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_integrations_light_dark_and_empty(cx: &mut TestAppContext) {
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
