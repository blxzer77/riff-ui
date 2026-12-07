import { StatCard } from "@riff/component";
import { Icon } from "@riff/gallery";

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
  .ui-stat, .ui-stat *, .ui-stat *::before, .ui-stat *::after {
    animation: none !important;
    transition: none !important;
  }
`;

// Minimal static sparkline matching TrendChart(variant="sparkline", height=40)
// geometry so both reference and GPUI (which renders real TrendChart) align.
function Spark({ values, id }) {
  const min = Math.min(...values);
  const max = Math.max(...values);
  const n = values.length;
  const pts = values.map((v, i) => [
    n > 1 ? (i / (n - 1)) * 100 : 50,
    max === min ? 50 : 10 + ((max - v) / (max - min)) * 80,
  ]);
  const line = pts.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(2)},${y.toFixed(2)}`).join("");
  const area = `${line}L${pts[pts.length - 1][0].toFixed(2)},100L${pts[0][0].toFixed(2)},100Z`;
  return (
    <div style={{ position: "relative", width: "100%", height: 40 }}>
      <svg
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        style={{ position: "absolute", inset: 0, width: "100%", height: "100%", overflow: "visible" }}
      >
        <defs>
          <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="var(--riff-blue, #0190fe)" stopOpacity="0.16" />
            <stop offset="1" stopColor="var(--riff-blue, #0190fe)" stopOpacity="0" />
          </linearGradient>
        </defs>
        <path d={area} fill={`url(#${id})`} />
        <path
          d={line}
          fill="none"
          stroke="var(--riff-blue, #0190fe)"
          strokeWidth="2"
          strokeLinecap="round"
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
        />
      </svg>
    </div>
  );
}

const SPEND_VALS = [412, 455, 398, 470, 520, 488, 540];
const LATENCY_VALS = [1.42, 1.38, 1.34, 1.31, 1.28, 1.25, 1.24];
const TOKEN_VALS = [31, 35, 33, 38, 41, 39, 44];

export default function render(props) {
  switch (props.variant) {
    case "spend":
      return (
        <div style={{ width: 260 }}>
          <StatCard
            label="Spend"
            icon={<Icon name="activity" size={16} />}
            value={2741}
            format={(n) => `$${(n / 1000).toFixed(1)}k`}
            change={16.5}
            changeLabel="vs last week"
            chart={<Spark values={SPEND_VALS} id="sp-spend" />}
          />
        </div>
      );
    case "latency":
      return (
        <div style={{ width: 260 }}>
          <StatCard
            label="Avg. latency"
            value={1.24}
            format={(n) => `${n.toFixed(2)}s`}
            change={-6.1}
            changeLabel="vs last week"
            lowerIsBetter={true}
            chart={<Spark values={LATENCY_VALS} id="sp-lat" />}
          />
        </div>
      );
    case "dimmed":
      return (
        <div style={{ width: 260 }}>
          <StatCard
            label="Error rate"
            value={0.42}
            format={(n) => `${n.toFixed(2)}%`}
            change={12.3}
            changeLabel="vs last week"
            lowerIsBetter={true}
            selected={false}
          />
        </div>
      );
    case "inline":
      return (
        <div style={{ width: 320 }}>
          <StatCard
            layout="inline"
            label="Tokens"
            value={257700000}
            change={8.2}
            changeLabel="vs last week"
            chart={<Spark values={TOKEN_VALS} id="sp-tok" />}
          />
        </div>
      );
    case "loading":
      return (
        <div style={{ width: 260 }}>
          <StatCard label="Spend" value={0} change={0} changeLabel="vs last week" loading={true} />
        </div>
      );
    default:
      return (
        <div style={{ width: 260 }}>
          <StatCard
            label="Active seats"
            value="1,284"
            change={0}
            changeLabel="vs last month"
            footer="92% of plan limit"
          />
        </div>
      );
  }
}
