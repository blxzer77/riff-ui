use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};

use super::{
    Memory, MemoryAction, MemoryPanel, MemoryPanelPin, empty_state_message, filter_memories,
    format_memory_meta, group_by_category, plural_memories, resolve_categories,
};

#[test]
fn category_derivation_filtering_and_grouping_match_spec() {
    let mems = vec![
        Memory::new("m1", "Prefers concise bullet replies", "Preferences")
            .source("From chat")
            .date("Oct 12"),
        Memory::new("m2", "Leads the payments platform team", "Work")
            .source("From chat")
            .date("Oct 10"),
        Memory::new("m3", "Uses Rust and GPUI on Linux", "Projects")
            .source("You added")
            .date("Oct 14")
            .paused(true),
    ];

    let derived = resolve_categories(None, &mems);
    assert_eq!(derived, vec!["Preferences", "Work", "Projects"]);

    let explicit = [
        SharedString::from("Work"),
        SharedString::from("Preferences"),
    ];
    let ordered = resolve_categories(Some(&explicit), &mems);
    assert_eq!(ordered, vec!["Work", "Preferences", "Projects"]);

    let by_cat = filter_memories(&mems, Some("Work"), "");
    assert_eq!(by_cat.len(), 1);
    assert_eq!(by_cat[0].id.as_ref(), "m2");

    let by_query = filter_memories(&mems, None, "rust");
    assert_eq!(by_query.len(), 1);
    assert_eq!(by_query[0].id.as_ref(), "m3");

    let grouped = group_by_category(&filter_memories(&mems, None, ""), &ordered);
    assert_eq!(grouped.len(), 3);
    assert_eq!(grouped[0].0.as_ref(), "Work");
    assert_eq!(grouped[1].0.as_ref(), "Preferences");
    assert_eq!(grouped[2].0.as_ref(), "Projects");
}

#[test]
fn meta_and_empty_state_formatting_match_spec() {
    assert_eq!(
        format_memory_meta(Some("From chat"), Some("Oct 12")).as_deref(),
        Some("From chat \u{00b7} Oct 12")
    );
    assert_eq!(
        format_memory_meta(Some("You added"), None).as_deref(),
        Some("You added")
    );
    assert_eq!(format_memory_meta(None, None), None);

    assert_eq!(empty_state_message(0, ""), "Nothing remembered yet");
    assert_eq!(
        empty_state_message(4, "billing"),
        "No memory mentions \u{201c}billing\u{201d}"
    );
    assert_eq!(empty_state_message(4, ""), "No memories here");

    assert_eq!(plural_memories(1), "memory");
    assert_eq!(plural_memories(0), "memories");
    assert_eq!(plural_memories(3), "memories");
}

struct InteractiveHost {
    enabled_events: Rc<RefCell<Vec<bool>>>,
    paused_events: Rc<RefCell<Vec<(String, bool)>>>,
    forgotten_events: Rc<RefCell<Vec<String>>>,
    restored_events: Rc<RefCell<Vec<String>>>,
    edited_events: Rc<RefCell<Vec<(String, String)>>>,
    added_events: Rc<RefCell<Vec<(String, String)>>>,
    action_clicks: Rc<RefCell<usize>>,
    pin: MemoryPanelPin,
}

impl Render for InteractiveHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let en = self.enabled_events.clone();
        let pa = self.paused_events.clone();
        let fg = self.forgotten_events.clone();
        let rs = self.restored_events.clone();
        let ed = self.edited_events.clone();
        let ad = self.added_events.clone();
        let ac = self.action_clicks.clone();

        let mems = vec![
            Memory::new("m1", "Prefers concise bullet replies", "Preferences")
                .source("From chat")
                .date("Oct 12"),
            Memory::new("m2", "Leads the payments platform team", "Work")
                .source("From chat")
                .date("Oct 10"),
        ];

        div().p(px(16.)).child(
            MemoryPanel::new("mp-test", mems)
                .w(px(380.))
                .action(MemoryAction::new("Export", move |_, _| {
                    *ac.borrow_mut() += 1;
                }))
                .on_enabled_change(move |v, _, _| en.borrow_mut().push(v))
                .on_pause(move |id, p, _, _| pa.borrow_mut().push((id.to_owned(), p)))
                .on_forget(move |id, _, _| fg.borrow_mut().push(id.to_owned()))
                .on_restore(move |m, _, _| rs.borrow_mut().push(m.id.to_string()))
                .on_edit(move |id, txt, _, _| {
                    ed.borrow_mut().push((id.to_owned(), txt.to_owned()));
                })
                .on_add(move |m, _, _| {
                    ad.borrow_mut()
                        .push((m.category.to_string(), m.text.to_string()));
                })
                .pin(self.pin.clone()),
        )
    }
}

#[gpui_kit::test]
fn master_switch_filters_pause_forget_undo_and_action_work(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let enabled_events = Rc::new(RefCell::new(Vec::new()));
    let paused_events = Rc::new(RefCell::new(Vec::new()));
    let forgotten_events = Rc::new(RefCell::new(Vec::new()));
    let restored_events = Rc::new(RefCell::new(Vec::new()));
    let action_clicks = Rc::new(RefCell::new(0usize));

    let (_view, vcx) = cx.add_window_view(|_, _| InteractiveHost {
        enabled_events: enabled_events.clone(),
        paused_events: paused_events.clone(),
        forgotten_events: forgotten_events.clone(),
        restored_events: restored_events.clone(),
        edited_events: Rc::new(RefCell::new(Vec::new())),
        added_events: Rc::new(RefCell::new(Vec::new())),
        action_clicks: action_clicks.clone(),
        pin: MemoryPanelPin::default(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Tray action click
    let act_b = vcx.update(|w, _| w.find_by_label("Export").bounds());
    vcx.simulate_click(act_b.center(), Modifiers::none());
    vcx.refresh().expect("after action");
    assert_eq!(*action_clicks.borrow(), 1);

    // Master switch toggle
    let sw_b = vcx.update(|w, _| w.find_by_label("Use memory").bounds());
    vcx.simulate_click(sw_b.center(), Modifiers::none());
    vcx.refresh().expect("after switch off");
    assert_eq!(enabled_events.borrow().as_slice(), &[false]);

    // Filter by Work hides Preferences item m1
    let work_b = vcx.update(|w, _| w.find_by_label("Work").bounds());
    vcx.simulate_click(work_b.center(), Modifiers::none());
    vcx.refresh().expect("filtered to Work");
    assert!(vcx.update(|w, _| w.find_all_by_label("Pause m1").is_empty()));

    // Back to All
    let all_b = vcx.update(|w, _| w.find_by_label("All").bounds());
    vcx.simulate_click(all_b.center(), Modifiers::none());
    vcx.refresh().expect("back to All");

    // Pause m1 -> switches to Resume m1
    let pause_b = vcx.update(|w, _| w.find_by_label("Pause m1").bounds());
    vcx.simulate_click(pause_b.center(), Modifiers::none());
    vcx.refresh().expect("after pause");
    assert_eq!(
        paused_events.borrow().as_slice(),
        &[("m1".to_owned(), true)]
    );
    let _resume = vcx.update(|w, _| w.find_by_label("Resume m1").bounds());

    // Forget m1 -> shows Undo -> Undo restores m1
    let forget_b = vcx.update(|w, _| w.find_by_label("Forget m1").bounds());
    vcx.simulate_click(forget_b.center(), Modifiers::none());
    vcx.refresh().expect("after forget");
    assert_eq!(forgotten_events.borrow().as_slice(), &["m1".to_owned()]);
    assert!(vcx.update(|w, _| w.find_all_by_label("Resume m1").is_empty()));

    let undo_b = vcx.update(|w, _| w.find_by_label("Undo forget").bounds());
    vcx.simulate_click(undo_b.center(), Modifiers::none());
    vcx.refresh().expect("after undo");
    assert_eq!(restored_events.borrow().as_slice(), &["m1".to_owned()]);
    let _back = vcx.update(|w, _| w.find_by_label("Resume m1").bounds());
}

#[gpui_kit::test]
fn inline_edit_new_memory_and_search_bar_work(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let edited_events = Rc::new(RefCell::new(Vec::new()));
    let added_events = Rc::new(RefCell::new(Vec::new()));

    let (_view, vcx) = cx.add_window_view(|_, _| InteractiveHost {
        enabled_events: Rc::new(RefCell::new(Vec::new())),
        paused_events: Rc::new(RefCell::new(Vec::new())),
        forgotten_events: Rc::new(RefCell::new(Vec::new())),
        restored_events: Rc::new(RefCell::new(Vec::new())),
        edited_events: edited_events.clone(),
        added_events: added_events.clone(),
        action_clicks: Rc::new(RefCell::new(0)),
        pin: MemoryPanelPin {
            new_draft: Some("Always report times in UTC+8".into()),
            ..Default::default()
        },
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Open search and close it
    let search_b = vcx.update(|w, _| w.find_by_label("Search memories").bounds());
    vcx.simulate_click(search_b.center(), Modifiers::none());
    vcx.refresh().expect("search open");
    let close_b = vcx.update(|w, _| w.find_by_label("Close search").bounds());
    vcx.simulate_click(close_b.center(), Modifiers::none());
    vcx.refresh().expect("search closed");
    let _again = vcx.update(|w, _| w.find_by_label("Search memories").bounds());

    // Inline edit m1 and save
    let edit_b = vcx.update(|w, _| w.find_by_label("Edit m1").bounds());
    vcx.simulate_click(edit_b.center(), Modifiers::none());
    vcx.refresh().expect("editing m1");
    let save_ed_b = vcx.update(|w, _| w.find_by_label("Save edit").bounds());
    vcx.simulate_click(save_ed_b.center(), Modifiers::none());
    vcx.refresh().expect("saved edit");
    assert_eq!(
        edited_events.borrow().as_slice(),
        &[("m1".to_owned(), "Prefers concise bullet replies".to_owned())]
    );

    // Open "+ New memory", pick Work category, save
    let new_b = vcx.update(|w, _| w.find_by_label("New memory").bounds());
    vcx.simulate_click(new_b.center(), Modifiers::none());
    vcx.refresh().expect("new form open");
    let cat_b = vcx.update(|w, _| w.find_by_label("Category Work").bounds());
    vcx.simulate_click(cat_b.center(), Modifiers::none());
    vcx.refresh().expect("picked Work");
    let save_new_b = vcx.update(|w, _| w.find_by_label("Save new memory").bounds());
    vcx.simulate_click(save_new_b.center(), Modifiers::none());
    vcx.refresh().expect("saved new memory");
    assert_eq!(
        added_events.borrow().as_slice(),
        &[("Work".to_owned(), "Always report times in UTC+8".to_owned())]
    );
}
