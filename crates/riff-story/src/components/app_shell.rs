use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_templates::app_shell::{
    AppShell, ShellLayout, WorkAreaOptions, WorkAreaTab, demo_artifacts, demo_sources,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    props.only(&[
        "width",
        "height",
        "active",
        "workspace",
        "workArea",
        "defaultPanelOpen",
        "sideCards",
    ])?;

    let width = props.f32("width").unwrap_or(1180.);
    let height = props.f32("height").unwrap_or(740.);
    let active = props.str("active").unwrap_or("New chat");
    let workspace = props.str("workspace").unwrap_or("Acme");
    let panel_open = props.bool_or("defaultPanelOpen", true);
    let side_cards = props.bool_or("sideCards", true);

    let work_area = match props.str("workArea").unwrap_or("demo") {
        "demo" => WorkAreaOptions::demo(),
        "budget" => WorkAreaOptions::with_tabs(vec![
            WorkAreaTab::new("budget", "q3-launch-budget.csv")
                .artifact("q3-launch-budget.csv")
                .from_source("sheets.google.com"),
        ])
        .artifacts(demo_artifacts())
        .sources(demo_sources()),
        other => return Err(format!("unknown workArea {other:?}")),
    };

    Ok(
        AppShell::new(gpui_kit::SharedString::from(format!("app-shell-{id}")))
            .layout(ShellLayout::Inset)
            .active(active.to_owned())
            .workspace(workspace.to_owned())
            .default_panel_open(panel_open)
            .side_cards(side_cards)
            .work_area(work_area)
            .width(px(width))
            .height(px(height))
            .into_any_element(),
    )
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(
            AppShell::new("app-shell-demo")
                .layout(ShellLayout::Inset)
                .active("New chat")
                .workspace("Acme")
                .work_area(WorkAreaOptions::demo()),
        )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}
