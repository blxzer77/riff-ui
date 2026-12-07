use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement as _,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

use super::style::{logo_image, tool_image};
use super::{
    AgentLanes, AgentLanesPin, LaneAgent, LaneLogo, LaneTask, LaneTaskStatus, LaneToolIcon,
    agent_initials, compute_ticks, format_duration,
};

const FIXED_NOW: i64 = 1_800_000;
const SPAN_30M: u64 = 1_800_000;

#[test]
fn format_duration_and_initials_match_upstream_spec() {
    assert_eq!(format_duration(0), "0m");
    assert_eq!(format_duration(300_000), "5m");
    assert_eq!(format_duration(3_600_000), "1h");
    assert_eq!(format_duration(5_400_000), "1h 30m");
    assert_eq!(format_duration(86_400_000), "1d");
    assert_eq!(format_duration(93_600_000), "1d 2h");

    assert_eq!(agent_initials("Alex Rivera"), "AR");
    assert_eq!(agent_initials("Claude"), "C");
    assert_eq!(agent_initials("  qa-bot  9 "), "Q9");
}

#[test]
fn compute_ticks_picks_clean_intervals() {
    let t30 = compute_ticks(SPAN_30M);
    let labels30: Vec<&str> = t30.iter().map(|(_, s)| s.as_str()).collect();
    assert_eq!(labels30, vec!["−25m", "−20m", "−15m", "−10m", "−5m"]);

    let t2h = compute_ticks(7_200_000);
    let labels2h: Vec<&str> = t2h.iter().map(|(_, s)| s.as_str()).collect();
    assert_eq!(labels2h, vec!["−1h 30m", "−1h", "−30m"]);
}

#[test]
fn brand_and_tool_images_rasterize() {
    for logo in [LaneLogo::Claude, LaneLogo::OpenAi, LaneLogo::Gemini] {
        for dark in [false, true] {
            assert_eq!(logo_image(logo, dark).frame_count(), 1);
        }
    }
    for tool in [
        LaneToolIcon::Google,
        LaneToolIcon::Slack,
        LaneToolIcon::GitHub,
        LaneToolIcon::Notion,
        LaneToolIcon::Stripe,
    ] {
        for dark in [false, true] {
            assert_eq!(tool_image(tool, dark).frame_count(), 1);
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

fn sample_agents() -> Vec<LaneAgent> {
    vec![
        LaneAgent::new("a1", "Claude")
            .model("Sonnet 4.5")
            .avatar(LaneLogo::Claude),
        LaneAgent::new("a2", "Codex")
            .model("GPT-5")
            .avatar(LaneLogo::OpenAi),
    ]
}

fn sample_tasks() -> Vec<LaneTask> {
    vec![
        LaneTask::new(
            "t1",
            "a1",
            "Audit webhook routes",
            LaneTaskStatus::Done,
            240_000,
        )
        .end(900_000)
        .handoff_to("t2")
        .summary(["Checked 14 routes", "Flagged 2 legacy endpoints"]),
        LaneTask::new(
            "t2",
            "a2",
            "Rotate signing secret",
            LaneTaskStatus::Waiting,
            960_000,
        )
        .ask("Confirm deploying the dual-secret verifier to production.")
        .tools([LaneToolIcon::GitHub, LaneToolIcon::Slack]),
    ]
}

struct UncontrolledHost {
    opened: Rc<RefCell<Vec<String>>>,
}

impl Render for UncontrolledHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened.clone();
        div().p(px(16.)).child(
            AgentLanes::new("al-uncontrolled", sample_agents(), sample_tasks())
                .now_ms(FIXED_NOW)
                .span_ms(SPAN_30M)
                .w(px(720.))
                .on_open(move |t, _, _| opened.borrow_mut().push(t.id.to_string()))
                .pin(AgentLanesPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                }),
        )
    }
}

#[gpui_kit::test]
fn tooltip_open_escape_and_uncontrolled_approve_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let opened = Rc::new(RefCell::new(Vec::new()));
    let op = opened.clone();

    let (_view, vcx) = cx.add_window_view(move |_, _| UncontrolledHost { opened: op });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Click non-waiting block -> opens tooltip with Open link
    let done_b = vcx.update(|w, _| w.find_by_label("Audit webhook routes").bounds());
    vcx.simulate_click(done_b.center(), Modifiers::none());
    vcx.refresh().expect("tooltip open");

    let open_b = vcx.update(|w, _| w.find_by_label("Open").bounds());
    vcx.simulate_click(open_b.center(), Modifiers::none());
    vcx.refresh().expect("after open");
    assert_eq!(opened.borrow().as_slice(), &["t1".to_owned()]);

    // Escape closes tooltip
    press_key(vcx, "escape");

    // Click waiting block -> opens approval dialog -> Approve transitions waiting -> running
    let wait_b = vcx.update(|w, _| w.find_by_label("Rotate signing secret").bounds());
    vcx.simulate_click(wait_b.center(), Modifiers::none());
    vcx.refresh().expect("dialog open");

    let approve_b = vcx.update(|w, _| w.find_by_label("Approve").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve");

    // Re-clicking the now-running block shows tooltip (Open), not Approve dialog
    let running_b = vcx.update(|w, _| w.find_by_label("Rotate signing secret").bounds());
    vcx.simulate_click(running_b.center(), Modifiers::none());
    vcx.refresh().expect("now running tooltip");
    let open2_b = vcx.update(|w, _| w.find_by_label("Open").bounds());
    vcx.simulate_click(open2_b.center(), Modifiers::none());
    vcx.refresh().expect("after open t2");
    assert_eq!(
        opened.borrow().as_slice(),
        &["t1".to_owned(), "t2".to_owned()]
    );
}

#[gpui_kit::test]
fn uncontrolled_reject_transitions_waiting_to_failed(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let opened = Rc::new(RefCell::new(Vec::new()));
    let op = opened.clone();

    let (_view, vcx) = cx.add_window_view(move |_, _| UncontrolledHost { opened: op });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    let wait_b = vcx.update(|w, _| w.find_by_label("Rotate signing secret").bounds());
    vcx.simulate_click(wait_b.center(), Modifiers::none());
    vcx.refresh().expect("dialog open");

    let rej_b = vcx.update(|w, _| w.find_by_label("Reject").bounds());
    vcx.simulate_click(rej_b.center(), Modifiers::none());
    vcx.refresh().expect("after reject");

    // Re-clicking the now-failed block opens tooltip with Open link
    let failed_b = vcx.update(|w, _| w.find_by_label("Rotate signing secret").bounds());
    vcx.simulate_click(failed_b.center(), Modifiers::none());
    vcx.refresh().expect("failed tooltip");
    let open_b = vcx.update(|w, _| w.find_by_label("Open").bounds());
    vcx.simulate_click(open_b.center(), Modifiers::none());
    vcx.refresh().expect("after open failed");
    assert_eq!(opened.borrow().as_slice(), &["t2".to_owned()]);
}

struct ControlledHost {
    events: Rc<RefCell<Vec<(&'static str, String)>>>,
}

impl Render for ControlledHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let ev_a = self.events.clone();
        let ev_r = self.events.clone();
        div().p(px(16.)).child(
            AgentLanes::new("al-controlled", sample_agents(), sample_tasks())
                .now_ms(FIXED_NOW)
                .span_ms(SPAN_30M)
                .w(px(720.))
                .on_approve(move |t, _, _| ev_a.borrow_mut().push(("approve", t.id.to_string())))
                .on_reject(move |t, _, _| ev_r.borrow_mut().push(("reject", t.id.to_string())))
                .pin(AgentLanesPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                }),
        )
    }
}

#[gpui_kit::test]
fn controlled_approve_and_reject_callbacks_fire(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let ev = events.clone();

    let (_view, vcx) = cx.add_window_view(move |_, _| ControlledHost { events: ev });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    let wait_b = vcx.update(|w, _| w.find_by_label("Rotate signing secret").bounds());
    vcx.simulate_click(wait_b.center(), Modifiers::none());
    vcx.refresh().expect("dialog 1");
    let app_b = vcx.update(|w, _| w.find_by_label("Approve").bounds());
    vcx.simulate_click(app_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve cb");

    let wait_b2 = vcx.update(|w, _| w.find_by_label("Rotate signing secret").bounds());
    vcx.simulate_click(wait_b2.center(), Modifiers::none());
    vcx.refresh().expect("dialog 2");
    let rej_b = vcx.update(|w, _| w.find_by_label("Reject").bounds());
    vcx.simulate_click(rej_b.center(), Modifiers::none());
    vcx.refresh().expect("after reject cb");

    assert_eq!(
        events.borrow().as_slice(),
        &[("approve", "t2".to_owned()), ("reject", "t2".to_owned())]
    );
}
