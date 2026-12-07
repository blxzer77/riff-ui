use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::style::{halo_image, lines_image, sample_choreography};
use super::*;

#[test]
fn tool_ids_and_cached_layers_are_valid() {
    for tool in AgentTool::ALL {
        assert_eq!(AgentTool::from_id(tool.id()), Some(tool));
    }
    assert_eq!(AgentTool::from_id("unknown"), None);

    assert_eq!(halo_image(false).size(0).width.0, 300);
    assert_eq!(halo_image(true).size(0).height.0, 200);
    assert_eq!(lines_image(false).size(0).width.0, 1200);
    assert_eq!(lines_image(true).size(0).height.0, 800);
}

#[test]
fn choreography_covers_typing_send_team_and_settled() {
    let prompt_len = 40usize;
    let typing = sample_choreography(prompt_len, 220.0, false);
    assert_eq!(typing.phase, AgentTeamPhase::Typing);
    assert_eq!(typing.typed_chars, 10);
    assert_eq!(typing.halo_opacity, 0.0);
    assert_eq!(typing.agent_opacities[0], 0.0);

    let sent = sample_choreography(prompt_len, 40.0 * 22.0 + 210.0, false);
    assert_eq!(sent.phase, AgentTeamPhase::Sent);
    assert_eq!(sent.typed_chars, prompt_len);
    assert!(sent.halo_opacity > 0.1 && sent.halo_opacity < 0.99);

    let settled = sample_choreography(prompt_len, 0.0, true);
    assert_eq!(settled.phase, AgentTeamPhase::Team);
    assert_eq!(settled.typed_chars, prompt_len);
    assert!(settled.show_caret);
    assert_eq!(settled.halo_opacity, 1.0);
    assert_eq!(settled.lines_opacity, 1.0);
    assert_eq!(settled.agent_opacities, [1.0; 3]);
    assert_eq!(settled.dot_scales, [1.0; 3]);
}

#[gpui_kit::test]
fn renders_settled_and_typing_states_with_all_tools(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host {
        pin: AgentTeamPin,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let members = [
                AgentTeamMember::new("Lead Researcher")
                    .tools([AgentTool::LinkedIn, AgentTool::HubSpot]),
                AgentTeamMember::new("Outbound SDR")
                    .tools([AgentTool::Gmail, AgentTool::Salesforce]),
                AgentTeamMember::new("Deal Closer").tools([AgentTool::Slack]),
            ];
            div().p_4().child(
                AgentTeam::new("at-test", members)
                    .width(px(480.))
                    .pin(self.pin.clone()),
            )
        }
    }

    let (view, vcx) = cx.add_window_view(|_, _| Host {
        pin: AgentTeamPin {
            freeze: Some(Duration::ZERO),
            settled: Some(true),
        },
    });
    vcx.refresh().expect("draw settled");

    let expected = "Prompt \"Build a team to work my inbound pipeline\" fans out into three agents: Lead Researcher, Outbound SDR, and Deal Closer";
    let bounds = vcx.update(|w, _| w.find_by_label(expected).bounds());
    assert!((bounds.size.width.as_f32() - 480.0).abs() < 1.0);
    assert!((bounds.size.height.as_f32() - 320.0).abs() < 1.0);

    view.update(vcx, |this, cx| {
        this.pin = AgentTeamPin {
            freeze: Some(Duration::from_millis(300)),
            settled: Some(false),
        };
        cx.notify();
    });
    vcx.refresh().expect("draw typing");
}
