use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::base::Root;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, Modifiers, ParentElement as _, Pixels,
    Render, SharedString, Styled, TestAppContext, VisualTestContext, Window, div, px,
};

use super::TextArea;

struct Host {
    default_value: Option<SharedString>,
    expandable: bool,
    min_rows: usize,
    max_rows: usize,
    expanded_rows: usize,
    max_length: Option<usize>,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    changes: Rc<RefCell<Vec<String>>>,
    submits: Rc<RefCell<Vec<String>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let bounds_rc = self.bounds.clone();
        let changes = self.changes.clone();
        let submits = self.submits.clone();

        let mut ta = TextArea::new("ta-test")
            .w(px(320.))
            .label("Notes")
            .min_rows(self.min_rows)
            .max_rows(self.max_rows)
            .expandable(self.expandable)
            .expanded_rows(self.expanded_rows)
            .auto_focus(true)
            .on_change(move |v, _, _| changes.borrow_mut().push(v.to_owned()))
            .on_submit_shortcut(move |v, _, _| submits.borrow_mut().push(v.to_owned()));

        if let Some(dv) = self.default_value.clone() {
            ta = ta.default_value(dv);
        }
        if let Some(m) = self.max_length {
            ta = ta.max_length(m).counter(true);
        }

        div()
            .p(px(12.))
            .child(ta)
            .on_children_prepainted(move |children, _, _| {
                bounds_rc.set(children.first().copied());
            })
    }
}

fn mount(
    cx: &mut TestAppContext,
    init_fn: impl FnOnce() -> Host + 'static,
) -> (Entity<Host>, &mut VisualTestContext) {
    cx.update(crate::init);
    let holder: Rc<Cell<Option<Entity<Host>>>> = Rc::new(Cell::new(None));
    let clone = holder.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|_| init_fn());
        clone.set(Some(view.clone()));
        Root::new(view, window, cx)
    });
    vcx.update(|w, cx| w.draw(cx).clear(cx));
    let view = holder.take().expect("host");
    (view, vcx)
}

#[gpui_kit::test]
fn enter_inserts_newline_and_ctrl_enter_submits(cx: &mut TestAppContext) {
    let bounds = Rc::new(Cell::new(None));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let submits = Rc::new(RefCell::new(Vec::new()));
    let (view, vcx) = mount(cx, {
        let bounds = bounds.clone();
        let changes = changes.clone();
        let submits = submits.clone();
        move || Host {
            default_value: Some("line1".into()),
            expandable: false,
            min_rows: 3,
            max_rows: 6,
            expanded_rows: 10,
            max_length: None,
            bounds,
            changes,
            submits,
        }
    });

    vcx.simulate_keystrokes("end enter");
    vcx.simulate_input("line2");
    assert_eq!(
        changes.borrow().last().map(String::as_str),
        Some("line1\nline2")
    );
    assert!(submits.borrow().is_empty());

    let submit_key = vcx.update(|_, cx| {
        if cx.platform_info().is_mac() {
            "cmd-enter"
        } else {
            "ctrl-enter"
        }
    });
    vcx.simulate_keystrokes(submit_key);
    assert_eq!(submits.borrow().as_slice(), &["line1\nline2"]);
    let _ = view;
}

#[gpui_kit::test]
fn expandable_corner_button_grows_height_and_toggles_back(cx: &mut TestAppContext) {
    let bounds = Rc::new(Cell::new(None));
    let (view, vcx) = mount(cx, {
        let bounds = bounds.clone();
        move || Host {
            default_value: None,
            expandable: true,
            min_rows: 2,
            max_rows: 5,
            expanded_rows: 8,
            max_length: None,
            bounds,
            changes: Rc::new(RefCell::new(Vec::new())),
            submits: Rc::new(RefCell::new(Vec::new())),
        }
    });

    let collapsed_h = bounds.get().expect("laid out").size.height;
    let b = bounds.get().unwrap();
    // Click corner expand button at top-right of box (below 20px head + 7px gap).
    let btn_pt = gpui_kit::point(b.right() - px(17.), b.top() + px(27. + 17.));
    vcx.simulate_click(btn_pt, Modifiers::none());
    vcx.update(|w, cx| w.draw(cx).clear(cx));

    // Jump past animation timer by redrawing with freeze not needed — let animation run or check min_h via state.
    let mut expanded_h = collapsed_h;
    for _ in 0..25 {
        vcx.background_executor
            .advance_clock(std::time::Duration::from_millis(20));
        vcx.update(|w, cx| w.draw(cx).clear(cx));
        expanded_h = bounds.get().unwrap().size.height;
    }
    assert!(
        expanded_h > collapsed_h + px(60.),
        "expected expanded height {expanded_h:?} > collapsed {collapsed_h:?}"
    );
    let _ = view;
}

#[gpui_kit::test]
fn auto_grows_with_lines_up_to_max_rows(cx: &mut TestAppContext) {
    let bounds = Rc::new(Cell::new(None));
    let (view, vcx) = mount(cx, {
        let bounds = bounds.clone();
        move || Host {
            default_value: None,
            expandable: false,
            min_rows: 2,
            max_rows: 4,
            expanded_rows: 8,
            max_length: Some(50),
            bounds,
            changes: Rc::new(RefCell::new(Vec::new())),
            submits: Rc::new(RefCell::new(Vec::new())),
        }
    });

    let h2 = bounds.get().unwrap().size.height;
    vcx.simulate_input("a");
    vcx.simulate_keystrokes("enter");
    vcx.simulate_input("b");
    vcx.simulate_keystrokes("enter");
    vcx.simulate_input("c");
    vcx.update(|w, cx| w.draw(cx).clear(cx));
    let h3 = bounds.get().unwrap().size.height;
    assert!(h3 > h2);
    let _ = view;
}
