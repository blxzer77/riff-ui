import { CompactBreakdown } from "@riff/component";

// CompactBreakdown starts rolling numbers at 0 via rAF unless reduced-motion is on.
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
  .ui-cb, .ui-cb * {
    animation: none !important;
    transition: none !important;
  }
`;

const PERIODS = [
  { id: "7d", label: "7d" },
  { id: "30d", label: "30d" },
  { id: "90d", label: "90d" },
];

const REVENUE_ITEMS = [
  { label: "Direct", value: 4820 },
  { label: "Organic search", value: 3910 },
  { label: "Referrals", value: 2240 },
  { label: "Social", value: 1680 },
  { label: "Email", value: 940 },
];

const TICKET_ITEMS = [
  { id: "urgent", label: "Urgent", value: 12, color: "#e5484d" },
  { id: "high", label: "High", value: 34, color: "#f59e0b" },
  { id: "normal", label: "Normal", value: 96, color: "#a8a8ae" },
];

export default function render(props) {
  if (props.variant === "tickets") {
    return (
      <div style={{ width: 340 }}>
        <CompactBreakdown
          title="Tickets by priority"
          items={TICKET_ITEMS}
          delta={-3.2}
          totalLabel="Open tickets"
        />
      </div>
    );
  }
  return (
    <div style={{ width: 340 }}>
      <CompactBreakdown
        title="Revenue by channel"
        periods={PERIODS}
        period="7d"
        items={REVENUE_ITEMS}
        delta={12.4}
        format={(n) => `$${Math.round(n).toLocaleString("en-US")}`}
        totalLabel="Total revenue"
      />
    </div>
  );
}
