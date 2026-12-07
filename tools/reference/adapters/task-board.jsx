import { TaskBoard } from "@riff/component";

export const freezeCss = `
  .ui-tb, .ui-tb * {
    animation: none !important;
    transition: none !important;
  }
`;

const StatusIcon = ({ kind, color = "currentColor" }) => (
  <svg
    viewBox="0 0 16 16"
    width="15"
    height="15"
    fill="none"
    stroke={color}
    strokeWidth="1.4"
    strokeLinecap="round"
    strokeLinejoin="round"
    aria-hidden="true"
  >
    {kind === "todo" && <rect x="3" y="3" width="10" height="10" rx="2.5" />}
    {kind === "progress" && (
      <>
        <circle cx="8" cy="8" r="5.5" />
        <path d="M8 5v3l2 1.5" />
      </>
    )}
    {kind === "review" && (
      <>
        <path d="M1.8 8S4 3.8 8 3.8 14.2 8 14.2 8 12 12.2 8 12.2 1.8 8 1.8 8Z" />
        <circle cx="8" cy="8" r="1.8" />
      </>
    )}
    {kind === "done" && (
      <>
        <rect x="2.5" y="2.5" width="11" height="11" rx="3" fill={color} stroke="none" />
        <path d="m5.5 8.2 1.8 1.8 3.3-3.6" stroke="#fff" strokeWidth="1.5" />
      </>
    )}
  </svg>
);

const STATUSES = [
  { id: "todo", label: "Todo", icon: <StatusIcon kind="todo" color="#8f8f8f" /> },
  { id: "review", label: "In review", icon: <StatusIcon kind="review" color="#8b5cf6" /> },
  { id: "progress", label: "In progress", icon: <StatusIcon kind="progress" color="#f59e0b" /> },
  { id: "done", label: "Done", icon: <StatusIcon kind="done" color="#2f6bff" /> },
];

const LABELS = [
  { id: "web", label: "Website", color: "#4fb0fe" },
  { id: "billing", label: "Billing", color: "#a651f0" },
  { id: "mobile", label: "Mobile", color: "#13b3a0" },
  { id: "bug", label: "Bug", color: "#ee3e9e" },
  { id: "feature", label: "Feature", color: "#a9d9ff" },
];

const PEOPLE = [
  { id: "mara", name: "Mara Lindqvist" },
  { id: "jonas", name: "Jonas Weber" },
  { id: "lena", name: "Lena Hart" },
  { id: "theo", name: "Theo Brandt" },
  { id: "sofia", name: "Sofia Marin" },
];

const DEFAULT_TASKS = [
  {
    id: "1",
    key: "NW-214",
    title: "Add the launch banner to the marketing site",
    status: "todo",
    priority: 2,
    estimate: "M",
    labels: ["web", "feature"],
    assignee: "mara",
    created: "Oct 2",
  },
  {
    id: "2",
    key: "NW-209",
    title: "Currency rounding in annual invoices",
    status: "todo",
    priority: 3,
    labels: ["billing", "bug"],
    assignee: "theo",
    dueIn: 2,
    created: "Sep 28",
  },
  {
    id: "3",
    key: "NW-197",
    title: "Follow up with the beta customers about pricing",
    status: "todo",
    priority: 1,
    labels: [],
    assignee: "sofia",
    subtasks: [2, 4],
    created: "Sep 24",
  },
  {
    id: "4",
    key: "NW-221",
    title: "Review the onboarding copy for the new plans",
    status: "review",
    priority: 2,
    labels: ["web"],
    assignee: "lena",
    dueIn: 1,
    created: "Oct 2",
  },
  {
    id: "5",
    key: "NW-205",
    title: "Add usage limits to the plan comparison table",
    status: "review",
    priority: 3,
    estimate: "L",
    labels: ["web", "feature"],
    assignee: "jonas",
    created: "Sep 27",
  },
  {
    id: "6",
    key: "NW-188",
    title: "Push notification opt-in on iOS",
    status: "review",
    priority: 2,
    labels: ["mobile"],
    assignee: "mara",
    pullRequest: 412,
    created: "Sep 21",
  },
  {
    id: "10",
    key: "NW-230",
    title: "Export guide for the help center",
    status: "progress",
    priority: 2,
    labels: ["web"],
    assignee: "jonas",
    created: "Sep 30",
  },
  {
    id: "11",
    key: "NW-201",
    title: "Proration when teams add seats mid-month",
    status: "progress",
    priority: 3,
    labels: ["billing"],
    assignee: "theo",
    dueIn: 4,
    created: "Sep 23",
  },
  {
    id: "12",
    key: "NW-176",
    title: "Offline mode for the task list",
    status: "progress",
    priority: 2,
    estimate: "XL",
    labels: ["mobile", "feature"],
    assignee: "mara",
    pullRequest: 398,
    created: "Sep 16",
  },
  {
    id: "13",
    key: "NW-160",
    title: "Dark mode for the dashboard",
    status: "done",
    priority: 2,
    labels: ["web", "feature"],
    assignee: "lena",
    created: "Sep 12",
  },
  {
    id: "14",
    key: "NW-171",
    title: "Fix crash when uploading large avatars",
    status: "done",
    priority: 3,
    labels: ["mobile", "bug"],
    assignee: "jonas",
    created: "Sep 15",
  },
];

const TRIAGE_STATUSES = [STATUSES[0], STATUSES[3]];
const TRIAGE_TASKS = [
  {
    id: "t1",
    key: "AC-108",
    title: "Fix webhook retry backoff on 429 responses",
    status: "todo",
    priority: 4,
    labels: ["bug", "billing"],
    assignee: "theo",
    dueIn: -2,
    subtasks: [3, 4],
    pullRequest: 519,
    created: "Oct 1",
  },
  {
    id: "t2",
    key: "AC-112",
    title: "Audit iOS push token rotation before release",
    status: "todo",
    priority: 3,
    estimate: "S",
    labels: ["mobile"],
    assignee: "mara",
    dueIn: 0,
    created: "Oct 3",
  },
];

export default function render(props) {
  if (props.variant === "triage") {
    return (
      <div style={{ width: 620 }}>
        <TaskBoard
          tasks={TRIAGE_TASKS}
          statuses={TRIAGE_STATUSES}
          labels={LABELS}
          people={PEOPLE}
          path={["Acme", "Mobile", "Triage"]}
        />
      </div>
    );
  }
  return (
    <div style={{ width: 1020 }}>
      <TaskBoard
        tasks={DEFAULT_TASKS}
        statuses={STATUSES}
        labels={LABELS}
        people={PEOPLE}
      />
    </div>
  );
}
