// Maps a stories/select.json cell to riff-uiux's <Select>.

import { useEffect, useRef } from "react";
import { Select } from "@riff/component";

export const freezeCss = `
  .ui-sel *, .ui-sel *::before, .ui-sel *::after, .ui-sel__list {
    animation: none !important;
    transition: none !important;
  }
  .ui-sel__tick {
    stroke-dashoffset: 0 !important;
  }
`;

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

function SelectCell({
  width = 230,
  stageWidth,
  stageHeight,
  defaultOpen,
  options = [],
  invalid,
  error,
  ...rest
}) {
  const hostRef = useRef(null);

  useEffect(() => {
    if (!defaultOpen) return;
    const btn = hostRef.current?.querySelector('button[role="combobox"]');
    if (btn) btn.click();
  }, [defaultOpen]);

  const mapped = options.map((opt) => ({
    ...opt,
    icon: opt.icon ? <DirectSvgIcon name={opt.icon} size={16} /> : undefined,
  }));

  const style = stageHeight != null
    ? { width: stageWidth ?? width, height: stageHeight, position: "relative" }
    : { width };

  return (
    <div ref={hostRef} style={style}>
      <Select
        {...rest}
        options={mapped}
        error={error ?? (invalid ? true : undefined)}
      />
    </div>
  );
}

export default function cell(props) {
  return <SelectCell {...props} />;
}
