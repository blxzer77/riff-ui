// Maps a stories/combobox.json cell to riff-uiux's <Combobox>.

import { Combobox } from "@riff/component";

export const freezeCss = `
  .ui-cbx *, .ui-cbx *::before, .ui-cbx *::after {
    animation: none !important;
    transition: none !important;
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

export default function cell({
  width = 300,
  stageWidth,
  stageHeight,
  options = [],
  ...rest
}) {
  const mapped = options.map((opt) => ({
    ...opt,
    icon: opt.icon ? <DirectSvgIcon name={opt.icon} size={16} /> : undefined,
  }));
  const style = stageHeight != null
    ? { width: stageWidth ?? width, height: stageHeight, position: "relative" }
    : { width };

  return (
    <div style={style}>
      <Combobox {...rest} options={mapped} />
    </div>
  );
}
