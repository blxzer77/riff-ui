import { TrendChart } from "@riff/component";

if (typeof window !== "undefined") {
  const orig = window.matchMedia.bind(window);
  window.matchMedia = (q) =>
    q.includes("prefers-reduced-motion")
      ? {
          matches: true,
          media: q,
          onchange: null,
          addListener() {},
          removeListener() {},
          addEventListener() {},
          removeEventListener() {},
          dispatchEvent: () => false,
        }
      : orig(q);
}

export const freezeCss = `
  .ui-tr, .ui-tr * {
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
  { label: "This week", values: [412, 455, 398, 470, 520, 488, 540] },
  { label: "Last week", values: [356, 380, 371, 390, 410, 395, 425], previous: true },
];
const fmtUsd = (n) => (Math.abs(n) >= 1e3 ? `$${+(n / 1e3).toFixed(1)}k` : `$${Math.round(n)}`);

export default function render(props) {
  if (props.variant === "sparkline") {
    return (
      <div style={{ width: 220 }}>
        <TrendChart
          variant="sparkline"
          label="Spend per day"
          labels={LABELS}
          series={[{ label: "Spend", values: SERIES[0].values }]}
          format={fmtUsd}
          defaultIndex={props.default_index}
        />
      </div>
    );
  }
  if (props.variant === "empty") {
    return (
      <div style={{ width: 260 }}>
        <TrendChart
          variant="line"
          label="Spend per day"
          labels={LABELS}
          series={[{ label: "Spend", values: [] }]}
          format={fmtUsd}
        />
      </div>
    );
  }
  return (
    <div style={{ width: 420 }}>
      <TrendChart
        variant={props.variant}
        label="Spend per day"
        labels={LABELS}
        tooltipLabels={TOOLTIP_LABELS}
        series={SERIES}
        format={fmtUsd}
        defaultIndex={props.default_index}
      />
    </div>
  );
}
