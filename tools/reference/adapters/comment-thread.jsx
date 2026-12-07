import { useEffect, useRef } from "react";
import { AssistantMark, CommentThread } from "@riff/component";

const FIXED_NOW = 1_700_000_000_000;
Date.now = () => FIXED_NOW;

const nativeInputValue = Object.getOwnPropertyDescriptor(
  HTMLInputElement.prototype,
  "value",
).set;

export const freezeCss = `
  .ui-ct__msg > *,
  .ui-ct__details,
  .ui-ct__details li,
  .ui-ct__chevron {
    animation: none !important;
    transition: none !important;
  }
  .ui-ct__scroll {
    max-height: 340px !important;
  }
  .ui-ct__thinking {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
`;

function ThreadCell({ props }) {
  const hostRef = useRef(null);
  const assistant = props.assistant_name
    ? { name: props.assistant_name, avatar: <AssistantMark />, assistant: true }
    : undefined;

  const messages = (props.messages ?? []).map((m) => ({
    id: m.id,
    author: m.assistant
      ? { name: m.author, avatar: <AssistantMark />, assistant: true }
      : { name: m.author },
    createdAt: FIXED_NOW - (m.age_mins ?? 0) * 60_000,
    text: m.text,
    status: m.status,
    details: m.details,
  }));

  useEffect(() => {
    const root = hostRef.current;
    if (!root) return;

    if (Array.isArray(props.pin_open) && props.pin_open.length > 0) {
      root.querySelector(".ui-ct__status-btn")?.click();
    }
    if (props.pin_draft) {
      const inp = root.querySelector(".ui-ct__input");
      if (inp) {
        nativeInputValue.call(inp, props.pin_draft);
        inp.dispatchEvent(new Event("input", { bubbles: true }));
      }
    }
    if (props.pin_thinking) {
      const inp = root.querySelector(".ui-ct__input");
      if (inp) {
        nativeInputValue.call(inp, "@Atlas check tone");
        inp.dispatchEvent(new Event("input", { bubbles: true }));
        queueMicrotask(() => {
          root.querySelector(".ui-ct__send")?.click();
        });
      }
    }
  }, []);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 390 }}>
      <CommentThread
        title={props.title}
        messages={messages}
        currentUser={{ name: props.current_user ?? "Noah Keller" }}
        assistant={assistant}
        onClose={props.closable ? () => {} : undefined}
        onReply={props.pin_thinking ? () => new Promise(() => {}) : undefined}
      />
    </div>
  );
}

export default function cell(props) {
  return <ThreadCell props={props} />;
}
