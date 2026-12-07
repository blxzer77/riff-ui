import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { ChatComposer } from "@riff/component";

export const freezeCss = `
  .ui-chat-composer, .ui-chat-composer *, .ui-chat-composer *::before, .ui-chat-composer *::after {
    animation: none !important;
    transition: none !important;
  }
`;

function setNativeTextarea(el, value) {
  const proto = window.HTMLTextAreaElement.prototype;
  const setter = Object.getOwnPropertyDescriptor(proto, "value").set;
  setter.call(el, value);
  el.dispatchEvent(new Event("input", { bubbles: true }));
}

function ChatComposerCell({ props }) {
  const hostRef = useRef(null);

  useEffect(() => {
    const root = hostRef.current;
    if (!root) return;

    if (props.pin_message) {
      const ta = root.querySelector("textarea.ui-chat-composer__message");
      if (ta) flushSync(() => setNativeTextarea(ta, props.pin_message));
    }

    if (props.pin_model) {
      const btn = root.querySelector(".ui-chat-composer__model");
      if (btn) {
        flushSync(() => btn.click());
        const opts = root.querySelectorAll('.ui-chat-composer__option');
        for (const opt of opts) {
          const name = opt.querySelector(".ui-chat-composer__option-name")?.textContent?.toLowerCase();
          if (name === props.pin_model) {
            flushSync(() => opt.click());
            break;
          }
        }
      }
    }

    if (props.pin_approval === "done") {
      const btn = root.querySelector(".ui-chat-composer__approval");
      if (btn) flushSync(() => btn.click());
    }

    if (props.pin_recording) {
      const mic = root.querySelector('button[aria-label="Voice input"]');
      if (mic) {
        flushSync(() => mic.click());
        // Populate deterministic heard text and trace bars for pixel comparison
        const heard = root.querySelector(".ui-chat-composer__heard");
        if (heard) heard.textContent = "Draft a short update for the team";
        const bars = root.querySelectorAll(".ui-chat-composer__trace > span");
        const heights = [0, 0, 0, 0.25, 0.6, 0.9, 0.5, 0.35, 0.85, 1.0, 0.65, 0.4, 0.75, 0.55, 0.3, 0.2];
        bars.forEach((bar, i) => {
          const h = Math.max(8, (heights[i] ?? 0) * 64);
          bar.style.height = `calc(${h} * var(--u))`;
        });
      }
    }
  }, []);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 560 }}>
      <ChatComposer
        folder={props.folder}
        loadMs={props.pin_approval === "done" ? 0 : 1300}
      />
    </div>
  );
}

export default function cell(props) {
  return <ChatComposerCell props={props} />;
}
