use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};

use super::style::pixel_mark;
use super::{
    CollaborationStream, CollaborationStreamPin, StreamAgent, StreamAttachment,
    StreamAttachmentKind, StreamBrandLogo, StreamDetailItem, StreamDetails, StreamDraft,
    StreamFact, StreamIcon, StreamMessage, StreamMessageKind, TextSegment, infer_attachment_kind,
    middle_truncate, split_text_with_logos,
};

#[test]
fn pixel_mark_is_deterministic_symmetric_and_dense() {
    assert_eq!(pixel_mark("you"), [true; 9]);
    for id in ["researcher", "designer", "engineer", "qa-agent"] {
        let g = pixel_mark(id);
        assert_eq!(g, pixel_mark(id));
        for row in 0..3 {
            assert_eq!(
                g[row * 3],
                g[row * 3 + 2],
                "row {row} not symmetric for {id}"
            );
        }
        let lit = g.iter().filter(|&&b| b).count();
        assert!(lit >= 5, "too few lit pixels ({lit}) for {id}");
    }
}

#[test]
fn attachment_kind_detection_and_middle_truncation() {
    assert_eq!(
        infer_attachment_kind("src/components/"),
        StreamAttachmentKind::Folder
    );
    assert_eq!(
        infer_attachment_kind("metrics.csv"),
        StreamAttachmentKind::Table
    );
    assert_eq!(
        infer_attachment_kind("Q3-report.XLSX"),
        StreamAttachmentKind::Table
    );
    assert_eq!(
        infer_attachment_kind("notes.md"),
        StreamAttachmentKind::File
    );

    let short = "metrics.csv";
    assert_eq!(middle_truncate(short, 40), short);

    let long = "packages/checkout/migrations/2026_12_07_add_webhook_retry_idx.sql";
    let trunc = middle_truncate(long, 40);
    assert_eq!(trunc.chars().count(), 40);
    assert!(trunc.contains('\u{2026}'));

    let link = StreamAttachment::new(
        "https://docs.example.com/very/long/path/to/streaming/webhooks/reference",
    )
    .kind(StreamAttachmentKind::Link);
    assert_eq!(link.display_label(), link.label.as_ref());
}

#[test]
fn split_text_with_logos_respects_word_boundaries() {
    let logos = vec![
        (SharedString::from("Notion"), StreamBrandLogo::Notion),
        (SharedString::from("Figma"), StreamBrandLogo::Figma),
    ];
    let segs = split_text_with_logos("Sync Notion and Figma specs (not Notionable)", &logos);
    assert_eq!(
        segs,
        vec![
            TextSegment::Text("Sync ".into()),
            TextSegment::Logo {
                name: "Notion".into(),
                brand: StreamBrandLogo::Notion,
            },
            TextSegment::Text(" and ".into()),
            TextSegment::Logo {
                name: "Figma".into(),
                brand: StreamBrandLogo::Figma,
            },
            TextSegment::Text(" specs (not Notionable)".into()),
        ]
    );
}

struct Host {
    draft: Option<SharedString>,
    sent: Rc<RefCell<Vec<StreamDraft>>>,
    selected_log: Rc<RefCell<Vec<Option<String>>>>,
    focus_log: Rc<RefCell<Vec<Option<String>>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let sent = self.sent.clone();
        let selected_log = self.selected_log.clone();
        let focus_log = self.focus_log.clone();

        let agents = vec![
            StreamAgent::new("researcher", "Researcher").model("claude-sonnet-4"),
            StreamAgent::new("designer", "Designer").model("gpt-4.1"),
        ];

        let messages = vec![
            StreamMessage::new(
                "m1",
                "researcher",
                ["designer"],
                StreamMessageKind::Handoff,
                "Synced Notion brief with benchmark CSV.",
            )
            .at("10:02")
            .attachments([StreamAttachment::new("benchmarks.csv")
                .preview("endpoint,p99_ms\ncheckout,42\nwebhook,19")
                .meta("2 rows")])
            .details(
                StreamDetails::new()
                    .facts([StreamFact::new("Tokens", "1.4k")])
                    .items([StreamDetailItem::new("Read Notion brief")
                        .detail("4 pages")
                        .icon(StreamIcon::Brand(StreamBrandLogo::Notion))]),
            ),
            StreamMessage::new(
                "m2",
                "designer",
                ["you"],
                StreamMessageKind::Question,
                "Should we keep the compact header on mobile?",
            )
            .at("10:04"),
        ];

        div().p(px(16.)).child(
            CollaborationStream::new("crs-test", agents, messages)
                .w(px(620.))
                .logos([("Notion", StreamBrandLogo::Notion)])
                .pin(CollaborationStreamPin {
                    freeze: Some(Duration::ZERO),
                    draft: self.draft.clone(),
                    ..Default::default()
                })
                .on_send(move |draft, _, _| sent.borrow_mut().push(draft.clone()))
                .on_select(move |id, _, _| {
                    selected_log.borrow_mut().push(id.map(ToOwned::to_owned));
                })
                .on_focus_agent(move |id, _, _| {
                    focus_log.borrow_mut().push(id.map(ToOwned::to_owned));
                }),
        )
    }
}

#[gpui_kit::test]
fn tabs_selection_and_reply_bar_work(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let selected_log = Rc::new(RefCell::new(Vec::new()));
    let focus_log = Rc::new(RefCell::new(Vec::new()));

    let (_view, vcx) = cx.add_window_view(|_, _| Host {
        draft: None,
        sent: Rc::new(RefCell::new(Vec::new())),
        selected_log: selected_log.clone(),
        focus_log: focus_log.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Click Designer filter tab -> focus_agent fires
    let tab_b = vcx.update(|w, _| w.find_by_label("Designer").bounds());
    vcx.simulate_click(tab_b.center(), Modifiers::none());
    vcx.refresh().expect("after designer tab");
    assert_eq!(
        focus_log.borrow().as_slice(),
        &[Some("designer".to_owned())]
    );

    // Click Everyone tab -> resets focus_agent to None
    let all_b = vcx.update(|w, _| w.find_by_label("Everyone").bounds());
    vcx.simulate_click(all_b.center(), Modifiers::none());
    vcx.refresh().expect("after everyone tab");
    assert_eq!(
        focus_log.borrow().as_slice(),
        &[Some("designer".to_owned()), None]
    );

    // Click Researcher message -> selects m1
    let msg_b = vcx.update(|w, _| w.find_by_label("Message from Researcher").bounds());
    vcx.simulate_click(msg_b.center(), Modifiers::none());
    vcx.refresh().expect("after select");
    assert_eq!(selected_log.borrow().as_slice(), &[Some("m1".to_owned())]);

    // Click Reply button on Designer question -> opens draft reply bar
    let reply_b = vcx.update(|w, _| w.find_by_label("Reply to Designer").bounds());
    vcx.simulate_click(reply_b.center(), Modifiers::none());
    vcx.refresh().expect("reply bar open");

    let cancel_b = vcx.update(|w, _| w.find_by_label("Cancel reply").bounds());
    vcx.simulate_click(cancel_b.center(), Modifiers::none());
    vcx.refresh().expect("reply bar closed");
}

#[gpui_kit::test]
fn attachment_preview_modal_opens_and_closes(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (_view, vcx) = cx.add_window_view(|_, _| Host {
        draft: None,
        sent: Rc::new(RefCell::new(Vec::new())),
        selected_log: Rc::new(RefCell::new(Vec::new())),
        focus_log: Rc::new(RefCell::new(Vec::new())),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    let att_b = vcx.update(|w, _| w.find_by_label("Preview benchmarks.csv").bounds());
    vcx.simulate_click(att_b.center(), Modifiers::none());
    vcx.refresh().expect("preview modal open");

    let close_b = vcx.update(|w, _| w.find_by_label("Close preview").bounds());
    vcx.simulate_click(close_b.center(), Modifiers::none());
    vcx.refresh().expect("preview modal closed");
}

#[gpui_kit::test]
fn mention_picker_and_send_fire_on_send(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let sent = Rc::new(RefCell::new(Vec::new()));
    let (_view, vcx) = cx.add_window_view(|_, _| Host {
        draft: Some("Yes, keep the compact header.".into()),
        sent: sent.clone(),
        selected_log: Rc::new(RefCell::new(Vec::new())),
        focus_log: Rc::new(RefCell::new(Vec::new())),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Open mention menu and pick Designer
    let at_b = vcx.update(|w, _| w.find_by_label("Mention agent").bounds());
    vcx.simulate_click(at_b.center(), Modifiers::none());
    vcx.refresh().expect("mention open");

    let pick_b = vcx.update(|w, _| w.find_by_label("Mention Designer").bounds());
    vcx.simulate_click(pick_b.center(), Modifiers::none());
    vcx.refresh().expect("mention picked");

    // Click Send message
    let send_b = vcx.update(|w, _| w.find_by_label("Send message").bounds());
    vcx.simulate_click(send_b.center(), Modifiers::none());
    vcx.refresh().expect("sent");

    assert_eq!(sent.borrow().len(), 1);
    assert_eq!(
        sent.borrow()[0].text.as_ref(),
        "Yes, keep the compact header."
    );
    assert_eq!(sent.borrow()[0].to, vec![SharedString::from("designer")]);
}
