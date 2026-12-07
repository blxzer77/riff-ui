import { MetricsDashboard } from "@riff/component";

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
  .ui-md, .ui-md *, .ui-stat, .ui-stat *, .ui-tr, .ui-tr * {
    animation: none !important;
    transition: none !important;
  }
`;

// 14 deterministic days ending Mon Mar 9, 2026 (7 previous + 7 current)
const RAW = [
  [2026, 2, 24, 5420, 88, 3],
  [2026, 2, 25, 5810, 94, 2],
  [2026, 2, 26, 5290, 86, 3],
  [2026, 2, 27, 6140, 99, 2],
  [2026, 2, 28, 6920, 112, 3],
  [2026, 3, 1, 7180, 116, 4],
  [2026, 3, 2, 5940, 96, 2],
  [2026, 3, 3, 6240, 101, 2],
  [2026, 3, 4, 6580, 106, 2],
  [2026, 3, 5, 6120, 99, 3],
  [2026, 3, 6, 7040, 114, 2],
  [2026, 3, 7, 7860, 126, 3],
  [2026, 3, 8, 8120, 130, 2],
  [2026, 3, 9, 6890, 111, 2],
];

const DAYS = RAW.map(([y, m, d, revenue, orders, refunded]) => ({
  date: new Date(y, m - 1, d, 12, 0, 0),
  revenue,
  orders,
  refunded,
}));

export default function render(props) {
  if (props.variant === "narrow") {
    return (
      <div style={{ width: 560 }}>
        <MetricsDashboard
          title="Sales"
          site="Northwind Store"
          defaultRange="7d"
          defaultMetric="refunds"
          data={DAYS}
        />
      </div>
    );
  }
  return (
    <div style={{ width: 880 }}>
      <MetricsDashboard
        title="Sales"
        site="Northwind Store"
        defaultRange="7d"
        defaultMetric="revenue"
        data={DAYS}
      />
    </div>
  );
}
