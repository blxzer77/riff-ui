use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::run_inspector::{RunInspector, RunSpan, RunSpanStatus};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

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
                .cost(0.03)
                .result("Split into 3 streams: research, copy, checkout"),
            RunSpan::agent("researcher", "Researcher")
                .model("Sonnet 5.5")
                .task("Compare five competitors' tiers")
                .status(RunSpanStatus::Done)
                .timing(7400, Some(28000))
                .children(vec![
                    RunSpan::tool("search", "Fetch pricing pages")
                        .tool_name("web.fetch")
                        .status(RunSpanStatus::Done)
                        .timing(7800, Some(15200))
                        .args("urls: 5")
                        .result("5 pricing pages parsed"),
                    RunSpan::llm("synth", "Synthesize tiers")
                        .model("Sonnet 5.5")
                        .status(RunSpanStatus::Done)
                        .timing(15600, Some(27400))
                        .tokens(8400, 1900)
                        .cost(0.06)
                        .result("Free / Pro ($8) / Team ($12)"),
                ]),
            RunSpan::agent("writer", "Writer")
                .model("Sonnet 5.5")
                .task("Write copy for the three plans")
                .status(RunSpanStatus::Done)
                .timing(10000, Some(36000))
                .children(vec![
                    RunSpan::llm("draft", "Draft plan copy")
                        .model("Sonnet 5.5")
                        .status(RunSpanStatus::Done)
                        .timing(11000, Some(29500))
                        .tokens(9800, 4100)
                        .cost(0.091)
                        .result(
                            "Free: Start for free · Pro: For growing teams · Team: Everything, together",
                        ),
                    RunSpan::tool("save", "Save draft")
                        .tool_name("notion.update_page")
                        .status(RunSpanStatus::Done)
                        .timing(30000, Some(35400))
                        .args("page: \"Launch / Pricing copy v1\"")
                        .result("Page updated – 3 sections"),
                ]),
            RunSpan::agent("coder", "Coder")
                .model("GPT-6 Sol")
                .task("Build the page and wire up checkout")
                .status(RunSpanStatus::Running)
                .timing(14000, None)
                .children(vec![
                    RunSpan::llm("code", "Write pricing page")
                        .model("GPT-6 Sol")
                        .status(RunSpanStatus::Done)
                        .timing(15000, Some(31000))
                        .tokens(18400, 6200)
                        .cost(0.162)
                        .result("pricing/page.tsx, PlanCard.tsx – 412 lines"),
                    RunSpan::tool("tests", "Run checkout tests")
                        .tool_name("run_tests")
                        .timing(32000, Some(41000))
                        .args("command: \"pnpm test checkout\"")
                        .error(
                            "2 of 14 checkout tests fail – coupon codes aren't applied to seat prices",
                        ),
                    RunSpan::llm("fix", "Fix coupon handling")
                        .model("GPT-6 Sol")
                        .status(RunSpanStatus::Running)
                        .timing(42000, None)
                        .tokens(12600, 1100)
                        .cost(0.054),
                ]),
        ])
}

fn sample_supervisor() -> RunSpan {
    RunSpan::agent("inspector", "Inspector")
        .model("Haiku 5.5")
        .task("Watches cost, errors and what reaches main")
        .status(RunSpanStatus::Running)
        .timing(600, None)
        .children(vec![
            RunSpan::tool("budget", "Check budget")
                .tool_name("budget.check")
                .status(RunSpanStatus::Done)
                .timing(2000, Some(6500))
                .result("Within budget – 6% used"),
            RunSpan::llm("review", "Review failed tests")
                .model("Haiku 5.5")
                .status(RunSpanStatus::Done)
                .timing(41500, Some(45500))
                .tokens(4200, 310)
                .cost(0.004)
                .result("Retry allowed – only touches checkout/coupon.ts"),
        ])
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    props.only(&["width", "selected", "call", "supervisor"])?;
    let width = props.f32("width").unwrap_or(1020.);
    let mut ri = RunInspector::new(
        gpui_kit::SharedString::from(format!("run-inspector-{id}")),
        sample_run(),
    )
    .now_ms(48_000)
    .width(px(width));
    if props.bool("supervisor") {
        ri = ri.supervisor(sample_supervisor());
    }
    if let Some(sel) = props.str("selected") {
        ri = ri.selected(Some(sel.to_owned()));
    }
    if let Some(call) = props.str("call") {
        ri = ri.call(Some(call.to_owned()));
    }
    if let Some(at) = pin.freeze {
        ri = ri.freeze_motion_at(at);
    }
    Ok(ri.into_any_element())
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p_6().child(
            RunInspector::new("run-inspector-demo", sample_run())
                .supervisor(sample_supervisor())
                .now_ms(48_000)
                .width(px(1020.)),
        )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}
