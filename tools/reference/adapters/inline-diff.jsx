import { useEffect, useRef } from "react";
import { InlineDiff } from "@riff/component";

export const freezeCss = `
  .ui-df, .ui-df *, .ui-df *::before, .ui-df *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-df :is(h2, h3, h4) {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

function InlineDiffCell({ props }) {
  const hostRef = useRef(null);

  useEffect(() => {
    const root = hostRef.current;
    if (!root || !props.pin_done) return;
    const target = props.pin_done === "reject_all" ? "Reject all" : "Accept all";
    const btn = Array.from(root.querySelectorAll(".ui-df__head button")).find(
      (b) => b.textContent?.trim() === target,
    );
    btn?.click();
  }, [props.pin_done]);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 520 }}>
      <InlineDiff
        original={props.original}
        suggested={props.suggested}
        changes={props.changes}
        label={props.label}
      />
    </div>
  );
}

export default function cell(props) {
  return <InlineDiffCell props={props} />;
}
