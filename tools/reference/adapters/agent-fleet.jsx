import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { AgentFleet } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-agf, .ui-agf *, .ui-agf *::before, .ui-agf *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-agf h2, .ui-agf h3, .ui-agf p {
    margin: 0;
    font-family: inherit;
  }
`;

function mapStep(s) {
  return {
    title: s.title,
    status: s.status,
    tool: s.tool ? <Icon name={s.tool} size={10} /> : undefined,
    took: s.took,
  };
}

function mapAgent(a) {
  return {
    id: a.id,
    name: a.name,
    task: a.task,
    model: a.model,
    avatar: a.avatar ? <Icon name={a.avatar} size={14} /> : undefined,
    tools: a.tools ? a.tools.map((t) => <Icon name={t} size={10} />) : undefined,
    status: a.status,
    steps: a.steps ? a.steps.map(mapStep) : undefined,
    cost: a.cost,
    started: a.started,
    ended: a.ended,
    ask: a.ask,
    error: a.error,
    children: a.children ? a.children.map(mapAgent) : undefined,
  };
}

function FleetCell({ props }) {
  const hostRef = useRef(null);

  useEffect(() => {
    if (!props.pinPopover || !hostRef.current) return;
    const subs = hostRef.current.querySelectorAll(".ui-agf__sub");
    for (const sub of subs) {
      if (sub.textContent?.includes(props.pinPopover)) {
        const trigger =
          sub.querySelector("button.ui-agf__review") ||
          sub.querySelector("button") ||
          sub.querySelector(".ui-agf__card") ||
          sub;
        flushSync(() => trigger.click());
        break;
      }
    }
  }, [props.pinPopover]);

  const agents = (props.agents ?? []).map(mapAgent);
  const openProp = "open" in props ? { open: props.open } : {};
  const defaultOpenProp = "defaultOpen" in props ? { defaultOpen: props.defaultOpen } : {};

  return (
    <div ref={hostRef} style={{ width: props.width ?? 680 }}>
      <AgentFleet
        agents={agents}
        title={props.title}
        highlight={props.highlight}
        now={props.now}
        onResolve={props.hasResolve ? () => {} : undefined}
        {...openProp}
        {...defaultOpenProp}
      />
    </div>
  );
}

export default function cell(props) {
  return <FleetCell props={props} />;
}
