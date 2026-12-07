// Maps a stories/segmented-control.json cell to riff-uiux's <SegmentedControl>.

import { SegmentedControl } from "@riff/component";

export const freezeCss = `
  .ui-seg *, .ui-seg *::before, .ui-seg *::after {
    animation: none !important;
    transition: none !important;
  }
`;

function DirectSvgIcon({ name }) {
  const raw = window.__RIFF_ICONS__?.[name];
  if (!raw) return null;
  const vbMatch = raw.match(/viewBox="([^"]+)"/);
  const viewBox = vbMatch ? vbMatch[1] : "0 0 24 24";
  const inner = raw.replace(/^<svg[^>]*>/, "").replace(/<\/svg>\s*$/, "");
  return (
    <svg
      viewBox={viewBox}
      width="100%"
      height="100%"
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

export default function cell({ width, options = [], ...rest }) {
  const mapped = options.map((opt) => ({
    ...opt,
    icon: opt.icon ? <DirectSvgIcon name={opt.icon} /> : undefined,
  }));
  const el = <SegmentedControl {...rest} options={mapped} />;
  return width != null ? <div style={{ width }}>{el}</div> : el;
}
