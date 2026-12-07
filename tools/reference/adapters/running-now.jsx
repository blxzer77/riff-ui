import { RunningNow } from "@riff/component";

export const freezeCss = `
  .ui-rn, .ui-rn *, .ui-rn *::before, .ui-rn *::after {
    animation: none !important;
    transition: none !important;
  }
`;

const ACTIVE_TASKS = [
  {
    id: "billing",
    title: "Migrate billing tests",
    step: "Running integration suite",
    done: 4,
    total: 6,
    state: "running",
  },
  {
    id: "sdk",
    title: "Publish SDK 2.4",
    step: "Confirm changelog bump",
    done: 2,
    total: 4,
    state: "needs-you",
  },
  {
    id: "search",
    title: "Reindex docs search",
    step: "Chunking markdown",
    done: 1,
    total: 5,
    state: "paused",
  },
  {
    id: "audit",
    title: "Audit dependency lockfile",
    step: "Verified checksums",
    done: 3,
    total: 3,
    state: "done",
  },
];

const PAUSED_TASKS = [
  {
    id: "search",
    title: "Reindex docs search",
    step: "Chunking markdown",
    done: 1,
    total: 5,
    state: "paused",
  },
  {
    id: "export",
    title: "Export quarterly report",
    step: "Formatting CSV rows",
    done: 2,
    total: 8,
    state: "paused",
  },
];

export default function render(props) {
  const variant = props.variant ?? "active";
  const open = props.open ?? false;
  const align = props.align ?? "end";
  const tasks =
    variant === "empty" ? [] : variant === "paused" ? PAUSED_TASKS : ACTIVE_TASKS;

  const node = (
    <RunningNow
      tasks={tasks}
      open={open}
      align={align}
      onPause={() => {}}
      onResume={() => {}}
      onOpen={() => {}}
      onOpenAll={variant === "empty" ? undefined : () => {}}
    />
  );

  if (!open) {
    return node;
  }

  return (
    <div
      style={{
        width: props.stageWidth ?? 360,
        height: props.stageHeight ?? 344,
        display: "flex",
        justifyContent: align === "start" ? "flex-start" : "flex-end",
        alignItems: "flex-start",
        boxSizing: "border-box",
      }}
    >
      {node}
    </div>
  );
}
