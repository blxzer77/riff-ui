import { BreakdownChart } from "@riff/component";

export const freezeCss = `
  .ui-bc, .ui-bc * {
    animation: none !important;
    transition: none !important;
  }
`;

const DIMENSIONS = [
  {
    key: "status",
    label: "Status",
    values: ["Backlog", "Todo", "In progress", "Review", "Done"],
  },
  {
    key: "priority",
    label: "Priority",
    values: ["Urgent", "High", "Medium", "Low"],
    colors: {
      Urgent: "#ee3e9e",
      High: "#a651f0",
      Medium: "#4fb0fe",
      Low: "#a9d9ff",
    },
  },
  {
    key: "team",
    label: "Team",
    values: ["Design", "Web", "Mobile", "Platform"],
    colors: {
      Design: "#ee3e9e",
      Web: "#4fb0fe",
      Mobile: "#a651f0",
      Platform: "#a9d9ff",
    },
  },
];

const MEASURES = [
  { key: "count", label: "Task count", unit: "tasks" },
  { key: "points", label: "Story points", unit: "points", field: "points" },
];

const RECORDS = [
  { status: "Backlog", priority: "Low", team: "Platform", points: 2 },
  { status: "Backlog", priority: "Medium", team: "Web", points: 3 },
  { status: "Backlog", priority: "High", team: "Design", points: 5 },
  { status: "Todo", priority: "Urgent", team: "Web", points: 5 },
  { status: "Todo", priority: "High", team: "Mobile", points: 3 },
  { status: "Todo", priority: "High", team: "Platform", points: 3 },
  { status: "Todo", priority: "Medium", team: "Web", points: 2 },
  { status: "Todo", priority: "Low", team: "Design", points: 1 },
  { status: "In progress", priority: "Urgent", team: "Platform", points: 8 },
  { status: "In progress", priority: "High", team: "Web", points: 5 },
  { status: "In progress", priority: "Medium", team: "Mobile", points: 3 },
  { status: "In progress", priority: "Medium", team: "Design", points: 2 },
  { status: "Review", priority: "High", team: "Web", points: 5 },
  { status: "Review", priority: "Medium", team: "Mobile", points: 3 },
  { status: "Review", priority: "Low", team: "Platform", points: 2 },
  { status: "Done", priority: "Urgent", team: "Web", points: 5 },
  { status: "Done", priority: "High", team: "Platform", points: 8 },
  { status: "Done", priority: "High", team: "Design", points: 3 },
  { status: "Done", priority: "Medium", team: "Web", points: 3 },
  { status: "Done", priority: "Medium", team: "Mobile", points: 2 },
  { status: "Done", priority: "Low", team: "Platform", points: 1 },
];

export default function render(props) {
  if (props.variant === "unsegmented") {
    return (
      <div style={{ width: 520 }}>
        <BreakdownChart
          title="Points by team"
          records={RECORDS}
          dimensions={DIMENSIONS}
          measures={MEASURES}
          defaultMeasure="points"
          defaultSlice="team"
          defaultSegment="none"
        />
      </div>
    );
  }
  return (
    <div style={{ width: 520 }}>
      <BreakdownChart
        title="Sprint 24"
        records={RECORDS}
        dimensions={DIMENSIONS}
        measures={MEASURES}
        defaultMeasure="count"
        defaultSlice="status"
        defaultSegment="priority"
      />
    </div>
  );
}
