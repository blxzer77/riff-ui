use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px};
use riff_ui::theme::{ThemeMode, set_mode};

use super::{
    AppShell, ArtifactKind, CellFormat, ShellLayout, ShellUser, WorkAreaOptions, demo_artifacts,
    evaluate_sheet_cell,
};

struct Host {
    layout: ShellLayout,
    collapsed: bool,
    panel_open: bool,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        AppShell::new("test-shell")
            .layout(self.layout)
            .collapsed(self.collapsed)
            .default_panel_open(self.panel_open)
            .work_area(WorkAreaOptions::demo())
            .width(px(1180.))
            .height(px(740.))
    }
}

#[test]
fn evaluates_demo_budget_sheet_formulas() {
    let artifacts = demo_artifacts();
    let budget = artifacts.get("q3-launch-budget.csv").expect("budget csv");
    let ArtifactKind::Table(table) = &budget.kind else {
        panic!("expected table artifact");
    };
    assert_eq!(evaluate_sheet_cell(table, 1, 3), "$7,200");
    assert_eq!(evaluate_sheet_cell(table, 2, 3), "$4,800");
    assert_eq!(evaluate_sheet_cell(table, 3, 3), "$1,200");
    assert_eq!(evaluate_sheet_cell(table, 4, 3), "$2,500");
    assert_eq!(evaluate_sheet_cell(table, 5, 1), "4,800");
    assert_eq!(evaluate_sheet_cell(table, 5, 3), "$15,700");
    assert_eq!(
        table.styles.get(&(5, 3)).map(|s| s.format),
        Some(CellFormat::Currency)
    );
}

#[test]
fn user_initials_extract_two_letters() {
    assert_eq!(ShellUser::new("Alex Morgan").initials(), "AM");
    assert_eq!(ShellUser::new("Northwind").initials(), "N");
    assert_eq!(ShellUser::new("").initials(), "?");
}

#[gpui_kit::test]
fn renders_inset_and_flat_in_light_and_dark(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| set_mode(mode, cx));
        for (layout, collapsed, panel_open) in [
            (ShellLayout::Inset, false, true),
            (ShellLayout::Inset, true, false),
            (ShellLayout::Flat, false, true),
        ] {
            let (_view, vcx) = cx.add_window_view(|_, _| Host {
                layout,
                collapsed,
                panel_open,
            });
            vcx.run_until_parked();
        }
    }
}
