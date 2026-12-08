use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px};

use crate::theme::{ThemeMode, set_mode};

use super::style::{format_cost, format_duration, format_tokens};
use super::{RunInspector, RunSpan, RunSpanStatus};

fn sample_run() -> RunSpan {
    RunSpan::agent("main", "Orchestrator")
        .model("Opus 5.5")
        .task("Launch the new pricing page by Friday")
        .status(RunSpanStatus::Running)
        .timing(0, None)
        .children(vec![
            RunSpan::llm("plan", "Plan the launch")
                .model("Opus 5.5")
                .status(RunSpanStatus::Done)
                .timing(200, Some(7100))
                .tokens(6200, 900)
                .cost(0.03),
            RunSpan::agent("coder", "Coder")
                .model("GPT-6 Sol")
                .task("Build the page and wire up checkout")
                .status(RunSpanStatus::Running)
                .timing(7400, None)
                .children(vec![
                    RunSpan::tool("tests", "Run checkout tests")
                        .tool_name("run_tests")
                        .timing(9000, Some(17400))
                        .args("command: \"pnpm test checkout\"")
                        .error("2 of 14 checkout tests fail"),
                ]),
        ])
}

struct Host {
    width: f32,
    selected: Option<&'static str>,
    call: Option<&'static str>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        RunInspector::new("rin-test", sample_run())
            .now_ms(22_000)
            .selected(self.selected)
            .call(self.call)
            .width(px(self.width))
    }
}

#[test]
fn formatters_match_upstream_rules() {
    assert_eq!(format_cost(0.0), "$0");
    assert_eq!(format_cost(0.004), "$0.004");
    assert_eq!(format_cost(0.35), "$0.35");
    assert_eq!(format_duration(6_900), "6.9s");
    assert_eq!(format_duration(24_000), "24s");
    assert_eq!(format_duration(95_000), "1m 35s");
    assert_eq!(format_tokens(450), "450");
    assert_eq!(format_tokens(6_200), "6.2k");
    assert_eq!(format_tokens(24_600), "25k");
    assert_eq!(format_tokens(69_600), "70k");
}

#[gpui_kit::test]
fn renders_run_inspector_light_and_dark(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| set_mode(mode, cx));
        for (width, selected, call) in [
            (1020., None, None),
            (1020., Some("coder"), Some("tests")),
            (540., None, None),
        ] {
            let (_view, vcx) = cx.add_window_view(|_, _| Host {
                width,
                selected,
                call,
            });
            vcx.run_until_parked();
        }
    }
}
