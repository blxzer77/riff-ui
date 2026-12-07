import { BillingSchedule } from "@riff/component";

export const freezeCss = `
  .ui-bs, .ui-bs * {
    animation: none !important;
    transition: none !important;
  }
`;

const FULL_LINES = [
  {
    id: "p1",
    kind: "product",
    name: "Set-up fee",
    repeat: "once",
    price: 4999,
    timing: "advance",
  },
  {
    id: "p2",
    kind: "product",
    name: "Platform licence",
    repeat: "monthly",
    price: 1200,
    timing: "arrears",
  },
  {
    id: "d1",
    kind: "discount",
    name: "Discount",
    percent: 10,
  },
  {
    id: "m1",
    kind: "minimum",
    name: "Minimum commitment",
    amount: 10000,
  },
];

export default function render(props) {
  if (props.variant === "full") {
    return (
      <div style={{ width: 560 }}>
        <BillingSchedule
          title="Create a billing schedule"
          phase="Roll-out phase"
          defaultStart="2026-01-01"
          defaultLines={FULL_LINES}
        />
      </div>
    );
  }
  return (
    <div style={{ width: 560 }}>
      <BillingSchedule />
    </div>
  );
}
