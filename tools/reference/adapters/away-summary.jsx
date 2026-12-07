import { AwaySummary } from "@riff/component";

export const freezeCss = `
  .ui-aw, .ui-aw *, .ui-aw *::before, .ui-aw *::after {
    animation: none !important;
    transition: none !important;
  }
  h3 {
    margin: 0;
    font: inherit;
  }
`;

const NOW = 1763038800000;
const SINCE = NOW - 8_040_000;

const ITEMS = [
  {
    id: "a1",
    kind: "needs-you",
    title: "Approve vendor payout",
    detail: "$4,200 to Linear GmbH · due today",
  },
  {
    id: "a2",
    kind: "needs-you",
    title: "Confirm Q4 budget shift",
    detail: "Moves $8,000 from ads to cloud spend",
  },
  {
    id: "a3",
    kind: "failed",
    title: "Stripe webhook sync",
    detail: "Timed out after 3 retries on EU endpoint",
  },
  {
    id: "a4",
    kind: "done",
    title: "Published release notes",
    detail: "v2.14 summary posted to #releases",
  },
  {
    id: "a5",
    kind: "done",
    title: "Triaged 14 support tickets",
    detail: "2 urgent routed to on-call",
  },
  {
    id: "a6",
    kind: "done",
    title: "Updated CRM deal stages",
    detail: "6 opportunities synced from email",
  },
  {
    id: "a7",
    kind: "done",
    title: "Archived stale feature flags",
    detail: "Removed 4 flags merged in Q3",
  },
  {
    id: "a8",
    kind: "done",
    title: "Refreshed weekly KPI digest",
    detail: "Shared with leadership channel",
  },
];

export default function render(props) {
  const items =
    props.variant === "empty"
      ? []
      : props.variant === "narrow"
        ? ITEMS.slice(0, 4)
        : ITEMS;
  return (
    <div style={{ width: props.width ?? 560 }}>
      <AwaySummary
        since={SINCE}
        now={NOW}
        items={items}
        limit={5}
        defaultCollapsed={Boolean(props.defaultCollapsed)}
        onAction={() => {}}
        onDismiss={() => {}}
      />
    </div>
  );
}
