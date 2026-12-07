import { AgentHandoff } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-ah, .ui-ah *, .ui-ah *::before, .ui-ah *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-ah__streak {
    display: none !important;
  }
  .ui-ah h2, .ui-ah h3, .ui-ah h4 {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

const noop = () => {};

function mapIcon(name, size) {
  return name ? <Icon name={name} size={size} /> : undefined;
}

export default function cell(props) {
  const agents = (props.agents ?? []).map((a) => ({
    id: a.id,
    name: a.name,
    model: a.model,
    avatar: mapIcon(a.avatar, 14),
    description: a.description,
    cost: a.cost,
  }));

  const tasks = (props.tasks ?? []).map((t) => ({
    id: t.id,
    title: t.title,
    logo: mapIcon(t.logo, 14),
    description: t.description,
    status: t.status,
    agent: t.agent,
    note: t.note,
    tools: t.tools?.map((tl) => ({
      id: tl.id,
      name: tl.name,
      logo: mapIcon(tl.logo, 12),
      detail: tl.detail,
    })),
  }));

  return (
    <div style={{ width: props.width ?? 920 }}>
      <AgentHandoff
        agents={agents}
        handoffs={props.handoffs ?? []}
        tasks={tasks}
        onAssign={props.can_assign ? noop : undefined}
        onRestore={props.can_restore ? noop : undefined}
      />
    </div>
  );
}
