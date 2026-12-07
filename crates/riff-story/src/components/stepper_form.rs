//! StepperForm: story cells matching `stories/stepper-form.json` plus a live demo.

use gpui_kit::*;
use riff_ui::stepper_form::{
    StepperBody, StepperChoice, StepperFieldSpec, StepperForm, StepperReviewRow, StepperStep,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "steps",
    "initialStep",
    "submitLabel",
    "completed",
    "successTitle",
    "successDescription",
];

fn parse_steps(props: &Props) -> Result<Vec<StepperStep>, String> {
    let raw_steps = props
        .objects("steps")
        .ok_or_else(|| "missing steps array".to_owned())?;
    let mut steps = Vec::with_capacity(raw_steps.len());
    for s in raw_steps {
        let id = s.str("id").ok_or_else(|| "step missing id".to_owned())?;
        let title = s.str("title").unwrap_or("");
        let body_props = s
            .object("body")
            .ok_or_else(|| format!("step {id:?} missing body"))?;
        let body = match body_props.str("kind") {
            Some("fields") => {
                let raw_fields = body_props.objects("fields").unwrap_or_default();
                let mut fields = Vec::with_capacity(raw_fields.len());
                for f in raw_fields {
                    let fname = f
                        .str("name")
                        .ok_or_else(|| "field missing name".to_owned())?;
                    let flabel = f.str("label").unwrap_or("");
                    let mut spec = if let Some(tags) = f.strings("tags") {
                        StepperFieldSpec::tags(
                            fname.to_owned(),
                            flabel.to_owned(),
                            tags.into_iter()
                                .map(|t| SharedString::from(t.to_owned()))
                                .collect(),
                        )
                    } else {
                        StepperFieldSpec::input(fname.to_owned(), flabel.to_owned())
                    };
                    if let Some(pfx) = f.str("prefix") {
                        spec = spec.prefix(pfx.to_owned());
                    }
                    if let Some(val) = f.str("value") {
                        spec = spec.value(val.to_owned());
                    }
                    if let Some(ph) = f.str("placeholder") {
                        spec = spec.placeholder(ph.to_owned());
                    }
                    if let Some(hint) = f.str("hint") {
                        spec = spec.hint(hint.to_owned());
                    }
                    if let Some(err) = f.str("error") {
                        spec = spec.error(err.to_owned());
                    }
                    if f.bool("optional") {
                        spec = spec.optional(true);
                    }
                    fields.push(spec);
                }
                StepperBody::Fields(fields)
            }
            Some("choices") => {
                let raw_opts = body_props.objects("options").unwrap_or_default();
                let mut options = Vec::with_capacity(raw_opts.len());
                for o in raw_opts {
                    let val = o
                        .str("value")
                        .ok_or_else(|| "choice missing value".to_owned())?;
                    let ctitle = o.str("title").unwrap_or("");
                    let mut ch = StepperChoice::new(val.to_owned(), ctitle.to_owned());
                    if let Some(aside) = o.str("aside") {
                        ch = ch.aside(aside.to_owned());
                    }
                    if let Some(desc) = o.str("description") {
                        ch = ch.description(desc.to_owned());
                    }
                    if let Some(badge) = o.str("badge") {
                        ch = ch.badge(badge.to_owned());
                    }
                    options.push(ch);
                }
                let selected =
                    SharedString::from(body_props.str("selected").unwrap_or("").to_owned());
                StepperBody::Choices { options, selected }
            }
            Some("review") => {
                let raw_rows = body_props.objects("rows").unwrap_or_default();
                let mut rows = Vec::with_capacity(raw_rows.len());
                for r in raw_rows {
                    let label = r.str("label").unwrap_or("");
                    let value = r.str("value").unwrap_or("");
                    let mut rr = StepperReviewRow::new(label.to_owned(), value.to_owned());
                    if let Some(st) = r.i64("step") {
                        rr = rr.step(st.max(0) as usize);
                    }
                    rows.push(rr);
                }
                StepperBody::Review(rows)
            }
            other => return Err(format!("unknown step body kind {other:?}")),
        };

        let mut step = StepperStep::new(id.to_owned(), title.to_owned(), body);
        if let Some(heading) = s.str("heading") {
            step = step.heading(heading.to_owned());
        }
        if let Some(desc) = s.str("description") {
            step = step.description(desc.to_owned());
        }
        steps.push(step);
    }
    Ok(steps)
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let steps = parse_steps(props)?;
    let mut form = StepperForm::new(SharedString::from(format!("story-stp-{id}")), steps);
    if let Some(w) = props.f32("width") {
        form = form.w(px(w));
    }
    if let Some(init) = props.i64("initialStep") {
        form = form.initial_step(init.max(0) as usize);
    }
    if let Some(lbl) = props.str("submitLabel") {
        form = form.submit_label(lbl.to_owned());
    }
    if props.bool("completed") {
        form = form.completed(true);
    }
    if let Some(st) = props.str("successTitle") {
        form = form.success_title(st.to_owned());
    }
    if let Some(sd) = props.str("successDescription") {
        form = form.success_description(sd.to_owned());
    }

    Ok(form.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    step: usize,
    plan: SharedString,
    done: bool,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            step: 0,
            plan: SharedString::from("pro"),
            done: false,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak_step = cx.entity().downgrade();
        let weak_choice = cx.entity().downgrade();
        let weak_done = cx.entity().downgrade();

        let steps = vec![
            StepperStep::new(
                "workspace",
                "Workspace",
                StepperBody::Fields(vec![
                    StepperFieldSpec::input("name", "Workspace name")
                        .value("Northwind Studio")
                        .placeholder("Northwind Studio"),
                    StepperFieldSpec::input("slug", "Workspace URL")
                        .prefix("affect.app/")
                        .value("northwind-studio")
                        .hint("Lowercase letters, numbers and dashes"),
                ]),
            )
            .heading("Name your workspace")
            .description("This is where your team's projects live."),
            StepperStep::new(
                "team",
                "Team",
                StepperBody::Fields(vec![
                    StepperFieldSpec::tags(
                        "invites",
                        "Email addresses",
                        vec![
                            SharedString::from("maya@northwind.studio"),
                            SharedString::from("leo@northwind.studio"),
                        ],
                    )
                    .optional(true)
                    .hint("Press Enter or comma to add"),
                ]),
            )
            .heading("Invite your teammates")
            .description("They'll get an email with a link to join."),
            StepperStep::new(
                "plan",
                "Plan",
                StepperBody::Choices {
                    options: vec![
                        StepperChoice::new("free", "Free")
                            .aside("$0")
                            .description("Up to 3 members and 5 projects"),
                        StepperChoice::new("pro", "Pro")
                            .aside("$12 / seat")
                            .badge("Popular")
                            .description("Unlimited projects and history"),
                        StepperChoice::new("business", "Business")
                            .aside("$24 / seat")
                            .description("SSO, audit log and priority support"),
                    ],
                    selected: self.plan.clone(),
                },
            )
            .heading("Pick a plan")
            .description("Every plan starts with a 14-day trial."),
            StepperStep::new(
                "review",
                "Review",
                StepperBody::Review(vec![
                    StepperReviewRow::new("Workspace", "Northwind Studio").step(0),
                    StepperReviewRow::new("Teammates", "2 invites").step(1),
                    StepperReviewRow::new("Plan", format!("{} plan", self.plan)).step(2),
                ]),
            )
            .heading("Review and create")
            .description("Everything can be changed later in settings."),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                StepperForm::new("demo-stepper-form", steps)
                    .step(self.step)
                    .completed(self.done)
                    .submit_label("Create workspace")
                    .success_title("Northwind Studio is ready")
                    .success_description("2 invites are on the way. Your trial runs for 14 days.")
                    .on_step_change(move |idx, _, cx| {
                        let _ = weak_step.update(cx, |this, cx| {
                            this.step = idx;
                            cx.notify();
                        });
                    })
                    .on_choice_change(move |_, val, _, cx| {
                        let chosen = SharedString::from(val.to_owned());
                        let _ = weak_choice.update(cx, |this, cx| {
                            this.plan = chosen;
                            cx.notify();
                        });
                    })
                    .on_complete(move |_, cx| {
                        let _ = weak_done.update(cx, |this, cx| {
                            this.done = true;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(if self.done {
                        format!("Completed on plan {}", self.plan)
                    } else {
                        format!("Step {} / 4 · plan {}", self.step + 1, self.plan)
                    }),
            )
    }
}
