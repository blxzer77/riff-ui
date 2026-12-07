use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt;
use gpui_kit::{
    Context, IntoElement, Modifiers, MouseButton, ParentElement as _, Render, Styled as _, Window,
    div, px,
};

use super::*;

#[test]
fn split_mentions_matches_longest_report_and_preserves_order() {
    let reports = vec!["Cash".to_owned(), "Cash runway".to_owned()];
    let segs = split_mentions("Keep @Cash runway and @Cash current.", &reports);
    assert_eq!(
        segs,
        vec![
            NoteSegment::Text("Keep ".to_owned()),
            NoteSegment::Mention("Cash runway".to_owned()),
            NoteSegment::Text(" and ".to_owned()),
            NoteSegment::Mention("Cash".to_owned()),
            NoteSegment::Text(" current.".to_owned()),
        ]
    );

    let plain = split_mentions("Nothing @Unknown here.", &reports);
    assert_eq!(
        plain,
        vec![NoteSegment::Text("Nothing @Unknown here.".to_owned())]
    );
}

#[test]
fn entry_matches_query_covers_all_entry_kinds() {
    let lena = ContextPerson::new("Lena Hart");
    let note = ContextEntry::note("1", lena.clone(), "today", "Danish entity EUR figures");
    let rep = ContextEntry::report("2", lena.clone(), "1d ago", "Monthly P&L");
    let files = ContextEntry::files(
        "3",
        lena,
        "2d ago",
        [ContextFile::new("budget-2027.pdf", ContextFileKind::Pdf)],
        None,
    );
    let intg = ContextEntry::integration("4", "1w ago", "Stripe", true);

    assert!(entry_matches_query(&note, "danish"));
    assert!(entry_matches_query(&note, "LENA"));
    assert!(!entry_matches_query(&note, "stripe"));
    assert!(entry_matches_query(&rep, "p&l"));
    assert!(entry_matches_query(&files, "budget-2027"));
    assert!(entry_matches_query(&intg, "STRIPE"));
}

#[test]
fn format_delta_and_first_letter_match_spec() {
    assert_eq!(format_delta(7.4), "+7.4%");
    assert_eq!(format_delta(-5.6), "−5.6%");
    assert_eq!(format_delta(0.0), "+0.0%");
    assert_eq!(first_letter("  northwind"), "N");
    assert_eq!(first_letter("öster"), "Ö");
    assert_eq!(first_letter(""), "");
}

type AddedLog = Rc<RefCell<Vec<(String, String, Vec<String>)>>>;

struct Harness {
    added: AddedLog,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let added = self.added.clone();
        div()
            .w(px(900.))
            .h(px(900.))
            .child(
                ClientContext::new("cx-test").on_add_context(move |cid, text, files, _, _| {
                    added.borrow_mut().push((
                        cid.to_owned(),
                        text.to_owned(),
                        files.iter().map(|f| f.name.to_string()).collect(),
                    ));
                }),
            )
    }
}

#[gpui_kit::test]
fn switching_tabs_and_expanding_report_shows_actions(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let added = Rc::new(RefCell::new(Vec::new()));
    let (_, vcx) = cx.add_window_view(|_, _| Harness {
        added: added.clone(),
    });
    vcx.refresh().unwrap();

    let reports_tab = vcx.update(|w, _| w.find_by_label("Reports").bounds());
    vcx.simulate_click(reports_tab.center(), Modifiers::none());
    vcx.refresh().unwrap();

    let pl_row = vcx.update(|w, _| w.find_by_label("Monthly P&L").bounds());
    vcx.simulate_click(pl_row.center(), Modifiers::none());
    vcx.refresh().unwrap();

    assert!(!vcx.update(|w, _| w.find_all_by_label("Mention in context").is_empty()));
    assert!(!vcx.update(|w, _| w.find_all_by_label("Regenerate").is_empty()));

    let settings_tab = vcx.update(|w, _| w.find_by_label("Settings").bounds());
    vcx.simulate_click(settings_tab.center(), Modifiers::none());
    vcx.refresh().unwrap();

    assert!(!vcx.update(|w, _| w.find_all_by_label("Disconnect").is_empty()));
    assert!(!vcx.update(|w, _| w.find_all_by_label("Use context in AI answers").is_empty()));
}

#[gpui_kit::test]
fn attaching_file_and_submitting_fires_callback(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let added = Rc::new(RefCell::new(Vec::new()));
    let (_, vcx) = cx.add_window_view(|_, _| Harness {
        added: added.clone(),
    });
    vcx.refresh().unwrap();

    let attach = vcx.update(|w, _| w.find_by_label("Attach a file").bounds());
    vcx.simulate_click(attach.center(), Modifiers::none());
    vcx.refresh().unwrap();

    let submit = vcx.update(|w, _| w.find_by_label("Add context").bounds());
    vcx.simulate_click(submit.center(), Modifiers::none());
    vcx.refresh().unwrap();

    let log = added.borrow();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].0, "northwind");
    assert_eq!(log[0].2, vec!["board-deck-Q3.pdf".to_owned()]);
    assert!(!vcx.update(|w, _| w.find_all_by_label("Remove entry").is_empty()));
}

#[gpui_kit::test]
fn client_switcher_switches_workspace(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let added = Rc::new(RefCell::new(Vec::new()));
    let (_, vcx) = cx.add_window_view(|_, _| Harness { added });
    vcx.refresh().unwrap();

    let switcher = vcx.update(|w, _| w.find_by_label("Switch client").bounds());
    vcx.simulate_mouse_down(switcher.center(), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(switcher.center(), MouseButton::Left, Modifiers::none());
    vcx.refresh().unwrap();

    let lumen = vcx.update(|w, _| w.find_by_label("Lumen Labs").bounds());
    vcx.simulate_click(lumen.center(), Modifiers::none());
    vcx.refresh().unwrap();

    assert!(!vcx.update(|w, _| w.find_all_by_label("Runway forecast").is_empty()));
    assert!(!vcx.update(|w, _| w.find_all_by_label("ARR").is_empty()));
}
