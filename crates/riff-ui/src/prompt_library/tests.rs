use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn tokenizes_variables_and_glues_punctuation() {
    let body = "Summarize for {audience} in under {length}. Ask about {topic}!";
    let parts = tokenize_body(body);
    assert_eq!(
        parts,
        vec![
            BodyPart::Text("Summarize for ".into()),
            BodyPart::Var {
                name: "audience".into(),
                glue: "".into(),
            },
            BodyPart::Text(" in under ".into()),
            BodyPart::Var {
                name: "length".into(),
                glue: ".".into(),
            },
            BodyPart::Text(" Ask about ".into()),
            BodyPart::Var {
                name: "topic".into(),
                glue: "!".into(),
            },
        ]
    );
    assert_eq!(unique_vars(&parts), vec!["audience", "length", "topic"]);
}

#[test]
fn deduplicates_repeated_variables_and_renders_prompt() {
    let body = "Greet {name}. Remind {name} about {topic}.";
    let parts = tokenize_body(body);
    assert_eq!(unique_vars(&parts), vec!["name", "topic"]);

    let mut vals = BTreeMap::new();
    vals.insert("name".into(), "Ada".into());
    assert_eq!(
        render_prompt(body, &vals),
        "Greet Ada. Remind Ada about {topic}."
    );
    assert_eq!(estimate_tokens(""), 1);
    assert_eq!(estimate_tokens("12345678"), 2);
}

#[test]
fn assigns_category_tones_in_appearance_order() {
    let tpls = default_templates();
    let tones = category_tone_map(&tpls);
    assert_eq!(tones.get("Notes"), Some(&PromptTone::Blue));
    assert_eq!(tones.get("Product"), Some(&PromptTone::Violet));
    assert_eq!(tones.get("Debug"), Some(&PromptTone::Amber));
    assert_eq!(tones.get("Sales"), Some(&PromptTone::Green));
}

#[gpui_kit::test]
fn selecting_template_copying_and_using_when_filled(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let selected_log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let copied_log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let used_log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    struct Host {
        selected: Rc<RefCell<Vec<String>>>,
        copied: Rc<RefCell<Vec<String>>>,
        used: Rc<RefCell<Vec<String>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let s = self.selected.clone();
            let c = self.copied.clone();
            let u = self.used.clone();
            let tpls = vec![
                PromptTemplate::new("a", "First prompt", "Hello {who}.")
                    .category("Notes")
                    .variable("who", PromptVariable::new().default_value("team")),
                PromptTemplate::new("b", "Second prompt", "Explain {err}.").category("Debug"),
            ];
            div().w(px(640.)).child(
                PromptLibrary::new("pli-test", tpls)
                    .on_select(move |id, _, _| s.borrow_mut().push(id.to_owned()))
                    .on_copy(move |text, _, _| c.borrow_mut().push(text.to_owned()))
                    .on_use(move |text, _, _, _, _| u.borrow_mut().push(text.to_owned())),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        selected: selected_log.clone(),
        copied: copied_log.clone(),
        used: used_log.clone(),
    });
    vcx.refresh().expect("initial draw");

    // 1. Copy on first template (pre-filled default "team")
    let copy_b = vcx.update(|w, _| w.find_by_label("Copy").bounds());
    vcx.simulate_click(copy_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after copy");
    assert_eq!(*copied_log.borrow(), vec!["Hello team."]);

    // 2. Use prompt fires because all variables are filled
    let use_b = vcx.update(|w, _| w.find_by_label("Use prompt").bounds());
    vcx.simulate_click(use_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after use");
    assert_eq!(*used_log.borrow(), vec!["Hello team."]);

    // 3. Switch to second template (unfilled variable -> Use should NOT fire)
    let opt_b = vcx.update(|w, _| w.find_by_label("Second prompt").bounds());
    vcx.simulate_click(opt_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after select");
    assert_eq!(*selected_log.borrow(), vec!["b"]);

    let use_b2 = vcx.update(|w, _| w.find_by_label("Use prompt").bounds());
    vcx.simulate_click(use_b2.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after disabled use");
    assert_eq!(used_log.borrow().len(), 1);
}
