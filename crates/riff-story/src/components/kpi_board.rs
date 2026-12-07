//! KPI Board: story cell + interactive demo.

use gpui_kit::*;
use riff_ui::kpi_board::{
    KpiAction, KpiBoard, KpiBoardData, KpiFocus, KpiOption, KpiOverview, KpiOverviewSeries,
    KpiStatItem, KpiStatKind,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

const LABELS_7: [&str; 7] = [
    "6 Oct", "7 Oct", "8 Oct", "9 Oct", "10 Oct", "11 Oct", "Today",
];
const LABELS_30: [&str; 10] = [
    "13 Sep", "16 Sep", "19 Sep", "22 Sep", "25 Sep", "28 Sep", "1 Oct", "4 Oct", "7 Oct", "Today",
];

fn build_board(id: &str) -> KpiBoard {
    let data_7 = KpiBoardData {
        stats: vec![
            KpiStatItem::new(
                "revenue",
                "Total revenue",
                KpiStatKind::Money,
                LABELS_7,
                [148., 162., 155., 179., 192., 184., 210.],
                1090.,
            ),
            KpiStatItem::new(
                "emails",
                "Emails sent",
                KpiStatKind::Count,
                LABELS_7,
                [1520., 1680., 1490., 1740., 1810., 1620., 1890.],
                11100.,
            ),
            KpiStatItem::new(
                "refunds",
                "Refunds",
                KpiStatKind::Count,
                LABELS_7,
                [5., 4., 6., 3., 4., 2., 3.],
                34.,
            )
            .lower_is_better(true),
        ],
        overview: KpiOverview::new(
            "Sales overview",
            LABELS_7,
            [122., 138., 131., 154., 169., 160., 185.],
            [104., 112., 108., 119., 126., 121., 134.],
        )
        .segment(
            "pro",
            KpiOverviewSeries::new(
                [78., 88., 84., 98., 108., 102., 118.],
                [66., 72., 69., 76., 80., 77., 86.],
            ),
        ),
        focus: KpiFocus::new(
            "Pro license",
            "Licenses sold",
            LABELS_7,
            [18., 22., 19., 25., 29., 26., 31.],
            152.,
        )
        .note("One-time")
        .unit("licenses"),
    };

    let data_30 = KpiBoardData {
        stats: vec![
            KpiStatItem::new(
                "revenue",
                "Total revenue",
                KpiStatKind::Money,
                LABELS_30,
                [420., 465., 448., 512., 540., 525., 588., 610., 594., 648.],
                4520.,
            ),
            KpiStatItem::new(
                "emails",
                "Emails sent",
                KpiStatKind::Count,
                LABELS_30,
                [
                    4120., 4480., 4390., 4620., 4810., 4590., 4920., 5140., 4980., 5260.,
                ],
                44100.,
            ),
            KpiStatItem::new(
                "refunds",
                "Refunds",
                KpiStatKind::Count,
                LABELS_30,
                [14., 12., 15., 11., 10., 12., 9., 8., 9., 7.],
                132.,
            )
            .lower_is_better(true),
        ],
        overview: KpiOverview::new(
            "Sales overview",
            LABELS_30,
            [340., 382., 368., 415., 442., 428., 476., 504., 492., 540.],
            [288., 304., 296., 318., 336., 329., 352., 368., 358., 384.],
        )
        .segment(
            "pro",
            KpiOverviewSeries::new(
                [218., 244., 236., 266., 282., 274., 304., 322., 314., 346.],
                [184., 194., 189., 204., 215., 210., 225., 236., 229., 246.],
            ),
        ),
        focus: KpiFocus::new(
            "Pro license",
            "Licenses sold",
            LABELS_30,
            [54., 62., 58., 71., 78., 74., 83., 88., 84., 92.],
            664.,
        )
        .note("One-time")
        .unit("licenses"),
    };

    KpiBoard::new(SharedString::from(id.to_owned()))
        .title("Dashboard")
        .ranges([
            KpiOption::new("7d", "Last 7 days"),
            KpiOption::new("30d", "Last 30 days"),
        ])
        .default_range("30d")
        .segments([
            KpiOption::new("all", "All items"),
            KpiOption::new("pro", "Pro"),
        ])
        .default_segment("all")
        .range_data("7d", data_7)
        .range_data("30d", data_30)
        .compare_label("vs. last period")
        .setup(KpiAction::new("Set up", |_, _| {}))
        .action(KpiAction::new("See full analytics", |_, _| {}))
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    match props.str("variant").unwrap_or("default") {
        "default" => Ok(div()
            .w(px(920.))
            .child(build_board(&format!("story-{id}")))
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(960.)).child(build_board("kb-demo"))
    }
}
