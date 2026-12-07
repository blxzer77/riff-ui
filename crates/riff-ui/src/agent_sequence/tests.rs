use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement as _,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

use super::style::logo_image;
use super::{
    AgentSequence, AgentSequencePin, SeqLogo, SeqMessage, SeqParticipant, SeqParticipantKind,
    compute_layout, format_duration, format_time, pixel_mark,
};

fn sample_participants() -> Vec<SeqParticipant> {
    vec![
        SeqParticipant::new("you", "You").person(),
        SeqParticipant::new("lead", "Lead")
            .agent()
            .model("claude-opus-4")
            .description("Coordinates planning and final review."),
        SeqParticipant::new("coder", "Coder")
            .agent()
            .model("claude-sonnet-4"),
        SeqParticipant::new("github", "GitHub")
            .tool()
            .logo(SeqLogo::GitHub),
    ]
}

fn sample_messages() -> Vec<SeqMessage> {
    vec![
        SeqMessage::new("m1", "you", "lead", "Migrate webhooks").at(0),
        SeqMessage::new("m2", "lead", "lead", "Outline plan").at(1_200),
        SeqMessage::new("m3", "lead", "coder", "Patch middleware")
            .frame("retry")
            .at(3_000),
        SeqMessage::new("m4", "coder", "lead", "Signature test failed")
            .reply()
            .reply_to("m3")
            .failed()
            .frame("retry")
            .detail("Expected v2 signature")
            .at(9_500),
        SeqMessage::new("m5", "lead", "github", "Open PR #214").at(12_000),
        SeqMessage::new("m6", "lead", "you", "Ready to merge")
            .reply()
            .reply_to("m1")
            .at(16_400),
    ]
}

#[test]
fn format_time_and_duration_match_spec() {
    assert_eq!(format_time(0), "0:00");
    assert_eq!(format_time(16_400), "0:16");
    assert_eq!(format_time(125_000), "2:05");
    assert_eq!(format_time(3_661_000), "1:01:01");

    assert_eq!(format_duration(420), "420ms");
    assert_eq!(format_duration(2_000), "2s");
    assert_eq!(format_duration(6_500), "6.5s");
    assert_eq!(format_duration(125_000), "2m 05s");
}

#[test]
fn pixel_mark_person_all_lit_and_agent_symmetric() {
    assert_eq!(pixel_mark("you", SeqParticipantKind::Person), [true; 9]);
    for id in ["lead", "coder", "researcher", ""] {
        let g1 = pixel_mark(id, SeqParticipantKind::Agent);
        let g2 = pixel_mark(id, SeqParticipantKind::Agent);
        assert_eq!(g1, g2);
        assert!(g1.iter().filter(|&&b| b).count() >= 5);
        for row in 0..3 {
            assert_eq!(g1[row * 3], g1[row * 3 + 2]);
        }
    }
}

#[test]
fn layout_filters_unknown_groups_frames_and_builds_busy_bars() {
    let parts = sample_participants();
    let mut msgs = sample_messages();
    msgs.push(SeqMessage::new("ghost", "lead", "missing", "Ignored"));

    let layout = compute_layout(&parts, &msgs);
    assert_eq!(layout.rows.len(), 6);
    assert_eq!(layout.frames.len(), 1);
    assert_eq!(layout.frames[0].label.as_ref(), "retry");

    // m1 (closed by m6), m3 (closed by m4), m5 (open) => 3 busy bars (self-call m2 excluded)
    assert_eq!(layout.busy_bars.len(), 3);
    assert!(!layout.busy_bars[0].open);
    assert_eq!(layout.busy_bars[0].duration_ms, Some(16_400));
    assert!(!layout.busy_bars[1].open);
    assert_eq!(layout.busy_bars[1].duration_ms, Some(6_500));
    assert!(layout.busy_bars[2].open);
}

#[test]
fn logo_images_rasterize_cleanly() {
    for logo in [SeqLogo::GitHub, SeqLogo::Vercel] {
        for dark in [false, true] {
            let img = logo_image(&logo, dark);
            assert_eq!(img.frame_count(), 1);
        }
    }
}

fn press_key(vcx: &mut VisualTestContext, key: &str) {
    let ks = vcx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    vcx.simulate_event(KeyDownEvent {
        keystroke: ks.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    vcx.simulate_event(KeyUpEvent { keystroke: ks });
    vcx.refresh().expect("redraw after key");
}

struct Host {
    running: bool,
    empty: bool,
    width: f32,
    selected_log: Rc<RefCell<Vec<Option<String>>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = self.selected_log.clone();
        let msgs = if self.empty {
            Vec::new()
        } else {
            sample_messages()
        };

        div().p(px(16.)).child(
            AgentSequence::new("asq-test", sample_participants(), msgs)
                .title("Ship webhook migration")
                .running(self.running)
                .w(px(self.width))
                .pin(AgentSequencePin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                })
                .on_select(move |msg, _, _| {
                    log.borrow_mut().push(msg.map(|m| m.id.to_string()));
                }),
        )
    }
}

#[gpui_kit::test]
fn clicking_participant_and_message_opens_cards_and_keyboard_navigates(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let selected_log = Rc::new(RefCell::new(Vec::new()));
    let log = selected_log.clone();

    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        running: false,
        empty: false,
        width: 720.0,
        selected_log: log,
    });
    vcx.refresh().expect("initial draw");

    // Click participant "Lead" -> opens participant popover card
    let lead_b = vcx.update(|w, _| w.find_by_label("Lead").bounds());
    vcx.simulate_click(lead_b.center(), Modifiers::none());
    vcx.refresh().expect("after participant click");
    let _ = vcx.update(|w, _| w.find_by_label("Participant card: Lead").bounds());

    // Close card via close button
    let close_b = vcx.update(|w, _| w.find_by_label("Close card").bounds());
    vcx.simulate_click(close_b.center(), Modifiers::none());
    vcx.refresh().expect("after close");

    // Click message m3 -> fires on_select("m3") and opens message card
    let msg_b = vcx.update(|w, _| w.find_by_label("Patch middleware: Lead to Coder").bounds());
    vcx.simulate_click(msg_b.center(), Modifiers::none());
    vcx.refresh().expect("after msg click");
    assert_eq!(
        selected_log.borrow().last().cloned(),
        Some(Some("m3".into()))
    );
    let _ = vcx.update(|w, _| w.find_by_label("Message card: Patch middleware").bounds());

    // Escape closes card -> fires on_select(None)
    press_key(vcx, "escape");
    assert_eq!(selected_log.borrow().last().cloned(), Some(None));

    // Keyboard Home -> Enter opens m1 card
    press_key(vcx, "home");
    press_key(vcx, "enter");
    assert_eq!(
        selected_log.borrow().last().cloned(),
        Some(Some("m1".into()))
    );
    let _ = vcx.update(|w, _| w.find_by_label("Message card: Migrate webhooks").bounds());

    // End -> Enter opens m6 card
    press_key(vcx, "end");
    press_key(vcx, "enter");
    assert_eq!(
        selected_log.borrow().last().cloned(),
        Some(Some("m6".into()))
    );
}

#[gpui_kit::test]
fn live_narrow_and_empty_states_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (_, vcx_live) = cx.add_window_view(|_, _| Host {
        running: true,
        empty: false,
        width: 440.0,
        selected_log: Rc::new(RefCell::new(Vec::new())),
    });
    vcx_live.refresh().expect("live narrow draws");

    let (_, vcx_empty) = cx.add_window_view(|_, _| Host {
        running: false,
        empty: true,
        width: 560.0,
        selected_log: Rc::new(RefCell::new(Vec::new())),
    });
    vcx_empty.refresh().expect("empty draws");
}
