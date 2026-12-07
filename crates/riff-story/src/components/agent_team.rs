//! Agent Team: story cells + live animated demo.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gpui_kit::*;
use riff_ui::agent_team::{AgentTeam, AgentTeamMember, AgentTeamPin, AgentTool};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["width", "prompt", "members", "label"];
const MEMBER_PROPS: &[&str] = &["role", "tools"];
const SAMPLE_PHOTO_BYTES: &[u8] = include_bytes!("../../assets/sample-avatar.png");

fn sample_photo() -> ImageSource {
    static RENDER: OnceLock<Arc<RenderImage>> = OnceLock::new();
    ImageSource::Custom(Arc::new(|_, cx| {
        if let Some(cached) = RENDER.get() {
            return Some(Ok(cached.clone()));
        }
        let img = Image::from_bytes(ImageFormat::Png, SAMPLE_PHOTO_BYTES.to_vec());
        match img.to_image_data(cx.svg_renderer()) {
            Ok(data) => {
                let data = RENDER.get_or_init(|| data).clone();
                Some(Ok(data))
            }
            Err(err) => Some(Err(err.into())),
        }
    }))
}

fn default_members() -> [AgentTeamMember; 3] {
    [
        AgentTeamMember::new("Lead Researcher")
            .avatar(sample_photo())
            .tools([AgentTool::LinkedIn, AgentTool::HubSpot]),
        AgentTeamMember::new("Outbound SDR")
            .avatar(sample_photo())
            .tools([AgentTool::Gmail, AgentTool::Salesforce]),
        AgentTeamMember::new("Deal Closer")
            .avatar(sample_photo())
            .tools([AgentTool::Slack, AgentTool::HubSpot]),
    ]
}

fn parse_members(props: &Props) -> Result<[AgentTeamMember; 3], String> {
    let Some(items) = props.objects("members") else {
        return Ok(default_members());
    };
    if items.len() != 3 {
        return Err(format!("expected 3 members, got {}", items.len()));
    }
    let mut out = Vec::with_capacity(3);
    for item in items {
        if let Some(unknown) = item.keys().find(|k| !MEMBER_PROPS.contains(k)) {
            return Err(format!("unknown member prop {unknown:?}"));
        }
        let role = item
            .str("role")
            .ok_or_else(|| "member missing role".to_owned())?;
        let mut tools = Vec::new();
        if let Some(raw_tools) = item.strings("tools") {
            for t in raw_tools {
                let parsed =
                    AgentTool::from_id(t).ok_or_else(|| format!("unknown agent tool {t:?}"))?;
                tools.push(parsed);
            }
        }
        out.push(
            AgentTeamMember::new(role.to_owned())
                .avatar(sample_photo())
                .tools(tools),
        );
    }
    out.try_into()
        .map_err(|_| "expected exactly 3 members".to_owned())
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let width = props.f32("width").unwrap_or(480.0);
    let members = parse_members(props)?;

    let mut el = AgentTeam::new(cid, members).width(px(width));
    if let Some(prompt) = props.str("prompt") {
        el = el.prompt(prompt.to_owned());
    }
    if let Some(label) = props.str("label") {
        el = el.label(label.to_owned());
    }
    if let Some(freeze) = pin.freeze {
        el = el.pin(AgentTeamPin {
            freeze: Some(freeze),
            settled: (freeze == Duration::ZERO).then_some(true),
        });
    }
    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(560.))
            .child(AgentTeam::new("at-demo", default_members()).width(px(560.)))
    }
}
