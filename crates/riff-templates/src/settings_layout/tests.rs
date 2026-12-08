use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px};
use riff_ui::theme::{ThemeMode, set_mode};

use crate::app_shell::{ShellLayout, ShellUser};

use super::{
    SettingsCard, SettingsDangerButton, SettingsIconTile, SettingsPage, SettingsRow,
    SettingsSectionHead, settings_shell, settings_sidebar_groups,
};

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        settings_shell(
            "s-test",
            "General",
            "Acme",
            ShellUser::default(),
            ShellLayout::Inset,
        )
        .width(px(1100.))
        .height(px(720.))
        .child(
            SettingsPage::new("General")
                .subtitle("Set up the basics of your workspace.")
                .child(
                    SettingsCard::first()
                        .row(
                            SettingsRow::new("Workspace icon")
                                .note("Square, PNG or JPEG, up to 512 KB")
                                .control(SettingsIconTile::new("A")),
                        )
                        .row(
                            SettingsRow::new("Delete workspace")
                                .note("Permanently remove everything.")
                                .control(SettingsDangerButton::new("del", "Delete workspace")),
                        ),
                )
                .child(
                    SettingsSectionHead::new("Danger zone")
                        .description("Irreversible workspace actions."),
                ),
        )
    }
}

#[test]
fn settings_sidebar_has_personal_and_workspace_groups() {
    let groups = settings_sidebar_groups();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].label.as_ref(), "Personal");
    assert_eq!(groups[0].items.len(), 4);
    assert_eq!(groups[1].label.as_ref(), "Workspace");
    assert_eq!(groups[1].items.len(), 5);
}

#[gpui_kit::test]
fn renders_settings_layout_light_and_dark(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| set_mode(mode, cx));
        let (_view, vcx) = cx.add_window_view(|_, _| Host);
        vcx.run_until_parked();
    }
}
