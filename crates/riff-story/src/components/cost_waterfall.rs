//! Cost Waterfall: story cells + interactive demo.

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_ui::cost_waterfall::{
    CostWaterfall, CostWaterfallPin, StepKind, StepStatus, WaterfallMode, WaterfallStep,
    default_steps,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "title",
    "task",
    "steps",
    "status",
    "defaultMode",
    "defaultOpenId",
    "defaultCollapsed",
    "width",
];

fn parse_step(raw: &Props) -> Result<WaterfallStep, String> {
    let id = raw
        .str("id")
        .ok_or_else(|| "step missing string 'id'".to_owned())?;
    let label = raw
        .str("label")
        .ok_or_else(|| "step missing string 'label'".to_owned())?;
    let kind_s = raw.str("kind").unwrap_or("llm");
    let kind =
        StepKind::from_name(kind_s).ok_or_else(|| format!("unknown step kind {kind_s:?}"))?;

    let mut step = WaterfallStep::new(id, label, kind)
        .cost(raw.f32("cost").unwrap_or(0.0) as f64)
        .tokens(
            raw.i64("tokensIn").unwrap_or(0).max(0) as u64,
            raw.i64("tokensOut").unwrap_or(0).max(0) as u64,
        )
        .duration_ms(raw.i64("durationMs").unwrap_or(0).max(0) as u64);

    if let Some(model) = raw.str("model") {
        step = step.model(model);
    }
    if let Some(st_s) = raw.str("status") {
        let st =
            StepStatus::from_name(st_s).ok_or_else(|| format!("unknown step status {st_s:?}"))?;
        step = step.status(st);
    }
    if let Some(inp) = raw.str("input") {
        step = step.input(inp);
    }
    if let Some(out) = raw.str("output") {
        step = step.output(out);
    }
    if let Some(err) = raw.str("error") {
        step = step.error(err);
    }
    if let Some(children) = raw.objects("children") {
        let mut parsed = Vec::with_capacity(children.len());
        for child in &children {
            parsed.push(parse_step(child)?);
        }
        step = step.children(parsed);
    }
    Ok(step)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown cost-waterfall prop {unknown:?}"));
    }
    let width = props.f32("width").unwrap_or(820.0);
    let steps = match props.objects("steps") {
        Some(list) => {
            let mut out = Vec::with_capacity(list.len());
            for item in &list {
                out.push(parse_step(item)?);
            }
            out
        }
        None => default_steps(),
    };

    let mut cwf =
        CostWaterfall::new(SharedString::from(format!("story-{id}")), steps).width(px(width));
    if let Some(title) = props.str("title") {
        cwf = cwf.title(title);
    }
    if let Some(task) = props.str("task") {
        cwf = cwf.task(task);
    }
    if let Some(st_s) = props.str("status") {
        let st = StepStatus::from_name(st_s).ok_or_else(|| format!("unknown status {st_s:?}"))?;
        cwf = cwf.status(st);
    }
    if let Some(mode_s) = props.str("defaultMode") {
        let mode = WaterfallMode::from_name(mode_s)
            .ok_or_else(|| format!("unknown defaultMode {mode_s:?}"))?;
        cwf = cwf.default_mode(mode);
    }
    if let Some(open_id) = props.str("defaultOpenId") {
        cwf = cwf.default_open_id(open_id);
    }
    if let Some(collapsed) = props.strings("defaultCollapsed") {
        cwf = cwf.default_collapsed(collapsed);
    }
    if let Some(freeze) = pin.freeze {
        cwf = cwf.pin(CostWaterfallPin {
            freeze: Some(freeze),
        });
    }

    Ok(div().w(px(width)).child(cwf).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

struct CostWaterfallDemo {
    mode: WaterfallMode,
    open_step: Option<SharedString>,
}

impl Render for CostWaterfallDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let ent_mode = cx.entity().downgrade();
        let ent_open = cx.entity().downgrade();

        div()
            .w(px(820.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                CostWaterfall::new("cwf-demo", default_steps())
                    .task("Refactor checkout tax fallback")
                    .width(px(820.))
                    .max_height(px(360.))
                    .on_mode_change(move |mode, _, cx| {
                        let _ = ent_mode.update(cx, |this, cx| {
                            this.mode = mode;
                            cx.notify();
                        });
                    })
                    .on_open_change(move |open_id, _, cx| {
                        let _ = ent_open.update(cx, |this, cx| {
                            this.open_step = open_id;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(format!(
                        "Mode: {:?} · Open step: {}",
                        self.mode,
                        self.open_step.as_deref().unwrap_or("none")
                    )),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| CostWaterfallDemo {
        mode: WaterfallMode::Cost,
        open_step: None,
    })
    .into()
}
