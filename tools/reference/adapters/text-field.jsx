// Maps a stories/text-field.json cell to riff-uiux's <TextField>.

import { useEffect, useRef } from "react";
import { TextField } from "@riff/component";

export const freezeCss = `
  .ui-tf *, .ui-tf *::before, .ui-tf *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-tf__check {
    stroke-dashoffset: 0 !important;
  }
`;

/** Direct <svg> element so `.ui-tf__affix[data-side]:has(> svg)` matches cleanly. */
function DirectSvgIcon({ name, size = 16 }) {
  const raw = window.__RIFF_ICONS__?.[name];
  if (!raw) return null;
  const vbMatch = raw.match(/viewBox="([^"]+)"/);
  const viewBox = vbMatch ? vbMatch[1] : "0 0 24 24";
  const inner = raw.replace(/^<svg[^>]*>/, "").replace(/<\/svg>\s*$/, "");
  return (
    <svg
      viewBox={viewBox}
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      dangerouslySetInnerHTML={{ __html: inner }}
    />
  );
}

function TextFieldCell({
  width = 260,
  prefixIcon,
  suffixIcon,
  prefix,
  suffix,
  invalid,
  error,
  revealed,
  copied,
  monospace,
  defaultValue,
  ...rest
}) {
  const hostRef = useRef(null);

  useEffect(() => {
    const root = hostRef.current;
    if (!root) return;
    if (revealed) {
      const btn = root.querySelector('button[aria-label="Show password"]');
      if (btn) btn.click();
    }
    if (copied) {
      // Stub clipboard in headless Chrome so React's own click handler switches to <CheckIcon />.
      try {
        Object.defineProperty(navigator, "clipboard", {
          configurable: true,
          value: { writeText: () => Promise.resolve() },
        });
      } catch {
        // Fallback if navigator.clipboard is non-configurable.
      }
      const btn = root.querySelector('button[aria-label="Copy"]');
      if (btn) btn.click();
    }
  }, [revealed, copied]);

  return (
    <div ref={hostRef} style={{ width }}>
      <TextField
        {...rest}
        defaultValue={defaultValue}
        prefix={prefixIcon ? <DirectSvgIcon name={prefixIcon} size={16} /> : prefix}
        suffix={suffixIcon ? <DirectSvgIcon name={suffixIcon} size={16} /> : suffix}
        error={error ?? (invalid ? true : undefined)}
        inputClassName={monospace ? "ui-tf-mono" : undefined}
      />
      {monospace && (
        <style>{`.ui-tf-mono { font-family: var(--riff-mono, ui-monospace, monospace) !important; }`}</style>
      )}
    </div>
  );
}

export default function cell(props) {
  return <TextFieldCell {...props} />;
}
