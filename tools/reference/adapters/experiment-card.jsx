import { ExperimentCard } from "@riff/component";

export const freezeCss = `
  .ui-xc, .ui-xc * {
    animation: none !important;
    transition: none !important;
  }
`;

const METRICS = [
  { id: "conversion", label: "Conversion", format: (n) => `${n.toFixed(1)}%` },
  { id: "revenue", label: "Revenue", format: (n) => `$${n.toFixed(2)}` },
  { id: "bounce", label: "Bounce", format: (n) => `${n.toFixed(1)}%`, lowerIsBetter: true },
];

const VARIANTS = [
  {
    id: "a",
    key: "A",
    name: "Start free trial",
    control: true,
    visitors: 4790,
    values: { conversion: 4.2, revenue: 18.4, bounce: 41.3 },
  },
  {
    id: "b",
    key: "B",
    name: "Try it free",
    visitors: 4812,
    values: { conversion: 4.7, revenue: 19.1, bounce: 38.2 },
    confidence: { conversion: 96, revenue: 81, bounce: 93 },
  },
  {
    id: "c",
    key: "C",
    name: "Get started – $0",
    visitors: 4755,
    values: { conversion: 4.0, revenue: 21.6, bounce: 43.9 },
    confidence: { conversion: 62, revenue: 97, bounce: 71 },
  },
];

export default function render(props) {
  return (
    <div style={{ width: 340 }}>
      <ExperimentCard
        title="Signup button copy"
        status={{ label: "Running", tone: "green" }}
        note="Day 9 of 14"
        metrics={METRICS}
        variants={VARIANTS}
        winner={props.winner ?? null}
        action={{ label: (v) => `Ship ${v.key}`, onClick: () => {} }}
        open={!!props.open}
        trigger="click"
      />
    </div>
  );
}
