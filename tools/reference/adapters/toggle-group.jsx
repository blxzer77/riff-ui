// Maps a stories/toggle-group.json cell to riff-uiux's <ToggleGroup>.

import { ToggleGroup } from "@riff/component";

export const freezeCss = `
  .ui-tgl *, .ui-tgl *::before, .ui-tgl *::after {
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

export default function cell({ width, items = [], ...rest }) {
  const mapped = items.map((it) => ({
    ...it,
    icon: it.icon ? <DirectSvgIcon name={it.icon} /> : undefined,
  }));
  const el = <ToggleGroup {...rest} items={mapped} />;
  return width != null ? <div style={{ width }}>{el}</div> : el;
}
