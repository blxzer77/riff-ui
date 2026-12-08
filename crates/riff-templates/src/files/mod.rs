//! riff-uiux `Folders / Overview` (`files`): folder grid/list with access
//! tabs, sort and search, plus a file templates section with document/PDF/sheet
//! card previews and empty/loading states.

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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileKind {
    Doc,
    Pdf,
    Xls,
}

impl FileKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Doc => "Document",
            Self::Pdf => "PDF",
            Self::Xls => "Spreadsheet",
        }
    }

    pub(crate) fn badge(self) -> (&'static str, u32) {
        match self {
            Self::Doc => ("DOC", 0x0190fe),
            Self::Pdf => ("PDF", 0xf04438),
            Self::Xls => ("XLS", 0x1e8a4f),
        }
    }
}

pub(crate) struct FolderSeed {
    pub(crate) name: &'static str,
    pub(crate) access: &'static str,
    pub(crate) file_count: usize,
}

const FOLDERS: &[FolderSeed] = &[
    FolderSeed {
        name: "Q3 Campaign",
        access: "Shared",
        file_count: 5,
    },
    FolderSeed {
        name: "Brand assets",
        access: "Shared",
        file_count: 3,
    },
    FolderSeed {
        name: "Hiring",
        access: "Private",
        file_count: 4,
    },
    FolderSeed {
        name: "Research",
        access: "Private",
        file_count: 2,
    },
];

struct TemplateSeed {
    name: &'static str,
    kind: FileKind,
    owner: &'static str,
    shared: bool,
}

const TEMPLATES: &[TemplateSeed] = &[
    TemplateSeed {
        name: "Design-Book",
        kind: FileKind::Doc,
        owner: "Alex Morgan",
        shared: false,
    },
    TemplateSeed {
        name: "Brand-Guidelines",
        kind: FileKind::Pdf,
        owner: "Jonas Weber",
        shared: true,
    },
    TemplateSeed {
        name: "Campaign-Budget",
        kind: FileKind::Xls,
        owner: "Jonas Weber",
        shared: true,
    },
    TemplateSeed {
        name: "Weekly-Report",
        kind: FileKind::Xls,
        owner: "Alex Morgan",
        shared: false,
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

pub(crate) fn render_blue_folder_mark(size_px: f32) -> impl IntoElement {
    let tab_w = size_px * 0.44;
    let tab_h = size_px * 0.22;
    let body_h = size_px * 0.68;
    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_none()
        .flex()
        .flex_col()
        .justify_end()
        .pb(px(size_px * 0.08))
        .child(
            div()
                .w(px(tab_w))
                .h(px(tab_h))
                .ml(px(size_px * 0.06))
                .mb(px(-2.))
                .rounded_t(px(3.))
                .bg(hex(0x00a1ff)),
        )
        .child(
            div()
                .w_full()
                .h(px(body_h))
                .rounded(px(5.))
                .bg(hex(0x3cc7ff))
                .border_t_1()
                .border_color(hex(0x7ad8ff)),
        )
}

pub(crate) fn render_file_preview_card(
    name: &'static str,
    kind: FileKind,
    meta_left: SharedString,
    meta_right: Option<(&'static str, &'static str)>,
    look: &ShellLook,
) -> impl IntoElement {
    let (badge_txt, badge_hex) = kind.badge();
    let preview_lines = match kind {
        FileKind::Doc => div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .w(px(72.))
                    .h(px(6.))
                    .rounded(px(3.))
                    .bg(look.line_strong),
            )
            .child(div().w_full().h(px(4.)).rounded(px(2.)).bg(look.line))
            .child(div().w(px(110.)).h(px(4.)).rounded(px(2.)).bg(look.line))
            .child(div().w(px(90.)).h(px(4.)).rounded(px(2.)).bg(look.line))
            .into_any_element(),
        FileKind::Pdf => div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .w_full()
                    .h(px(34.))
                    .rounded(px(4.))
                    .bg(look.subtle)
                    .border_1()
                    .border_color(look.line),
            )
            .child(
                div()
                    .w(px(96.))
                    .h(px(4.))
                    .rounded(px(2.))
                    .bg(look.line_strong),
            )
            .child(div().w(px(76.)).h(px(4.)).rounded(px(2.)).bg(look.line))
            .into_any_element(),
        FileKind::Xls => div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .children((0..4).map(|r| {
                div().flex().gap(px(4.)).children((0..3).map(move |c| {
                    div().flex_1().h(px(10.)).rounded(px(2.)).bg(if r == 0 {
                        look.chip
                    } else if c == 0 {
                        look.subtle
                    } else {
                        look.line_soft
                    })
                }))
            }))
            .into_any_element(),
    };

    div()
        .w(px(196.))
        .flex_none()
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .h(px(116.))
                .p(px(12.))
                .rounded(px(10.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .justify_between()
                .child(preview_lines)
                .child(
                    div().flex().justify_end().child(
                        div()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(hex(badge_hex))
                            .text_size(px(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(hex(0xffffff))
                            .child(badge_txt),
                    ),
                ),
        )
        .child(
            div()
                .mt(px(8.))
                .text_size(px(13.))
                .line_height(px(20.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .truncate()
                .child(name),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(look.muted)
                .child(div().truncate().child(meta_left))
                .when_some(meta_right, |el, (icon, access)| {
                    el.child(div().text_color(look.faint).child("·"))
                        .child(svg().path(icon).size(px(11.)).text_color(look.muted))
                        .child(div().flex_none().child(access))
                }),
        )
}

struct FilesState {
    folder_tab: &'static str,
    template_tab: &'static str,
    list_view: bool,
    extra_folders: Vec<SharedString>,
    toast: Option<SharedString>,
}

impl Default for FilesState {
    fn default() -> Self {
        Self {
            folder_tab: "All",
            template_tab: "All",
            list_view: false,
            extra_folders: Vec::new(),
            toast: None,
        }
    }
}

/// Files & folders overview screen (`files`).
#[derive(IntoElement)]
pub struct FilesScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl FilesScreen {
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

impl RenderOnce for FilesScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| FilesState::default());
        let snap = state.read(cx);
        let folder_tab = snap.folder_tab;
        let template_tab = snap.template_tab;
        let list_view = snap.list_view;
        let extra_folders = snap.extra_folders.clone();
        let toast = snap.toast.clone();

        let is_empty = self.empty && !self.loading;

        let visible_folders: Vec<(SharedString, &'static str, usize)> = if is_empty {
            Vec::new()
        } else {
            FOLDERS
                .iter()
                .map(|f| (SharedString::from(f.name), f.access, f.file_count))
                .chain(extra_folders.into_iter().map(|n| (n, "Private", 0)))
                .filter(|(_, acc, _)| folder_tab == "All" || *acc == folder_tab)
                .collect()
        };

        let visible_templates: Vec<&TemplateSeed> = if is_empty {
            Vec::new()
        } else {
            TEMPLATES
                .iter()
                .filter(|t| match template_tab {
                    "Mine" => t.owner == "Alex Morgan",
                    "Shared with me" => t.owner != "Alex Morgan",
                    _ => true,
                })
                .collect()
        };

        let pill_tabs =
            |key: &str, items: &[&'static str], current: &'static str, is_folder: bool| {
                let st_t = state.clone();
                let id_t = id_str.clone();
                let key_s = key.to_owned();
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .children(items.iter().enumerate().map(move |(i, &item)| {
                        let active = item == current;
                        let st_c = st_t.clone();
                        div()
                            .id((SharedString::from(format!("{id_t}-{key_s}")), i))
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
                                st_c.update(cx, |st, cx| {
                                    if is_folder {
                                        st.folder_tab = item;
                                    } else {
                                        st.template_tab = item;
                                    }
                                    cx.notify();
                                });
                            })
                            .child(item)
                    }))
            };

        let search_pill = |placeholder: &'static str| {
            div()
                .w(px(172.))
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
                        .child(placeholder),
                )
        };

        // Section 1: Folders
        let st_view = state.clone();
        let st_new_folder = state.clone();
        let folder_bar = div()
            .mt(px(26.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child("Folders")
                    .when(!self.loading, |el| {
                        el.child(
                            div()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(look.muted)
                                .child(visible_folders.len().to_string()),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(pill_tabs(
                        "ftab",
                        &["All", "Shared", "Private"],
                        folder_tab,
                        true,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id(SharedString::from(format!("{id_str}-view-toggle")))
                                    .size(px(28.))
                                    .rounded(px(7.))
                                    .bg(look.card)
                                    .shadow(look.card_shadow.clone())
                                    .cursor(CursorStyle::PointingHand)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(move |_, _, cx| {
                                        st_view.update(cx, |st, cx| {
                                            st.list_view = !st.list_view;
                                            cx.notify();
                                        });
                                    })
                                    .child(
                                        svg()
                                            .path(if list_view {
                                                "icons/layout-grid.svg"
                                            } else {
                                                "icons/list.svg"
                                            })
                                            .size(px(14.))
                                            .text_color(look.muted),
                                    ),
                            )
                            .child(search_pill("Search folders..."))
                            .child(
                                Button::new(SharedString::from(format!("{id_str}-create-folder")))
                                    .label("Create folder")
                                    .size(ButtonSize::Sm)
                                    .icon(ButtonIcon::path("icons/plus.svg"))
                                    .on_click(move |_, _, cx| {
                                        st_new_folder.update(cx, |st, cx| {
                                            let n = st.extra_folders.len() + 1;
                                            st.extra_folders.push(if n == 1 {
                                                "Untitled folder".into()
                                            } else {
                                                SharedString::from(format!("Untitled folder {n}"))
                                            });
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
            );

        let folder_grid = if self.loading {
            div()
                .mt(px(16.))
                .flex()
                .gap(px(11.))
                .children([96., 72., 112., 84.].into_iter().map(|w| {
                    div()
                        .flex_1()
                        .h(px(56.))
                        .px(px(12.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            Skeleton::new()
                                .width(px(26.))
                                .height(px(22.))
                                .radius(px(6.)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(Skeleton::new().width(px(w)).height(px(10.)))
                                .child(Skeleton::new().width(px(64.)).height(px(8.))),
                        )
                }))
                .into_any_element()
        } else if visible_folders.is_empty() {
            div()
                .mt(px(16.))
                .child(
                    EmptyState::new("No folders yet")
                        .icon(ButtonIcon::path("icons/folder.svg"))
                        .text("Folders keep the files you work on in chats together. Create one to get started.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-empty-folder"))).label("New folder")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/plus.svg")),
                        ),
                )
                .into_any_element()
        } else {
            let mut grid = div()
                .mt(px(16.))
                .flex()
                .when(list_view, |el| el.flex_col().gap(px(6.)))
                .when(!list_view, |el| el.flex_wrap().gap(px(11.)));
            for (i, (name, access, count)) in visible_folders.into_iter().enumerate() {
                let icon = if access == "Shared" {
                    "icons/users.svg"
                } else {
                    "icons/lock.svg"
                };
                grid = grid.child(
                    div()
                        .id((SharedString::from(format!("{id_str}-folder")), i))
                        .when(!list_view, |el| el.w(px(198.)).h(px(56.)))
                        .when(list_view, |el| el.w_full().h(px(48.)))
                        .pl(px(12.))
                        .pr(px(14.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.card_shadow.clone())
                        .cursor(CursorStyle::PointingHand)
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(render_blue_folder_mark(26.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .line_height(px(20.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.strong)
                                        .truncate()
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.))
                                        .text_size(px(12.))
                                        .line_height(px(16.))
                                        .text_color(look.muted)
                                        .child(
                                            svg().path(icon).size(px(11.)).text_color(look.muted),
                                        )
                                        .child(format!(
                                            "{access} · {count} {}",
                                            if count == 1 { "file" } else { "files" }
                                        )),
                                ),
                        ),
                );
            }
            grid.into_any_element()
        };

        // Section 2: File templates
        let st_add_tpl = state.clone();
        let template_bar = div()
            .mt(px(32.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child("File templates")
                    .when(!self.loading, |el| {
                        el.child(
                            div()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(look.muted)
                                .child(visible_templates.len().to_string()),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(pill_tabs(
                        "ttab",
                        &["All", "Mine", "Shared with me"],
                        template_tab,
                        false,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(search_pill("Search templates..."))
                            .child(
                                Button::new(SharedString::from(format!("{id_str}-add-tpl")))
                                    .label("Add template")
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Sm)
                                    .icon(ButtonIcon::path("icons/plus.svg"))
                                    .on_click(move |_, _, cx| {
                                        st_add_tpl.update(cx, |st, cx| {
                                            st.toast = Some("Template added".into());
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
            );

        let template_grid = if self.loading {
            div()
                .mt(px(16.))
                .flex()
                .gap(px(12.))
                .children([120., 96., 136., 104.].into_iter().map(|w| {
                    div()
                        .w(px(196.))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(Skeleton::new().height(px(116.)).radius(px(10.)))
                        .child(Skeleton::new().width(px(w)).height(px(10.)))
                        .child(Skeleton::new().width(px(88.)).height(px(8.)))
                }))
                .into_any_element()
        } else if visible_templates.is_empty() {
            div()
                .mt(px(16.))
                .child(
                    EmptyState::new("No templates yet")
                        .icon(ButtonIcon::path("icons/file-text.svg"))
                        .text("Templates are documents your team starts from again and again. Add the first one here.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-empty-tpl"))).label("Add template")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/plus.svg")),
                        ),
                )
                .into_any_element()
        } else {
            div()
                .mt(px(16.))
                .flex()
                .flex_wrap()
                .gap(px(12.))
                .children(visible_templates.into_iter().map(|t| {
                    let left = SharedString::from(format!("{} · {}", t.kind.label(), t.owner));
                    let right = if t.shared {
                        ("icons/users.svg", "Shared")
                    } else {
                        ("icons/lock.svg", "Private")
                    };
                    render_file_preview_card(t.name, t.kind, left, Some(right), &look)
                }))
                .into_any_element()
        };

        let page = div()
            .w_full()
            .max_w(px(880.))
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
                    .child("Files"),
            )
            .child(
                div()
                    .mt(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(13.5))
                    .text_color(look.muted)
                    .child(
                        "See files you recently used in chats and manage files saved in folders.",
                    )
                    .child(div().text_color(look.accent).child("Learn more")),
            )
            .child(folder_bar)
            .child(folder_grid)
            .child(template_bar)
            .child(template_grid);

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active("Folders")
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
            FilesScreen::new("files-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_files_light_dark_and_empty(cx: &mut TestAppContext) {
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
