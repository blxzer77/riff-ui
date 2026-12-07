// Maps a stories/usage-meter.json cell to riff-uiux's <UsageMeter>.

import { UsageMeter } from "@riff/component";

// UsageMeter animates numbers from 0 over 1200ms unless prefers-reduced-motion
// matches. Override matchMedia for that query so the static reference snapshot
// captures the final settled values deterministically.
if (typeof window !== "undefined" && window.matchMedia) {
  const orig = window.matchMedia.bind(window);
  window.matchMedia = (query) => {
    if (typeof query === "string" && query.includes("prefers-reduced-motion")) {
      return {
        matches: true,
        media: query,
        onchange: null,
        addEventListener() {},
        removeEventListener() {},
        addListener() {},
        removeListener() {},
        dispatchEvent() {
          return false;
        },
      };
    }
    return orig(query);
  };
}

export const freezeCss = `
  .ui-um *, .ui-um *::before, .ui-um *::after {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell({ width, ...rest }) {
  const el = <UsageMeter {...rest} />;
  return width ? <div style={{ width }}>{el}</div> : el;
}
