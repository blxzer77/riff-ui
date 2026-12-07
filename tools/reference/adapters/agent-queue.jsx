import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { AgentQueue } from "@riff/component";

const FIXED_NOW = 1_760_000_000_000;
Date.now = () => FIXED_NOW;
const realSetInterval = window.setInterval.bind(window);
window.setInterval = (fn, delay = 0, ...args) => {
  if (typeof delay === "number" && delay >= 100) return 0;
  return realSetInterval(fn, delay, ...args);
};

export const freezeCss = `
  .ui-agq, .ui-agq *, .ui-agq *::before, .ui-agq *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-agq h2, .ui-agq h3, .ui-agq p, .ui-agq dl, .ui-agq dt, .ui-agq dd {
    margin: 0;
    font-family: inherit;
  }
`;

const noop = () => {};

function QueueCell({ props }) {
  const hostRef = useRef(null);
  const now = props.now ?? FIXED_NOW;

  const jobs = (props.jobs ?? []).map((j) => ({
    id: j.id,
    name: j.name,
    kind: j.kind,
    detail: j.detail,
    status: j.status,
    priority: j.priority,
    enqueuedAt: j.enqueuedAt,
    startedAt: j.startedAt,
    finishedAt: j.finishedAt,
    estimate: j.estimateMs,
    progress: j.progress,
    worker: j.workerId,
    workerId: j.workerId,
    attempt: j.attempt,
    error: j.error,
  }));

  useEffect(() => {
    const root = hostRef.current;
    if (!root || !props.openId) return;
    if (root.querySelector(".ui-agq__pop")) return;
    const target = jobs.find((j) => j.id === props.openId);
    if (!target) return;
    const buttons = root.querySelectorAll("button");
    for (const btn of buttons) {
      if (btn.textContent?.includes(target.name)) {
        flushSync(() => btn.click());
        break;
      }
    }
  }, []);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 780 }}>
      <AgentQueue
        title={props.title}
        name={props.name}
        workers={props.workers ?? []}
        jobs={jobs}
        now={now}
        window={props.windowMs}
        backpressure={props.backpressure}
        paused={props.paused}
        rateLimitedUntil={props.rateLimitedUntil}
        rateLimits={props.rateLimits}
        openId={props.openId}
        onPause={props.canPause ? noop : undefined}
        onResume={props.canPause ? noop : undefined}
        onPausedChange={props.canPause ? noop : undefined}
        onWorkersChange={props.canScale ? noop : undefined}
        onMoveToFront={noop}
        onCancel={noop}
      />
    </div>
  );
}

export default function cell(props) {
  return <QueueCell props={props} />;
}
