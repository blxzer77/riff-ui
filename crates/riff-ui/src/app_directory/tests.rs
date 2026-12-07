use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn category_and_search_filtering_match_spec() {
    let apps = default_apps();
    let mut connected = BTreeSet::new();
    connected.insert("slack".to_owned());

    let ess = filter_apps(&apps, "", "essentials", DirectoryFilter::All, &connected);
    assert_eq!(ess.len(), 8);

    let only_on = filter_apps(&apps, "", "all", DirectoryFilter::Connected, &connected);
    assert_eq!(only_on.len(), 1);
    assert_eq!(only_on[0].id.as_ref(), "slack");

    let q_res = filter_apps(
        &apps,
        "stripe",
        "essentials",
        DirectoryFilter::All,
        &connected,
    );
    assert_eq!(q_res.len(), 1);
    assert_eq!(q_res[0].id.as_ref(), "stripe");
}

#[gpui_kit::test]
fn connect_category_switch_and_filter_menu_work(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let log: Rc<RefCell<Vec<(String, bool)>>> = Rc::new(RefCell::new(Vec::new()));
    let log_cb = log.clone();

    struct Host {
        log: Rc<RefCell<Vec<(String, bool)>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let l = self.log.clone();
            div().w(px(1040.)).child(
                AppDirectory::new("ad-test")
                    .on_toggle(move |app, on, _, _| l.borrow_mut().push((app.id.to_string(), on))),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { log: log_cb });
    vcx.refresh().expect("draw");

    // 1. Connect Notion
    let conn_b = vcx.update(|w, _| w.find_by_label("Connect Notion").bounds());
    vcx.simulate_click(conn_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after connect");
    assert_eq!(*log.borrow(), vec![("notion".to_owned(), true)]);
    assert!(!vcx.update(|w, _| w.find_all_by_label("Disconnect Notion").is_empty()));

    // 2. Open Filter menu and select "Connected"
    let flt_b = vcx.update(|w, _| w.find_by_label("Filter").bounds());
    vcx.simulate_click(flt_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("menu open");

    let opt_b = vcx.update(|w, _| w.find_by_label("Connected").bounds());
    vcx.simulate_click(opt_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("filtered");
    // Unconnected Linear should now be hidden
    assert!(vcx.update(|w, _| w.find_all_by_label("Connect Linear").is_empty()));
}
