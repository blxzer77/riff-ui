import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { TipsPanel, Kbd } from "@riff/component";

export const freezeCss = `
  .ui-tp, .ui-tp * {
    animation: none !important;
    transition: none !important;
  }
`;

const TIPS = [
  {
    id: "cmd",
    title: "Jump anywhere fast",
    description: (
      <>
        Press <Kbd>⌘K</Kbd> to search pages, run commands or switch workspaces.
      </>
    ),
    action: "Try shortcut",
    doneLabel: "Tried",
    primary: true,
  },
  {
    id: "sync",
    title: "Sync your calendar",
    description: "See upcoming meetings right beside your daily notes.",
    action: "Connect",
    doneLabel: "Connected",
  },
  {
    id: "invite",
    title: "Invite teammates",
    description: "Share drafts and leave inline comments together.",
    action: "Send invites",
    doneLabel: "Sent",
  },
];

function TipsCell({ props }) {
  const hostRef = useRef(null);

  useEffect(() => {
    if (!Array.isArray(props.pin_done) || props.pin_done.length === 0) return;
    const root = hostRef.current;
    if (!root) return;
    const items = root.querySelectorAll(".ui-tp__tip");
    for (const id of props.pin_done) {
      const idx = TIPS.findIndex((t) => t.id === id);
      if (idx >= 0) {
        const btn = items[idx]?.querySelector(".ui-tp__btn");
        if (btn) flushSync(() => btn.click());
      }
    }
  }, []);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 680 }}>
      <TipsPanel
        title="Quick tips"
        tips={TIPS}
        onClose={props.with_close ? () => {} : undefined}
      />
    </div>
  );
}

export default function cell(props) {
  return <TipsCell props={props} />;
}
