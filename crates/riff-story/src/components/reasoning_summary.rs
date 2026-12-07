use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::reasoning_summary::{
    ReasonAgent, ReasonEffort, ReasonModel, ReasonSource, ReasonStep, ReasonTokens,
    ReasoningSummary, ReasoningSummaryPin,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "steps",
    "models",
    "sources",
    "source_count",
    "running",
    "estimate",
    "default_open",
    "agent",
];

fn parse_effort(s: &str) -> Result<ReasonEffort, String> {
    match s {
        "low" => Ok(ReasonEffort::Low),
        "medium" => Ok(ReasonEffort::Medium),
        "high" => Ok(ReasonEffort::High),
        "max" => Ok(ReasonEffort::Max),
        other => Err(format!("unknown effort {other:?}")),
    }
}

fn parse_step(p: &Props) -> Result<ReasonStep, String> {
    const KEYS: &[&str] = &["id", "kind", "label", "model", "ms", "running"];
    if let Some(unknown) = p.keys().find(|k| !KEYS.contains(k)) {
        return Err(format!("unknown step prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("step.id must be a string")?;
    let kind = p.str("kind").ok_or("step.kind must be a string")?;
    let label = p.str("label").ok_or("step.label must be a string")?;
    let mut st = ReasonStep::new(id.to_owned(), kind.to_owned(), label.to_owned());
    if let Some(m) = p.str("model") {
        st = st.model(m.to_owned());
    }
    if let Some(ms) = p.i64("ms") {
        st = st.ms(ms.max(0) as u64);
    }
    if p.bool("running") {
        st = st.running(true);
    }
    Ok(st)
}

fn parse_model(p: &Props) -> Result<ReasonModel, String> {
    const KEYS: &[&str] = &[
        "id", "name", "logo", "effort", "role", "provider", "tokens", "cost", "note",
    ];
    if let Some(unknown) = p.keys().find(|k| !KEYS.contains(k)) {
        return Err(format!("unknown model prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("model.id must be a string")?;
    let name = p.str("name").ok_or("model.name must be a string")?;
    let role = p.str("role").ok_or("model.role must be a string")?;
    let mut m = ReasonModel::new(id.to_owned(), name.to_owned(), role.to_owned());
    if let Some(logo) = p.str("logo") {
        m = m.logo_svg(format!("icons/{logo}.svg"));
    }
    if let Some(eff) = p.str("effort") {
        m = m.effort(parse_effort(eff)?);
    }
    if let Some(prov) = p.str("provider") {
        m = m.provider(prov.to_owned());
    }
    if let Some(toks) = p.object("tokens") {
        let input = toks.i64("input").map(|v| v.max(0) as u64);
        let output = toks.i64("output").map(|v| v.max(0) as u64);
        m = m.tokens(ReasonTokens { input, output });
    }
    if let Some(cost) = p.f32("cost") {
        m = m.cost(f64::from(cost));
    }
    if let Some(note) = p.str("note") {
        m = m.note(note.to_owned());
    }
    Ok(m)
}

fn parse_source(p: &Props) -> Result<ReasonSource, String> {
    const KEYS: &[&str] = &["id", "name", "logo", "detail", "href"];
    if let Some(unknown) = p.keys().find(|k| !KEYS.contains(k)) {
        return Err(format!("unknown source prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("source.id must be a string")?;
    let name = p.str("name").ok_or("source.name must be a string")?;
    let mut s = ReasonSource::new(id.to_owned(), name.to_owned());
    if let Some(logo) = p.str("logo") {
        s = s.logo_svg(format!("icons/{logo}.svg"));
    }
    if let Some(det) = p.str("detail") {
        s = s.detail(det.to_owned());
    }
    if let Some(href) = p.str("href") {
        s = s.href(href.to_owned());
    }
    Ok(s)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let steps = props
        .objects("steps")
        .map(|arr| arr.iter().map(parse_step).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let models = props
        .objects("models")
        .map(|arr| arr.iter().map(parse_model).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let sources = props
        .objects("sources")
        .map(|arr| arr.iter().map(parse_source).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut rs = ReasoningSummary::new(format!("story-rs-{id}"), steps)
        .models(models)
        .sources(sources)
        .running(props.bool("running"))
        .default_open(props.bool("default_open"))
        .pin(ReasoningSummaryPin {
            freeze: pin.freeze,
            ..Default::default()
        });

    if let Some(sc) = props.i64("source_count") {
        rs = rs.source_count(sc.max(0) as usize);
    }
    if let Some(est) = props.i64("estimate") {
        rs = rs.estimate(est.max(0) as u64);
    }
    if let Some(ag) = props.object("agent") {
        let aid = ag.str("id").ok_or("agent.id must be a string")?;
        rs = rs.agent(ReasonAgent::new(aid.to_owned()));
    }
    if let Some(w) = props.f32("width") {
        rs = rs.w(px(w));
    }

    Ok(rs.into_any_element())
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p(px(24.)).child(
            ReasoningSummary::new(
                "reasoning-summary-demo",
                [
                    ReasonStep::new("s1", "search", "Search checkout logs")
                        .model("mini")
                        .ms(2100),
                    ReasonStep::new("s2", "read", "Read retry middleware")
                        .model("sonnet")
                        .ms(1800),
                    ReasonStep::new("s3", "analyze", "Compare timeout thresholds")
                        .model("sonnet")
                        .ms(3400),
                    ReasonStep::new("s4", "code", "Patch exponential backoff")
                        .model("sonnet")
                        .ms(4600),
                    ReasonStep::new("s5", "test", "Run checkout integration suite")
                        .model("mini")
                        .ms(2500),
                ],
            )
            .models([
                ReasonModel::new("sonnet", "Claude Sonnet 4.5", "Synthesis")
                    .effort(ReasonEffort::High)
                    .provider("Anthropic")
                    .tokens(ReasonTokens::new(4200, 1800))
                    .cost(0.09)
                    .note("Focused on idempotency edge cases"),
                ReasonModel::new("mini", "GPT-5 mini", "Triage")
                    .effort(ReasonEffort::Low)
                    .provider("OpenAI")
                    .tokens(ReasonTokens::new(1900, 420))
                    .cost(0.01),
            ])
            .sources([
                ReasonSource::new("r1", "Stripe API docs")
                    .logo_svg("icons/globe.svg")
                    .detail("idempotency"),
                ReasonSource::new("r2", "Checkout runbook")
                    .logo_svg("icons/book-open.svg")
                    .detail("timeouts"),
                ReasonSource::new("r3", "Incident #418")
                    .logo_svg("icons/file-text.svg")
                    .detail("postmortem"),
            ])
            .source_count(6)
            .agent(ReasonAgent::new("checkout-fix")),
        )
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| AnyView::from(cx.new(|_| Demo)));
