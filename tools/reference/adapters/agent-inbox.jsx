import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { AgentInbox } from "@riff/component";

// Pin Date.now and suppress clock intervals so running/waiting elapsed times
// match GPUI snapshots deterministically.
const FIXED_NOW = 1_700_000_000_000;
Date.now = () => FIXED_NOW;
const realSetInterval = window.setInterval.bind(window);
window.setInterval = (fn, delay = 0, ...args) => {
  if (typeof delay === "number" && delay >= 100) return 0;
  return realSetInterval(fn, delay, ...args);
};

export const freezeCss = `
  .ui-ai, .ui-ai *, .ui-ai *::before, .ui-ai *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-ai h2 {
    font-family: inherit;
    color: inherit;
    margin: 0;
  }
`;

const noop = () => {};

function InboxCell({ props }) {
  const hostRef = useRef(null);

  const tasks = (props.tasks ?? []).map((t) => ({
    id: t.id,
    title: t.title,
    description: t.description,
    agent: t.agent,
    status: t.status,
    startedAt:
      t.status !== "done" && t.elapsed_ms != null
        ? FIXED_NOW - t.elapsed_ms
        : undefined,
    elapsed: t.status === "done" ? t.elapsed_ms : undefined,
    tools: t.tools,
    sources: t.sources,
    steps: t.steps,
  }));

  useEffect(() => {
    const root = hostRef.current;
    if (!root || !props.pin_expanded_id) return;
    const targetTask = (props.tasks ?? []).find(
      (t) => t.id === props.pin_expanded_id,
    );
    if (!targetTask) return;
    const btns = root.querySelectorAll(".ui-ai__card button");
    for (const btn of btns) {
      if (btn.textContent?.includes(targetTask.title)) {
        flushSync(() => btn.click());
        break;
      }
    }
  }, []);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 960 }}>
      <AgentInbox
        title={props.title}
        tasks={tasks}
        action={
          props.action_label
            ? { label: props.action_label, onClick: noop }
            : undefined
        }
        view={props.view}
        lanes={props.lanes}
        highlight={props.highlight}
        onOpen={props.can_open ? noop : undefined}
      />
    </div>
  );
}

export default function cell(props) {
  return <InboxCell props={props} />;
}
