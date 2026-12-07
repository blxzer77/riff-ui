import { AgentMonitor } from "@riff/component";
import { Icon } from "@riff/gallery";

const FIXED_NOW = 1_700_000_000_000;
Date.now = () => FIXED_NOW;
const realSetInterval = window.setInterval.bind(window);
window.setInterval = (fn, delay = 0, ...args) => {
  if (typeof delay === "number" && delay >= 100) return 0;
  return realSetInterval(fn, delay, ...args);
};

export const freezeCss = `
  .ui-agm, .ui-agm *, .ui-agm *::before, .ui-agm *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-agm h2, .ui-agm h3, .ui-agm h4 {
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
  const agent = props.agent
    ? {
        name: props.agent.name,
        role: props.agent.role,
        mark: mapIcon(props.agent.mark, 16),
      }
    : undefined;

  const steps = (props.steps ?? []).map((s) => ({
    id: s.id,
    label: s.label,
    kind: s.kind,
    icon: mapIcon(s.icon, 12),
    tool: s.tool,
    detail: s.detail,
    output: s.output,
    state: s.state,
    since: s.since,
    took: s.took,
  }));

  const current = props.current
    ? {
        label: props.current.label,
        kind: props.current.kind,
        icon: mapIcon(props.current.icon, 14),
      }
    : undefined;

  const ask = props.ask
    ? {
        title: props.ask.title,
        command: props.ask.command,
        icon: mapIcon(props.ask.icon, 14),
      }
    : undefined;

  const wrapperStyle = props.defaultFolded
    ? props.width != null
      ? { width: props.width }
      : { display: "inline-flex" }
    : { width: props.width ?? 372 };

  return (
    <div style={wrapperStyle}>
      <AgentMonitor
        state={props.state}
        agent={agent}
        steps={steps}
        current={current}
        since={props.since}
        until={props.until}
        pausedFor={props.pausedFor}
        cost={props.cost}
        ask={ask}
        outcome={props.outcome}
        error={props.error}
        defaultFolded={props.defaultFolded}
        onPause={props.can_pause ? noop : undefined}
        onResume={props.can_resume ? noop : undefined}
        onCancel={props.can_cancel ? noop : undefined}
        onAllow={props.can_allow ? noop : undefined}
        onDecline={props.can_decline ? noop : undefined}
        onRetry={props.can_retry ? noop : undefined}
        onOpenLog={props.can_open_log ? noop : undefined}
      />
    </div>
  );
}
