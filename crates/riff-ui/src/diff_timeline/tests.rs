use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

use super::{
    DiffAgent, DiffEdit, DiffFileKind, DiffLine, DiffTimeline, DiffTimelinePin, default_duration,
    file_kind, fmt_axis_y, fmt_brief, fmt_full, fmt_time, pixel_mark, smoothstep, x_step, y_scale,
};

#[test]
fn time_and_count_formatters_match_spec() {
    assert_eq!(fmt_time(0.0), "0:00");
    assert_eq!(fmt_time(-3.0), "0:00");
    assert_eq!(fmt_time(5.4), "0:05");
    assert_eq!(fmt_time(125.6), "2:06");

    assert_eq!(fmt_full(1420, '+'), "+1,420");
    assert_eq!(fmt_full(38, '\u{2212}'), "\u{2212}38");

    assert_eq!(fmt_brief(840, '+'), "+840");
    assert_eq!(fmt_brief(1200, '+'), "+1.2k");
    assert_eq!(fmt_brief(2000, '+'), "+2k");
    assert_eq!(fmt_brief(12_400, '\u{2212}'), "\u{2212}12k");

    assert_eq!(fmt_axis_y(0.0, true), "0");
    assert_eq!(fmt_axis_y(2500.0, true), "2.5k");
    assert_eq!(fmt_axis_y(2500.0, false), "2,500");
    assert_eq!(fmt_axis_y(12_000.0, false), "12k");
    assert_eq!(fmt_axis_y(120_000.0, true), "120k");
}

#[test]
fn scales_duration_and_smoothstep_match_spec() {
    assert_eq!(y_scale(0.0), (10.0, 4));
    assert_eq!(y_scale(150.0), (50.0, 4));
    assert_eq!(y_scale(100.0), (50.0, 3));

    assert_eq!(x_step(60.0), 15.0);
    assert_eq!(x_step(120.0), 30.0);
    assert_eq!(x_step(240.0), 60.0);
    assert_eq!(x_step(100_000.0), 14_400.0);

    let edits = vec![
        DiffEdit::new(12.0, "src/a.ts", 20, 4),
        DiffEdit::new(110.0, "src/b.ts", 35, 10),
    ];
    assert_eq!(default_duration(&edits), 120.0);
    assert_eq!(default_duration(&[]), 60.0);

    assert_eq!(smoothstep(-1.0), 0.0);
    assert_eq!(smoothstep(0.5), 0.5);
    assert_eq!(smoothstep(2.0), 1.0);
}

#[test]
fn pixel_mark_is_deterministic_symmetric_and_has_at_least_five_cells() {
    for id in ["agent-alpha", "repo-bot", "planner-7", ""] {
        let g1 = pixel_mark(id);
        let g2 = pixel_mark(id);
        assert_eq!(g1, g2);
        let lit = g1.iter().filter(|&&b| b).count();
        assert!(lit >= 5, "id={id:?} lit={lit}");
        for row in 0..3 {
            assert_eq!(g1[row * 3], g1[row * 3 + 2]);
        }
    }
}

#[test]
fn file_kind_classifies_extensions() {
    assert_eq!(file_kind("data/metrics.csv"), DiffFileKind::Sheet);
    assert_eq!(file_kind("assets/logo.svg"), DiffFileKind::Image);
    assert_eq!(file_kind("src/auth/verify.tsx"), DiffFileKind::Code);
    assert_eq!(file_kind("docs/guide.md"), DiffFileKind::Doc);
    assert_eq!(file_kind("Makefile"), DiffFileKind::Folder);
}

fn press_key(vcx: &mut VisualTestContext, key: &str) {
    let ks = vcx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    vcx.simulate_event(KeyDownEvent {
        keystroke: ks.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    vcx.simulate_event(KeyUpEvent { keystroke: ks });
    vcx.refresh().expect("redraw after key");
}

struct Host {
    live: bool,
    elapsed: Option<f64>,
    empty: bool,
    width: f32,
    inspected: Rc<RefCell<Vec<Option<usize>>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = self.inspected.clone();
        let edits = if self.empty {
            Vec::new()
        } else {
            vec![
                DiffEdit::new(14.0, "src/auth/verify.ts", 48, 12).diff([
                    DiffLine::ctx("export function verifyToken(raw: string) {"),
                    DiffLine::del("  return decodeLegacy(raw);"),
                    DiffLine::add("  return verifyHmacV2(raw, config.secret);"),
                ]),
                DiffEdit::new(42.0, "src/auth/verify.ts", 18, 4),
                DiffEdit::new(68.0, "assets/badge.png", 0, 0),
                DiffEdit::new(105.0, "docs/migration.md", 60, 5),
            ]
        };

        let mut el = DiffTimeline::new(
            "dtl-test",
            DiffAgent::new("repo-agent", "Repo agent"),
            edits,
        )
        .context("PR #214")
        .live(self.live)
        .w(px(self.width))
        .pin(DiffTimelinePin {
            freeze: Some(Duration::ZERO),
            ..Default::default()
        })
        .on_inspect(move |idx, _, _| {
            log.borrow_mut().push(idx);
        });

        if let Some(t) = self.elapsed {
            el = el.elapsed(t);
        }

        div().p(px(16.)).child(el)
    }
}

#[gpui_kit::test]
fn plot_click_transfers_focus_and_keyboard_steps_through_edits(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let inspected = Rc::new(RefCell::new(Vec::new()));
    let log = inspected.clone();

    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        live: false,
        elapsed: None,
        empty: false,
        width: 560.0,
        inspected: log,
    });
    vcx.update(|w, _| w.activate_window());
    vcx.refresh().expect("initial draw");

    let plot_b = vcx.update(|w, _| w.find_by_label("Diff timeline chart").bounds());
    vcx.simulate_mouse_down(plot_b.center(), MouseButton::Left, Modifiers::none());
    vcx.refresh().expect("after click");
    assert!(inspected.borrow().last().copied().flatten().is_some());

    // Keyboard Home -> index 0, Right -> index 1, End -> index 3, Escape -> None
    press_key(vcx, "home");
    assert_eq!(inspected.borrow().last().copied(), Some(Some(0)));
    let tip = vcx.update(|w, _| w.find_by_label("Edit tooltip: src/auth/verify.ts").bounds());
    assert!(tip.size.width > px(200.));

    press_key(vcx, "right");
    assert_eq!(inspected.borrow().last().copied(), Some(Some(1)));

    press_key(vcx, "end");
    assert_eq!(inspected.borrow().last().copied(), Some(Some(3)));
    let _ = vcx.update(|w, _| w.find_by_label("Edit tooltip: docs/migration.md").bounds());

    press_key(vcx, "escape");
    assert_eq!(inspected.borrow().last().copied(), Some(None));
}

#[gpui_kit::test]
fn live_elapsed_narrow_and_empty_states_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (_, vcx_live) = cx.add_window_view(|_, _| Host {
        live: true,
        elapsed: Some(50.0),
        empty: false,
        width: 560.0,
        inspected: Rc::new(RefCell::new(Vec::new())),
    });
    vcx_live.refresh().expect("live partial elapsed draws");
    let _ = vcx_live.update(|w, _| w.find_by_label("src/auth/verify.ts").bounds());

    let (_, vcx_narrow) = cx.add_window_view(|_, _| Host {
        live: false,
        elapsed: None,
        empty: false,
        width: 380.0,
        inspected: Rc::new(RefCell::new(Vec::new())),
    });
    vcx_narrow.refresh().expect("narrow draws");

    let (_, vcx_empty) = cx.add_window_view(|_, _| Host {
        live: true,
        elapsed: None,
        empty: true,
        width: 560.0,
        inspected: Rc::new(RefCell::new(Vec::new())),
    });
    vcx_empty.refresh().expect("empty live draws");
}
