import { KPIChart } from "@riff/component";

export const freezeCss = `
  .ui-kpi, .ui-kpi * {
    animation: none !important;
    transition: none !important;
  }
`;

const LABELS = ["Mar 3", "Mar 4", "Mar 5", "Mar 6", "Mar 7", "Mar 8", "Mar 9"];
const TOOLTIP_LABELS = [
  "Mon, Mar 3",
  "Tue, Mar 4",
  "Wed, Mar 5",
  "Thu, Mar 6",
  "Fri, Mar 7",
  "Sat, Mar 8",
  "Sun, Mar 9",
];
const SERIES = [
  { label: "Organic", color: "#4fb0fe", values: [4200, 4700, 3900, 4600, 5400, 5100, 5900] },
  { label: "Paid ads", color: "#ee3e9e", values: [3600, 3300, 4400, 4800, 4000, 4500, 4200] },
  { label: "Referral", color: "#a651f0", values: [1800, 2300, 2000, 1500, 2400, 2200, 2700] },
];
const FMT = (n) => (n >= 1000 ? `$${+(n / 1000).toFixed(1)}k` : `$${Math.round(n)}`);

export default function render(props) {
  if (props.variant === "empty") {
    return (
      <div style={{ width: 420 }}>
        <KPIChart
          title="Revenue"
          value="$0"
          delta={0}
          labels={LABELS}
          series={[]}
          footer="Waiting for first event"
        />
      </div>
    );
  }
  return (
    <div style={{ width: 420 }}>
      <KPIChart
        title="Revenue"
        value="$96.4k"
        delta={7900}
        format={FMT}
        labels={LABELS}
        tooltipLabels={TOOLTIP_LABELS}
        series={SERIES}
        defaultIndex={props.default_index}
        footer="Top 3 channels"
      />
    </div>
  );
}
