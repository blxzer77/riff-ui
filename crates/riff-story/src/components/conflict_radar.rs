use std::collections::BTreeMap;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_ui::conflict_radar::{ConflictRadar, RadarAgent, RadarAgentAvatar, RadarEdit, RadarFile};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

const PROPS: &[&str] = &["variant", "width"];

fn main_agents() -> Vec<RadarAgent> {
    vec![
        RadarAgent::new("stripe", "Stripe v2")
            .model("Claude Opus")
            .avatar(RadarAgentAvatar::Claude),
        RadarAgent::new("retries", "Retries")
            .model("GPT-5")
            .avatar(RadarAgentAvatar::OpenAi),
        RadarAgent::new("tax", "Tax calc")
            .model("Grok 3")
            .avatar(RadarAgentAvatar::Grok),
    ]
}

fn main_files() -> Vec<RadarFile> {
    vec![
        RadarFile::new(
            "src/checkout/payment.ts",
            vec![
                RadarEdit::new("stripe", 40, 68).summary(
                    "Moves capture into PaymentIntent v2 with automatic 3DS confirmation.",
                ),
                RadarEdit::new("retries", 52, 74).summary(
                    "Wraps charge calls with idempotent exponential backoff on 5xx errors.",
                ),
            ],
        ),
        RadarFile::new(
            "src/checkout/receipt.ts",
            vec![
                RadarEdit::new("stripe", 14, 32)
                    .summary("Reads card brand and receipt URL from the latest charge object."),
                RadarEdit::new("tax", 24, 48)
                    .summary("Splits VAT and regional tax lines before formatting totals."),
            ],
        ),
        RadarFile::new(
            "src/checkout/tax.ts",
            vec![RadarEdit::new("tax", 1, 44).summary("Adds EU VAT lookup table.")],
        ),
        RadarFile::new(
            "src/checkout/backoff.ts",
            vec![RadarEdit::new("retries", 1, 29).summary("Jittered retry helper.")],
        ),
    ]
}

fn clean_agents() -> Vec<RadarAgent> {
    vec![
        RadarAgent::new("docs", "Docs sync"),
        RadarAgent::new("lint", "Lint pass"),
    ]
}

fn clean_files() -> Vec<RadarFile> {
    vec![
        RadarFile::new(
            "src/checkout/payment.ts",
            vec![RadarEdit::new("lint", 1, 18)],
        ),
        RadarFile::new("docs/checkout.md", vec![RadarEdit::new("docs", 10, 42)]),
        RadarFile::new("src/checkout/tax.ts", vec![RadarEdit::new("lint", 50, 72)]),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown conflict-radar prop: {unknown}"));
    }

    let width = props.f32("width").unwrap_or(560.0);
    let variant = props.str("variant").unwrap_or("open");

    let radar = match variant {
        "open" => ConflictRadar::new(id.to_owned(), main_agents(), main_files()).w(px(width)),
        "settled" => {
            let mut resolved: BTreeMap<SharedString, SharedString> = BTreeMap::new();
            resolved.insert("src/checkout/payment.ts".into(), "stripe".into());
            resolved.insert("src/checkout/receipt.ts".into(), "tax".into());
            ConflictRadar::new(id.to_owned(), main_agents(), main_files())
                .resolved(resolved)
                .w(px(width))
        }
        "clean" => ConflictRadar::new(id.to_owned(), clean_agents(), clean_files()).w(px(width)),
        "narrow" => {
            let files: Vec<RadarFile> = main_files().into_iter().take(3).collect();
            ConflictRadar::new(id.to_owned(), main_agents(), files).w(px(width))
        }
        other => return Err(format!("unknown conflict-radar variant: {other}")),
    };

    Ok(div().w(px(width)).child(radar).into_any_element())
}

struct DemoView {
    status: String,
    merged: usize,
}

impl Render for DemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_r = cx.entity().clone();
        let this_m = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ConflictRadar::new("cr-demo", main_agents(), main_files())
                    .w(px(560.))
                    .on_resolve(move |path, agent, _, cx| {
                        this_r.update(cx, |v, cx| {
                            v.status = format!("Kept {agent} for {path}");
                            cx.notify();
                        });
                    })
                    .on_merge(move |_, cx| {
                        this_m.update(cx, |v, cx| {
                            v.merged += 1;
                            v.status = format!("Merged all branches ({})", v.merged);
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.status.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| DemoView {
        status: "Click a conflict row, pick a way for each overlap, then click Merge".into(),
        merged: 0,
    })
    .into()
}
