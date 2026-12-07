use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::base::Root;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, Modifiers, ParentElement as _, Pixels,
    Render, SharedString, Styled, TestAppContext, VisualTestContext, Window, div, px,
};

use super::style::Metrics;
use super::{TextField, TextFieldSize};
use crate::field::FieldLook;
use crate::theme::{RiffTheme, ThemeMode, set_mode};

#[test]
fn size_metrics_and_light_dark_tokens_match_spec() {
    let light = RiffTheme::new(ThemeMode::Light);
    let sm = Metrics::of(TextFieldSize::Sm, &light);
    let md = Metrics::of(TextFieldSize::Md, &light);
    let lg = Metrics::of(TextFieldSize::Lg, &light);

    assert_eq!(
        (sm.height, sm.pad_x, sm.font_size),
        (px(32.), px(10.), px(13.))
    );
    assert_eq!(
        (md.height, md.pad_x, md.font_size),
        (px(36.), px(12.), px(13.5))
    );
    assert_eq!(
        (lg.height, lg.pad_x, lg.font_size),
        (px(40.), px(14.), px(14.))
    );
    assert_eq!((sm.radius, md.radius, lg.radius), (px(6.), px(7.), px(9.)));
    assert_eq!(
        (sm.action_size, md.action_size, lg.action_size),
        (px(22.), px(26.), px(28.))
    );

    let light_look = FieldLook::from_theme(&light);
    assert_eq!(light_look.edge, light.border_strong);
    assert_eq!(light_look.edge_focus, light.border_strong);

    let dark = RiffTheme::new(ThemeMode::Dark);
    let dark_look = FieldLook::from_theme(&dark);
    assert_eq!(dark_look.surface, dark.surface);
}

struct Host {
    default_value: Option<SharedString>,
    password: bool,
    clearable: bool,
    copyable: bool,
    counter: bool,
    max_length: Option<usize>,
    read_only: bool,
    auto_focus: bool,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    changes: Rc<RefCell<Vec<String>>>,
    clears: Rc<Cell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let changes = self.changes.clone();
        let clears = self.clears.clone();
        let bounds_rc = self.bounds.clone();

        let mut tf = TextField::new("tf-test")
            .w(px(300.))
            .label("Workspace")
            .placeholder("acme")
            .clearable(self.clearable)
            .copyable(self.copyable)
            .password(self.password)
            .counter(self.counter)
            .read_only(self.read_only)
            .auto_focus(self.auto_focus)
            .on_change(move |v, _, _| changes.borrow_mut().push(v.to_owned()))
            .on_clear(move |_, _| clears.set(clears.get() + 1));

        if let Some(dv) = self.default_value.clone() {
            tf = tf.default_value(dv);
        }
        if let Some(max) = self.max_length {
            tf = tf.max_length(max);
        }

        div()
            .p(px(16.))
            .child(tf)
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
    let (_, visual_cx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|_| init_fn());
        clone.set(Some(view.clone()));
        Root::new(view, window, cx)
    });
    visual_cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let view = holder.take().expect("harness built");
    (view, visual_cx)
}

#[gpui_kit::test]
fn clearable_escape_empties_field_and_invokes_on_clear(cx: &mut TestAppContext) {
    let bounds = Rc::new(Cell::new(None));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let clears = Rc::new(Cell::new(0));
    let (view, vcx) = mount(cx, {
        let bounds = bounds.clone();
        let changes = changes.clone();
        let clears = clears.clone();
        move || Host {
            default_value: Some("hello".into()),
            password: false,
            clearable: true,
            copyable: false,
            counter: false,
            max_length: None,
            read_only: false,
            auto_focus: true,
            bounds,
            changes,
            clears,
        }
    });

    vcx.simulate_keystrokes("escape");
    assert_eq!(changes.borrow().as_slice(), &[""]);
    assert_eq!(clears.get(), 1);

    vcx.simulate_input("abc");
    vcx.simulate_keystrokes("escape");
    assert_eq!(clears.get(), 2);
    assert_eq!(changes.borrow().last().map(String::as_str), Some(""));
    let _ = view;
}

#[gpui_kit::test]
fn password_tab_reveal_and_copy_to_clipboard(cx: &mut TestAppContext) {
    let bounds = Rc::new(Cell::new(None));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let clears = Rc::new(Cell::new(0));
    let (view, vcx) = mount(cx, {
        let bounds = bounds.clone();
        let changes = changes.clone();
        let clears = clears.clone();
        move || Host {
            default_value: Some("rk_secret_123".into()),
            password: true,
            clearable: false,
            copyable: true,
            counter: false,
            max_length: None,
            read_only: true,
            auto_focus: true,
            bounds,
            changes,
            clears,
        }
    });

    let b = bounds.get().expect("field laid out");
    // Click near the copy button (rightmost action) at center-y of the 36px box below head.
    let copy_center = gpui_kit::point(b.right() - px(18.), b.top() + px(27. + 18.));
    vcx.simulate_click(copy_center, Modifiers::none());
    vcx.run_until_parked();

    let clip = vcx.update(|_, cx| {
        cx.read_from_clipboard()
            .and_then(|c| c.text().map(|s| s.to_string()))
    });
    assert_eq!(clip.as_deref(), Some("rk_secret_123"));

    // Click reveal button just to the left of copy button.
    let reveal_center = gpui_kit::point(b.right() - px(46.), b.top() + px(27. + 18.));
    vcx.simulate_click(reveal_center, Modifiers::none());
    vcx.run_until_parked();
    let _ = view;
}

#[gpui_kit::test]
fn max_length_allows_deleting_prefilled_overflow_and_blocks_typing_past_limit(
    cx: &mut TestAppContext,
) {
    let bounds = Rc::new(Cell::new(None));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let clears = Rc::new(Cell::new(0));
    let (view, vcx) = mount(cx, {
        let bounds = bounds.clone();
        let changes = changes.clone();
        let clears = clears.clone();
        move || Host {
            default_value: Some("123456".into()),
            password: false,
            clearable: false,
            copyable: false,
            counter: true,
            max_length: Some(5),
            read_only: false,
            auto_focus: true,
            bounds,
            changes,
            clears,
        }
    });

    // Typing when over limit should be rejected (no change emitted).
    vcx.simulate_input("9");
    vcx.run_until_parked();
    assert!(changes.borrow().is_empty());

    // Deleting when over limit IS allowed (6 -> 5).
    vcx.simulate_keystrokes("backspace");
    vcx.run_until_parked();
    assert_eq!(changes.borrow().as_slice(), &["12345"]);

    // Typing again at 5/5 should be rejected.
    vcx.simulate_input("9");
    vcx.run_until_parked();
    assert_eq!(changes.borrow().as_slice(), &["12345"]);
    let _ = view;
}

#[gpui_kit::test]
fn theme_switch_updates_dark_mode_colors(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| set_mode(ThemeMode::Dark, cx));
    cx.update(|cx| {
        let dark = RiffTheme::global(cx);
        let look = FieldLook::from_theme(dark);
        assert_eq!(look.surface, dark.surface);
        assert_eq!(look.danger, dark.danger);
    });
}
