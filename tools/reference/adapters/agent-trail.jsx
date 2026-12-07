import { AgentTrail } from "@riff/component";
import { Icon } from "@riff/gallery";

const FIXED_NOW = 1_700_000_000_000;
Date.now = () => FIXED_NOW;

export const freezeCss = `
  .ui-atr,
  .ui-atr *,
  .ui-atr *::before,
  .ui-atr *::after {
    transition: none !important;
    animation: none !important;
  }
`;

export default function cell(props) {
  const steps = (props.steps ?? []).map((s) => ({
    id: s.id,
    title: s.title,
    state: s.state,
    duration: s.duration,
    status: s.status,
    startedAt: s.started_ago_ms != null ? FIXED_NOW - s.started_ago_ms : undefined,
    gate: s.gate,
    ask: s.ask,
    tool: s.tool
      ? {
          name: s.tool.name,
          logo: <Icon name={s.tool.logo} size={11} />,
        }
      : undefined,
    substeps: s.substeps?.map((sub) => ({
      id: sub.id,
      title: sub.title,
      state: sub.state,
      detail: sub.detail,
    })),
  }));

  const agent = props.agent
    ? {
        name: props.agent.name,
        logo: props.agent.logo ? <Icon name={props.agent.logo} size={12} /> : undefined,
      }
    : undefined;

  return (
    <div style={{ width: props.width ?? 392 }}>
      <AgentTrail
        title={props.title}
        agent={agent}
        steps={steps}
        expanded={props.expanded}
        onApprove={props.interactive_approval ? () => {} : undefined}
        onDecline={props.interactive_approval ? () => {} : undefined}
      />
    </div>
  );
}
