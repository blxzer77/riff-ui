import { AgentSteering } from "@riff/component";

// Pin Date.now and suppress periodic clock ticks so running/done elapsed times
// match GPUI snapshots deterministically.
const FIXED_NOW = 1_700_000_000_000;
Date.now = () => FIXED_NOW;
const realSetInterval = window.setInterval.bind(window);
window.setInterval = (fn, delay = 0, ...args) => {
  if (typeof delay === "number" && delay >= 100) return 0;
  return realSetInterval(fn, delay, ...args);
};

export const freezeCss = `
  .ui-st, .ui-st *, .ui-st *::before, .ui-st *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-st h2 {
    font-family: inherit;
    color: inherit;
    margin: 0;
  }
`;

const noop = () => {};

export default function cell(props) {
  const steps = (props.steps ?? []).map((s) => ({
    id: s.id,
    title: s.title,
    status: s.status,
    duration: s.duration_ms,
    startedAt: s.elapsed_ms != null ? FIXED_NOW - s.elapsed_ms : undefined,
    notes: s.notes,
  }));

  const startedAt =
    props.elapsed_ms != null ? FIXED_NOW - props.elapsed_ms : undefined;

  return (
    <div style={{ width: props.width ?? 440 }}>
      <AgentSteering
        title={props.title}
        agent={props.agent}
        status={props.status}
        startedAt={startedAt}
        steps={steps}
        queue={props.queue ?? []}
        placeholder={props.placeholder}
        highlight={props.highlight}
        compose={props.compose}
        draft={props.draft}
        onQueue={noop}
        onInterrupt={props.can_interrupt ? noop : undefined}
        onRemove={props.can_remove ? noop : undefined}
        onPause={props.can_pause ? noop : undefined}
        onResume={props.can_resume ? noop : undefined}
      />
    </div>
  );
}
