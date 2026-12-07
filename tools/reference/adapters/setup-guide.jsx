import { SetupGuide } from "@riff/component";

const IN_PROGRESS = [
  {
    id: "workspace",
    title: "Set up your workspace",
    tasks: [
      { id: "name", label: "Choose a workspace name", done: true },
      { id: "invite", label: "Invite your teammates to collaborate" },
      { id: "calendar", label: "Connect your calendar" },
    ],
  },
  {
    id: "billing",
    title: "Set up billing",
    tasks: [
      { id: "card", label: "Add a payment method" },
      { id: "plan", label: "Choose a plan" },
    ],
  },
  {
    id: "verify",
    title: "Verify your account",
    tasks: [{ id: "email", label: "Confirm your email address", done: true }],
  },
];

const ALL_DONE = [
  {
    id: "workspace",
    title: "Set up your workspace",
    tasks: [
      { id: "name", label: "Choose a workspace name", done: true },
      { id: "invite", label: "Invite your teammates", done: true },
    ],
  },
  {
    id: "verify",
    title: "Verify your account",
    tasks: [{ id: "email", label: "Confirm your email address", done: true }],
  },
];

export default function render(props) {
  const groups = props.variant === "all-done" ? ALL_DONE : IN_PROGRESS;
  return (
    <div style={{ width: 320 }}>
      <SetupGuide
        title={props.title ?? "Setup guide"}
        groups={groups}
        onEdit={props.edit ? () => {} : undefined}
        onClose={props.close ? () => {} : undefined}
      />
    </div>
  );
}
