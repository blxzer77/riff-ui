import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { ContextWindow } from "@riff/component";

export const freezeCss = `
  .ui-cw, .ui-cw *, .ui-cw *::before, .ui-cw *::after {
    animation: none !important;
    transition: none !important;
  }
`;

const CLAUDE_RAYS_PATH =
  "M600 600L1083 515M600 600L1018 752M600 600L912 972M600 600L679 1048M600 600L431 1065M600 600L263 883M600 600L117 685M600 600L177 446M600 600L288 228M600 600L523 162M600 600L769 135M600 600L945 311";

const OPENAI_KNOT_PATH =
  "M13.47 14.55L16.29 9.68A4.96 4.96 0 0 0 7.76 4.65M10.53 14.55L16.16 14.55A4.96 4.96 0 0 0 16.24 4.65M9.06 12.00L11.87 16.88A4.96 4.96 0 0 0 20.49 12.00M10.53 9.45L7.71 14.33A4.96 4.96 0 0 0 16.24 19.35M13.47 9.45L7.84 9.45A4.96 4.96 0 0 0 7.76 19.35M14.94 12.00L12.13 7.13A4.96 4.96 0 0 0 3.51 12.00";

const GEMINI_STAR_PATH =
  "M12 1C12 7.075 16.925 12 23 12C16.925 12 12 16.925 12 23C12 16.925 7.075 12 1 12C7.075 12 12 7.075 12 1Z";

function brandIcon(kind, key) {
  if (kind === "claude") {
    return (
      <svg viewBox="0 0 1200 1200" width="12" height="12" fill="none" aria-hidden="true">
        <path d={CLAUDE_RAYS_PATH} stroke="#D97757" strokeWidth="76" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    );
  }
  if (kind === "openai") {
    return (
      <svg viewBox="0 0 24 24" width="12" height="12" fill="none" aria-hidden="true">
        <path d={OPENAI_KNOT_PATH} stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    );
  }
  if (kind === "gemini") {
    const gradId = `cw-gem-${key}`;
    return (
      <svg viewBox="0 0 24 24" width="12" height="12" fill="none" aria-hidden="true">
        <defs>
          <linearGradient id={gradId} x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor="#1C7DFF" />
            <stop offset="50%" stopColor="#1C69FF" />
            <stop offset="100%" stopColor="#B04DFF" />
          </linearGradient>
        </defs>
        <path d={GEMINI_STAR_PATH} fill={`url(#${gradId})`} />
      </svg>
    );
  }
  return undefined;
}

const noop = () => {};

function ContextWindowCell({ props }) {
  const hostRef = useRef(null);
  const width = props.width ?? 360;

  useEffect(() => {
    const root = hostRef.current;
    if (!root || !props.open_part) return;
    const target = (props.parts ?? []).find((p) => p.id === props.open_part);
    if (!target) return;
    const buttons = root.querySelectorAll(".ui-cw__parts button");
    for (const btn of buttons) {
      if (btn.textContent?.includes(target.label)) {
        flushSync(() => btn.click());
        break;
      }
    }
  }, []);

  return (
    <div ref={hostRef} style={{ width }}>
      <ContextWindow
        parts={props.parts ?? []}
        limit={props.limit}
        title={props.title}
        model={props.model}
        modelIcon={
          props.model_icon
            ? brandIcon(props.model_icon, `${width}-${props.model ?? "m"}`)
            : undefined
        }
        action={
          props.action_label
            ? { label: props.action_label, onClick: noop }
            : undefined
        }
        warnAt={props.warn_at}
        cells={props.cells}
        columns={props.columns}
      />
    </div>
  );
}

export default function render(props) {
  return <ContextWindowCell props={props} />;
}
