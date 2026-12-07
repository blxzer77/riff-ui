use super::*;

#[test]
fn stepper_form_constructs_fields_choices_and_review() {
    let steps = [
        StepperStep::new(
            "ws",
            "Workspace",
            StepperBody::Fields(vec![
                StepperFieldSpec::input("name", "Workspace name").value("Northwind"),
                StepperFieldSpec::input("slug", "Workspace URL")
                    .prefix("affect.app/")
                    .value("northwind"),
            ]),
        ),
        StepperStep::new(
            "plan",
            "Plan",
            StepperBody::Choices {
                options: vec![
                    StepperChoice::new("free", "Free").aside("$0"),
                    StepperChoice::new("pro", "Pro")
                        .aside("$12 / seat")
                        .badge("Popular"),
                ],
                selected: "pro".into(),
            },
        ),
        StepperStep::new(
            "rev",
            "Review",
            StepperBody::Review(vec![
                StepperReviewRow::new("Workspace", "Northwind").step(0),
                StepperReviewRow::new("Plan", "Pro").step(1),
            ]),
        ),
    ];
    let form = StepperForm::new("test-stp", steps).submit_label("Create workspace");
    assert_eq!(form.steps.len(), 3);
}
