import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { ReviewCenter } from "@riff/component";
import { Icon } from "@riff/gallery";

const FIXED_NOW = 1_760_000_000_000;
Date.now = () => FIXED_NOW;
const realSetInterval = window.setInterval.bind(window);
window.setInterval = (fn, delay = 0, ...args) => {
  if (typeof delay === "number" && delay >= 100) return 0;
  return realSetInterval(fn, delay, ...args);
};

export const freezeCss = `
  .ui-rc, .ui-rc *, .ui-rc *::before, .ui-rc *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-rc h2, .ui-rc h3, .ui-rc p, .ui-rc dl, .ui-rc dt, .ui-rc dd {
    margin: 0;
    font-family: inherit;
  }
`;

const noop = () => {};

function ReviewCell({ props }) {
  const hostRef = useRef(null);
  const now = props.now ?? FIXED_NOW;

  const items = (props.items ?? []).map((item) => ({
    id: item.id,
    title: item.title,
    type: item.type,
    agent: item.agent,
    model: item.model,
    risk: item.risk,
    confidence: item.confidence,
    createdAt: item.createdAt,
    why: item.reasoning,
    reasoning: item.reasoning,
    fields: item.fields,
    body: item.body,
    bodyLabel: item.bodyLabel,
    bodyFormat: item.bodyFormat,
    files: item.files,
    steps: item.steps?.map((s) => ({
      ...s,
      icon: s.icon ? <Icon name={s.icon} size={13} /> : undefined,
    })),
    flags: item.flags,
    sources: item.sources,
  }));

  useEffect(() => {
    const root = hostRef.current;
    if (!root || !props.selected) return;
    const target = items.find((i) => i.id === props.selected);
    if (!target) return;
    const buttons = root.querySelectorAll("button");
    for (const btn of buttons) {
      if (btn.textContent?.includes(target.title)) {
        flushSync(() => btn.click());
        break;
      }
    }
  }, []);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 920 }}>
      <ReviewCenter
        items={items}
        title={props.title}
        order={props.order}
        sla={props.sla_ms}
        lowConfidence={props.low_confidence}
        now={now}
        defaultFilter={props.filter}
        defaultSelected={props.selected}
        reviewed={props.reviewed}
        onApprove={noop}
        onReject={noop}
        onSkip={noop}
        onUndo={noop}
      />
    </div>
  );
}

export default function cell(props) {
  return <ReviewCell props={props} />;
}
