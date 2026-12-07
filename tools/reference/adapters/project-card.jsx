import { ProjectCard } from "@riff/component";

const ONBOARDING_TASKS = [
  { id: "welcome", label: "Welcome screen", done: true, assignee: "Mara" },
  { id: "workspace", label: "Workspace setup", done: true, assignee: "Jonas" },
  { id: "invite", label: "Invite teammates", done: true, assignee: "Mara" },
  { id: "checklist", label: "First-run checklist", assignee: "Priya" },
  { id: "emails", label: "Lifecycle emails", assignee: "Jonas" },
];

const ONBOARDING_MEMBERS = [{ name: "Mara" }, { name: "Jonas" }, { name: "Priya" }];

const DONE_TASKS = [
  { id: "spec", label: "Finalize API spec", done: true, assignee: "Ada Lovelace" },
  { id: "sdk", label: "Publish TypeScript SDK", done: true, assignee: "Grace Hopper" },
  { id: "docs", label: "Migration guide", done: true, assignee: "Alan Turing" },
  { id: "qa", label: "Release sign-off", done: true, assignee: "Margaret Hamilton" },
];

const DONE_MEMBERS = [
  { name: "Ada Lovelace" },
  { name: "Grace Hopper" },
  { name: "Alan Turing" },
  { name: "Margaret Hamilton" },
  { name: "Ken Thompson" },
  { name: "Barbara Liskov" },
];

export default function render(props) {
  if (props.variant === "done-overflow") {
    return (
      <div style={{ width: 320 }}>
        <ProjectCard
          title="SDK v2 launch"
          tasks={DONE_TASKS}
          status="done"
          due="Nov 02"
          members={DONE_MEMBERS}
          action={{ label: "Open", onClick: () => {} }}
          open={!!props.open}
          trigger="click"
        />
      </div>
    );
  }
  return (
    <div style={{ width: 320 }}>
      <ProjectCard
        title="Onboarding flow"
        tasks={ONBOARDING_TASKS}
        status="progress"
        due="Oct 24"
        members={ONBOARDING_MEMBERS}
        action={{ label: "Open", onClick: () => {} }}
        open={!!props.open}
        trigger="click"
      />
    </div>
  );
}
