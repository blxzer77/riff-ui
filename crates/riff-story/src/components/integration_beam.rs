//! Integration Beam: story cells matching `stories/integration-beam.json` plus
//! live animated wide and stacked interactive demos.

use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_ui::integration_beam::{
    BeamCenter, BeamLogo, BeamTool, IntegrationBeam, IntegrationBeamPin,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["width", "left", "right", "center", "label"];
const TOOL_PROPS: &[&str] = &["name", "logo"];
const CENTER_PROPS: &[&str] = &["name", "logo"];

fn parse_logo(raw: &str) -> Result<BeamLogo, String> {
    match raw {
        "slack" => Ok(BeamLogo::Slack),
        "notion" => Ok(BeamLogo::Notion),
        "gmail" => Ok(BeamLogo::Gmail),
        "hubspot" => Ok(BeamLogo::HubSpot),
        "linear" => Ok(BeamLogo::Linear),
        "google-drive" => Ok(BeamLogo::GoogleDrive),
        "stripe" => Ok(BeamLogo::Stripe),
        "github" => Ok(BeamLogo::GitHub),
        "figma" => Ok(BeamLogo::Figma),
        "vercel" => Ok(BeamLogo::Vercel),
        "product-mark" => Ok(BeamLogo::ProductMark),
        other => Err(format!("unknown integration-beam logo {other:?}")),
    }
}

fn parse_tool(p: &Props) -> Result<BeamTool, String> {
    if let Some(unknown) = p.keys().find(|k| !TOOL_PROPS.contains(k)) {
        return Err(format!("unknown integration-beam tool prop {unknown:?}"));
    }
    let name = p.str("name").ok_or("tool.name must be a string")?;
    let logo_raw = p.str("logo").ok_or("tool.logo must be a string")?;
    Ok(BeamTool::new(name.to_owned(), parse_logo(logo_raw)?))
}

fn parse_center(p: &Props) -> Result<BeamCenter, String> {
    if let Some(unknown) = p.keys().find(|k| !CENTER_PROPS.contains(k)) {
        return Err(format!("unknown integration-beam center prop {unknown:?}"));
    }
    let name = p.str("name").ok_or("center.name must be a string")?;
    let mut center = BeamCenter::new(name.to_owned());
    if let Some(logo_raw) = p.str("logo") {
        center = center.logo(parse_logo(logo_raw)?);
    }
    Ok(center)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(600.0);
    let mut beam = IntegrationBeam::new(SharedString::from(format!("story-ibm-{id}")))
        .width(px(width))
        .pin(IntegrationBeamPin {
            freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
            ..Default::default()
        });

    if let Some(left) = props.objects("left") {
        let parsed = left.iter().map(parse_tool).collect::<Result<Vec<_>, _>>()?;
        beam = beam.left(parsed);
    }
    if let Some(right) = props.objects("right") {
        let parsed = right
            .iter()
            .map(parse_tool)
            .collect::<Result<Vec<_>, _>>()?;
        beam = beam.right(parsed);
    }
    if let Some(center) = props.object("center") {
        beam = beam.center(parse_center(&center)?);
    }
    if let Some(label) = props.str("label") {
        beam = beam.label(label.to_owned());
    }

    Ok(div().w(px(width)).child(beam).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(36.))
            .child(
                div()
                    .w(px(600.))
                    .child(IntegrationBeam::new("ibm-demo-wide").width(px(600.))),
            )
            .child(
                div()
                    .w(px(360.))
                    .child(IntegrationBeam::new("ibm-demo-narrow").width(px(360.))),
            )
    }
}

fn demo(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}
