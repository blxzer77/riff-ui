//! UsageMeter: story cells matching `stories/usage-meter.json` plus a live demo.

use gpui_kit::*;
use riff_ui::civil::CivilDate;
use riff_ui::theme::RiffTheme;
use riff_ui::usage_meter::{
    UsageCategory, UsageDay, UsageLimit, UsageMeter, UsagePeriod, UsageState,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "title",
    "plan",
    "resetAt",
    "total",
    "unit",
    "warnAt",
    "upgradeLabel",
    "topUpLabel",
    "periods",
    "defaultPeriod",
    "used",
    "daily",
    "limits",
];

fn parse_civil_iso(s: &str) -> Result<CivilDate, String> {
    let date_part = s.split('T').next().unwrap_or(s);
    CivilDate::parse_iso(date_part).ok_or_else(|| format!("invalid ISO date {s:?}"))
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let total = props
        .f32("total")
        .ok_or_else(|| "missing total prop".to_owned())? as f64;
    let raw_used = props
        .objects("used")
        .ok_or_else(|| "missing used prop".to_owned())?;
    let mut used = Vec::with_capacity(raw_used.len());
    for u in raw_used {
        let label = u
            .str("label")
            .ok_or_else(|| "used item missing label".to_owned())?;
        let value = u.f32("value").unwrap_or(0.) as f64;
        used.push(UsageCategory::new(label.to_owned(), value));
    }

    let mut um = UsageMeter::new(SharedString::from(format!("story-um-{id}")), total, used);

    if let Some(title) = props.str("title") {
        um = um.title(title.to_owned());
    }
    if let Some(plan) = props.str("plan") {
        um = um.plan(plan.to_owned());
    }
    if let Some(unit) = props.str("unit") {
        um = um.unit(unit.to_owned());
    }
    if let Some(warn_at) = props.f32("warnAt") {
        um = um.warn_at(warn_at as f64);
    }
    if let Some(lbl) = props.str("upgradeLabel") {
        um = um.upgrade_label(lbl.to_owned());
    }
    if let Some(lbl) = props.str("topUpLabel") {
        um = um.top_up_label(lbl.to_owned());
    }
    if let Some(reset_at) = props.str("resetAt") {
        um = um.reset_at(parse_civil_iso(reset_at)?);
    }
    if let Some(raw_periods) = props.objects("periods") {
        let mut periods = Vec::with_capacity(raw_periods.len());
        for p in raw_periods {
            let pid = p.str("id").ok_or_else(|| "period missing id".to_owned())?;
            let label = p.str("label").unwrap_or("");
            periods.push(UsagePeriod::new(pid.to_owned(), label.to_owned()));
        }
        um = um.periods(periods);
    }
    if let Some(dp) = props.str("defaultPeriod") {
        um = um.default_period(dp.to_owned());
    }
    if let Some(raw_daily) = props.objects("daily") {
        let mut daily = Vec::with_capacity(raw_daily.len());
        for d in raw_daily {
            let label = d.str("label").unwrap_or("");
            let value = d.f32("value").map(|v| v as f64);
            daily.push(UsageDay::new(label.to_owned(), value));
        }
        um = um.daily(daily);
    }
    if let Some(raw_limits) = props.objects("limits") {
        let mut limits = Vec::with_capacity(raw_limits.len());
        for l in raw_limits {
            let label = l.str("label").unwrap_or("");
            let used_v = l.f32("used").unwrap_or(0.) as f64;
            let total_v = l.f32("total").map(|v| v as f64);
            let mut lim = UsageLimit::new(label.to_owned(), used_v, total_v);
            if let Some(u) = l.str("unit") {
                lim = lim.unit(u.to_owned());
            }
            if let Some(dec) = l.i64("decimals") {
                lim = lim.decimals(dec.max(0) as usize);
            }
            limits.push(lim);
        }
        um = um.limits(limits);
    }
    if let Some(w) = props.f32("width") {
        um = um.w(px(w));
    }

    Ok(um.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    period: SharedString,
    last_event: String,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            period: "month".into(),
            last_event: "Hover bars, legend rows, or switch periods".to_owned(),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak_p = cx.entity().downgrade();
        let weak_u = cx.entity().downgrade();
        let last_event = self.last_event.clone();

        let (used, limits, daily) = match self.period.as_ref() {
            "last" => (
                vec![
                    UsageCategory::new("Chat", 5210.),
                    UsageCategory::new("Search", 2140.),
                    UsageCategory::new("Image", 1690.),
                    UsageCategory::new("API", 960.),
                ],
                vec![
                    UsageLimit::new("Seats", 10., Some(10.)),
                    UsageLimit::new("Storage", 4.6, Some(5.)).unit("GB"),
                    UsageLimit::new("Projects", 12., None),
                ],
                vec![
                    UsageDay::new("Sep 1", Some(420.)),
                    UsageDay::new("Sep 5", Some(510.)),
                    UsageDay::new("Sep 10", Some(620.)),
                    UsageDay::new("Sep 15", Some(580.)),
                    UsageDay::new("Sep 20", Some(690.)),
                    UsageDay::new("Sep 25", Some(740.)),
                    UsageDay::new("Sep 30", Some(640.)),
                ],
            ),
            "7d" => (
                vec![
                    UsageCategory::new("Chat", 1180.),
                    UsageCategory::new("Search", 520.),
                    UsageCategory::new("API", 240.),
                ],
                vec![
                    UsageLimit::new("Seats", 8., Some(10.)),
                    UsageLimit::new("Storage", 3.2, Some(5.)).unit("GB"),
                    UsageLimit::new("Projects", 12., None),
                ],
                vec![
                    UsageDay::new("Mon", Some(260.)),
                    UsageDay::new("Tue", Some(340.)),
                    UsageDay::new("Wed", Some(310.)),
                    UsageDay::new("Thu", Some(420.)),
                    UsageDay::new("Fri", Some(380.)),
                    UsageDay::new("Sat", Some(230.)),
                    UsageDay::new("Sun", None),
                ],
            ),
            _ => (
                vec![
                    UsageCategory::new("Chat", 3980.),
                    UsageCategory::new("Search", 1640.),
                    UsageCategory::new("Image", 1120.),
                    UsageCategory::new("API", 680.),
                ],
                vec![
                    UsageLimit::new("Seats", 8., Some(10.)),
                    UsageLimit::new("Storage", 3.2, Some(5.)).unit("GB"),
                    UsageLimit::new("Projects", 12., None),
                ],
                vec![
                    UsageDay::new("Oct 1", Some(310.)),
                    UsageDay::new("Oct 2", Some(420.)),
                    UsageDay::new("Oct 3", Some(390.)),
                    UsageDay::new("Oct 4", Some(180.)),
                    UsageDay::new("Oct 5", Some(210.)),
                    UsageDay::new("Oct 6", Some(460.)),
                    UsageDay::new("Oct 7", Some(520.)),
                    UsageDay::new("Oct 8", Some(490.)),
                    UsageDay::new("Oct 9", Some(610.)),
                    UsageDay::new("Oct 10", Some(540.)),
                    UsageDay::new("Oct 11", None),
                    UsageDay::new("Oct 12", None),
                ],
            ),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                UsageMeter::new("demo-usage-meter", 10_000., used)
                    .title("Acme AI")
                    .plan("Pro plan")
                    .reset_at(CivilDate::new(2027, 6, 1).unwrap())
                    .periods(vec![
                        UsagePeriod::new("month", "This month"),
                        UsagePeriod::new("last", "Last month"),
                        UsagePeriod::new("7d", "7 days"),
                    ])
                    .period(self.period.clone())
                    .on_period_change(move |pid, _, cx| {
                        let next = pid.clone();
                        let _ = weak_p.update(cx, |this, cx| {
                            this.period = next.clone();
                            this.last_event = format!("Switched period to {next}");
                            cx.notify();
                        });
                    })
                    .daily(daily)
                    .limits(limits)
                    .on_upgrade(move |st, _, cx| {
                        let label = match st {
                            UsageState::Ok => "ok -> Upgrade",
                            UsageState::Warn => "warn -> Add credits",
                            UsageState::Limit => "limit -> Add credits",
                        };
                        let _ = weak_u.update(cx, |this, cx| {
                            this.last_event = format!("Action clicked ({label})");
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(last_event),
            )
    }
}
