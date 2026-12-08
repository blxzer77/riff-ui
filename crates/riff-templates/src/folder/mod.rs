//! riff-uiux `Folders / Detail` (`folder`): breadcrumb bar, back link, folder
//! title with share & upload actions, and a grid of file preview cards.

use std::time::Duration;

use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout, ShellUser};
use crate::files::{FileKind, render_blue_folder_mark, render_file_preview_card};

struct FolderFileSeed {
    name: &'static str,
    kind: FileKind,
    edited: &'static str,
}

const Q3_FILES: &[FolderFileSeed] = &[
    FolderFileSeed {
        name: "Campaign-Brief",
        kind: FileKind::Doc,
        edited: "2 hours ago",
    },
    FolderFileSeed {
        name: "Launch-Plan",
        kind: FileKind::Pdf,
        edited: "Yesterday",
    },
    FolderFileSeed {
        name: "Media-Budget",
        kind: FileKind::Xls,
        edited: "Yesterday",
    },
    FolderFileSeed {
        name: "Ad-Copy",
        kind: FileKind::Doc,
        edited: "3 days ago",
    },
    FolderFileSeed {
        name: "Results-Q2",
        kind: FileKind::Xls,
        edited: "Last week",
    },
];

#[derive(Default)]
struct FolderState {
    toast: Option<SharedString>,
}

/// Single folder detail screen (`folder`).
#[derive(IntoElement)]
pub struct FolderScreen {
    id: ElementId,
    workspace: SharedString,
    folder: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl FolderScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Acme".into(),
            folder: "Q3 Campaign".into(),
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

    pub fn folder(mut self, name: impl Into<SharedString>) -> Self {
        self.folder = name.into();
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

impl RenderOnce for FolderScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| FolderState::default());
        let toast = state.read(cx).toast.clone();
        let is_empty = self.empty && !self.loading;

        let crumbs = div()
            .h(px(48.))
            .flex_none()
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(13.))
            .child(div().text_color(look.muted).child("Files"))
            .child(div().text_color(look.faint).child("/"))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child(self.folder.clone()),
            );

        let st_share = state.clone();
        let st_upload = state.clone();
        let folder_head = div()
            .mt(px(22.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(render_blue_folder_mark(26.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(22.))
                    .line_height(px(28.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .truncate()
                    .child(self.folder.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .size(px(28.))
                            .rounded(px(7.))
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(look.hover))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path("icons/ellipsis.svg")
                                    .size(px(16.))
                                    .text_color(look.muted),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-share")))
                            .label("Share")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/users.svg"))
                            .on_click(move |_, _, cx| {
                                st_share.update(cx, |st, cx| {
                                    st.toast = Some("Link copied".into());
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-upload")))
                            .label("Upload files")
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/upload.svg"))
                            .on_click(move |_, _, cx| {
                                st_upload.update(cx, |st, cx| {
                                    st.toast = Some("Choose files to upload".into());
                                    cx.notify();
                                });
                            }),
                    ),
            );

        let files_body = if self.loading {
            div()
                .mt(px(20.))
                .flex()
                .flex_wrap()
                .gap(px(12.))
                .children(
                    [112., 92., 120., 76., 104.]
                        .into_iter()
                        .enumerate()
                        .map(|(i, w)| {
                            div()
                                .w(px(196.))
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(Skeleton::new().height(px(116.)).radius(px(10.)))
                                .child(Skeleton::new().width(px(w)).height(px(10.)))
                                .child(
                                    Skeleton::new()
                                        .width(px(if i % 2 == 1 { 96. } else { 120. }))
                                        .height(px(8.)),
                                )
                        }),
                )
                .into_any_element()
        } else if is_empty {
            div()
                .mt(px(20.))
                .py(px(48.))
                .child(
                    EmptyState::new("No files yet")
                        .icon(ButtonIcon::path("icons/folder-open.svg"))
                        .text("Start a chat to work with files here. The AI can read, edit and create them alongside you.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-work-in-folder"))).label("Work in folder")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/message-square.svg")),
                        ),
                )
                .into_any_element()
        } else {
            div()
                .mt(px(20.))
                .flex()
                .flex_wrap()
                .gap(px(12.))
                .children(Q3_FILES.iter().map(|f| {
                    let meta = SharedString::from(format!("{} · {}", f.kind.label(), f.edited));
                    render_file_preview_card(f.name, f.kind, meta, None, &look)
                }))
                .into_any_element()
        };

        let page = div()
            .w_full()
            .max_w(px(880.))
            .mx_auto()
            .px(px(28.))
            .pt(px(12.))
            .pb(px(36.))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child(
                        svg()
                            .path("icons/arrow-left.svg")
                            .size(px(14.))
                            .text_color(look.muted),
                    )
                    .child("Files"),
            )
            .child(folder_head)
            .child(files_body);

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active(self.folder)
            .no_header()
            .child(div().w_full().flex().flex_col().child(crumbs).child(page));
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
            FolderScreen::new("folder-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_folder_light_dark_and_empty(cx: &mut TestAppContext) {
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
