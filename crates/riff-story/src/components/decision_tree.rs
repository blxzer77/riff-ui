//! Decision Tree: story cells + interactive demo.

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, CursorStyle, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use riff_ui::decision_tree::{
    DecisionBranch, DecisionChoice, DecisionEffect, DecisionRisk, DecisionTree, DecisionTreePin,
    TreeDecision, default_decisions,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["decisions", "allowOther", "title", "width"];

fn parse_effect(raw: &Props) -> Result<DecisionEffect, String> {
    let text = raw
        .str("text")
        .ok_or_else(|| "effect missing string 'text'".to_owned())?;
    if let Some(note) = raw.str("note") {
        if let Some(source) = raw.str("source") {
            Ok(DecisionEffect::flagged_with_source(text, note, source))
        } else {
            Ok(DecisionEffect::flagged(text, note))
        }
    } else {
        Ok(DecisionEffect::text(text))
    }
}

fn parse_option(raw: &Props) -> Result<DecisionBranch, String> {
    let id = raw
        .str("id")
        .ok_or_else(|| "option missing string 'id'".to_owned())?;
    let label = raw
        .str("label")
        .ok_or_else(|| "option missing string 'label'".to_owned())?;
    let mut branch =
        DecisionBranch::new(id, label).pick(raw.bool("pick") || raw.bool("recommended"));
    if let Some(outcome) = raw.str("outcome") {
        branch = branch.outcome(outcome);
    }
    if let Some(effects) = raw.objects("effects") {
        let mut parsed = Vec::with_capacity(effects.len());
        for eff in &effects {
            parsed.push(parse_effect(eff)?);
        }
        branch = branch.effects(parsed);
    }
    Ok(branch)
}

fn parse_decision(raw: &Props) -> Result<TreeDecision, String> {
    let id = raw
        .str("id")
        .ok_or_else(|| "decision missing string 'id'".to_owned())?;
    let agent = raw
        .str("agent")
        .ok_or_else(|| "decision missing string 'agent'".to_owned())?;
    let question = raw
        .str("question")
        .ok_or_else(|| "decision missing string 'question'".to_owned())?;
    let opt_props = raw.objects("options").unwrap_or_default();
    let mut options = Vec::with_capacity(opt_props.len());
    for opt in &opt_props {
        options.push(parse_option(opt)?);
    }
    let mut dec = TreeDecision::new(id, agent, question, options);
    if let Some(model) = raw.str("model") {
        dec = dec.model(model);
    }
    if let Some(risk_s) = raw.str("risk") {
        let risk = DecisionRisk::from_name(risk_s)
            .ok_or_else(|| format!("unknown decision risk {risk_s:?}"))?;
        dec = dec.risk(risk);
    }
    if let Some(ctx) = raw.str("context") {
        dec = dec.context(ctx);
    }
    if let Some(avatar) = raw.str("avatarText") {
        dec = dec.avatar_text(avatar);
    }
    Ok(dec)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown decision-tree prop {unknown:?}"));
    }
    let width = props.f32("width").unwrap_or(880.0);
    let allow_other = props.bool_or("allowOther", true);
    let decisions = match props.objects("decisions") {
        Some(list) => {
            let mut out = Vec::with_capacity(list.len());
            for item in &list {
                out.push(parse_decision(item)?);
            }
            out
        }
        None => default_decisions(),
    };

    let mut tree = DecisionTree::new(SharedString::from(format!("story-{id}")), decisions)
        .allow_other(allow_other)
        .width(px(width));
    if let Some(title) = props.str("title") {
        tree = tree.title(title);
    }
    if let Some(freeze) = pin.freeze {
        tree = tree.pin(DecisionTreePin {
            freeze: Some(freeze),
            ..Default::default()
        });
    }

    Ok(div().w(px(width)).child(tree).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

struct DecisionTreeDemo {
    allow_other: bool,
    generation: usize,
    last: String,
}

impl Render for DecisionTreeDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let entity = cx.entity().downgrade();
        let entity_toggle = cx.entity().downgrade();
        let entity_reset = cx.entity().downgrade();
        let allow_other = self.allow_other;
        let generation = self.generation;

        div()
            .w(px(880.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("dct-demo-toggle-other")
                            .role(Role::Button)
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(7.))
                            .bg(theme.subtle)
                            .border_1()
                            .border_color(theme.border)
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                let _ = entity_toggle.update(cx, |this, cx| {
                                    this.allow_other = !this.allow_other;
                                    cx.notify();
                                });
                            })
                            .child(if allow_other {
                                "Hide Other…"
                            } else {
                                "Show Other…"
                            }),
                    )
                    .child(
                        div()
                            .id("dct-demo-reset")
                            .role(Role::Button)
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(7.))
                            .bg(theme.subtle)
                            .border_1()
                            .border_color(theme.border)
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                let _ = entity_reset.update(cx, |this, cx| {
                                    this.generation += 1;
                                    this.last = "Reset decisions".into();
                                    cx.notify();
                                });
                            })
                            .child("Reset"),
                    ),
            )
            .child(
                DecisionTree::new(
                    SharedString::from(format!("dct-demo-{generation}")),
                    default_decisions(),
                )
                .allow_other(allow_other)
                .width(px(880.))
                .on_choose(move |choice, _, cx| {
                    let _ = entity.update(cx, |this, cx| {
                        this.last = match choice {
                            DecisionChoice::Option {
                                decision_id,
                                option_id,
                                label,
                            } => format!("Chosen [{decision_id}] -> {option_id} ({label})"),
                            DecisionChoice::Other { decision_id, text } => {
                                format!("Sent to [{decision_id}]: \"{text}\"")
                            }
                        };
                        cx.notify();
                    });
                }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.last.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| DecisionTreeDemo {
        allow_other: true,
        generation: 0,
        last:
            "Click a branch, press 1–4, hover flagged spans (or press F), or switch pages with ←/→."
                .into(),
    })
    .into()
}
