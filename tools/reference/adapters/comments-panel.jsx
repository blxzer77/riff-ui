import { useEffect, useRef } from "react";
import { CommentsPanel } from "@riff/component";

const FIXED_NOW = 1_700_000_000_000;
Date.now = () => FIXED_NOW;

const nativeInputValue = Object.getOwnPropertyDescriptor(
  HTMLInputElement.prototype,
  "value",
).set;

export const freezeCss = `
  .ui-cp, .ui-cp *, .ui-cp *::before, .ui-cp *::after {
    animation: none !important;
    transition: none !important;
  }
`;

function CommentsCell({ props }) {
  const hostRef = useRef(null);
  const comments = (props.comments ?? []).map((c) => ({
    id: c.id,
    author: { name: c.author },
    createdAt: FIXED_NOW - (c.age_mins ?? 0) * 60_000,
    text: c.text,
  }));

  useEffect(() => {
    const root = hostRef.current;
    if (!root) return;

    if (props.pin_filter && props.pin_filter !== "all") {
      const idx = props.pin_filter === "questions" ? 1 : 2;
      root.querySelectorAll(".ui-cp__tab")[idx]?.click();
    }
    if (props.pin_sort_open) {
      root.querySelector(".ui-cp__sort .ui-cp__icon-btn")?.click();
    }
    if (Array.isArray(props.pin_resolved)) {
      const items = [...root.querySelectorAll(".ui-cp__item")];
      for (const rid of props.pin_resolved) {
        const i = comments.findIndex((c) => c.id === rid);
        if (i >= 0) items[i]?.querySelector(".ui-cp__resolve")?.click();
      }
    }
    if (Array.isArray(props.pin_edit_done)) {
      queueMicrotask(() => {
        const btns = [...root.querySelectorAll(".ui-cp__btn")];
        if (btns[0]) btns[0].click();
      });
    }
    if (props.pin_draft) {
      const inp = root.querySelector(".ui-cp__input");
      if (inp) {
        nativeInputValue.call(inp, props.pin_draft);
        inp.dispatchEvent(new Event("input", { bubbles: true }));
      }
    }
  }, []);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 380 }}>
      <CommentsPanel
        title={props.title}
        comments={comments}
        currentUser={{ name: props.current_user ?? "Noah Keller" }}
        onClose={props.closable ? () => {} : undefined}
        onRunEdit={() => {}}
      />
    </div>
  );
}

export default function cell(props) {
  return <CommentsCell props={props} />;
}
