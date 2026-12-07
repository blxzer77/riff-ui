import { CoverFlow } from "@riff/component";

export const freezeCss = `
  .ui-cf__caption-in {
    animation: none !important;
    opacity: 1 !important;
    transform: none !important;
    filter: none !important;
  }
`;

function svgDataUri(body) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="280" height="280" viewBox="0 0 280 280">${body}</svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

const ART_SVGS = {
  "low-tide": svgDataUri(
    `<defs>
      <linearGradient id="bg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="280" y2="280">
        <stop offset="0%" stop-color="#0f2942"/>
        <stop offset="50%" stop-color="#2b6777"/>
        <stop offset="100%" stop-color="#84b6b8"/>
      </linearGradient>
      <linearGradient id="hz" gradientUnits="userSpaceOnUse" x1="0" y1="176" x2="0" y2="280">
        <stop offset="0%" stop-color="#0b1e30" stop-opacity="0.55"/>
        <stop offset="100%" stop-color="#07131f" stop-opacity="0.82"/>
      </linearGradient>
    </defs>
    <rect width="280" height="280" fill="url(#bg)"/>
    <circle cx="140" cy="118" r="62" fill="#e8f1f2" fill-opacity="0.22"/>
    <rect x="0" y="176" width="280" height="104" fill="url(#hz)"/>
    <circle cx="140" cy="118" r="34" fill="#f3ece1" fill-opacity="0.92"/>`
  ),
  "night-drive": svgDataUri(
    `<defs>
      <linearGradient id="bg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="280" y2="280">
        <stop offset="0%" stop-color="#101322"/>
        <stop offset="50%" stop-color="#26214a"/>
        <stop offset="100%" stop-color="#5d346b"/>
      </linearGradient>
    </defs>
    <rect width="280" height="280" fill="url(#bg)"/>
    <circle cx="196" cy="92" r="74" fill="#f472b6" fill-opacity="0.24"/>
    <circle cx="86" cy="206" r="86" fill="#38bdf8" fill-opacity="0.20"/>
    <circle cx="196" cy="92" r="28" fill="#fde68a" fill-opacity="0.90"/>`
  ),
  "paper-moon": svgDataUri(
    `<defs>
      <linearGradient id="bg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="280">
        <stop offset="0%" stop-color="#ece7df"/>
        <stop offset="50%" stop-color="#d8cfc2"/>
        <stop offset="100%" stop-color="#b7aa99"/>
      </linearGradient>
    </defs>
    <rect width="280" height="280" fill="url(#bg)"/>
    <circle cx="140" cy="140" r="78" fill="none" stroke="#262320" stroke-width="1.5" stroke-opacity="0.28"/>
    <circle cx="140" cy="140" r="52" fill="#262320" fill-opacity="0.88"/>
    <circle cx="162" cy="124" r="46" fill="#e7e1d7" fill-opacity="0.95"/>`
  ),
  alpenglow: svgDataUri(
    `<defs>
      <linearGradient id="bg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="280" y2="280">
        <stop offset="0%" stop-color="#241734"/>
        <stop offset="50%" stop-color="#8b2f5c"/>
        <stop offset="100%" stop-color="#f08a5d"/>
      </linearGradient>
    </defs>
    <rect width="280" height="280" fill="url(#bg)"/>
    <circle cx="140" cy="134" r="78" fill="#ffd3a5" fill-opacity="0.28"/>
    <circle cx="140" cy="134" r="44" fill="#fff1dc" fill-opacity="0.94"/>
    <rect x="0" y="186" width="280" height="94" fill="#1c1026" fill-opacity="0.72"/>
    <rect x="0" y="186" width="280" height="4" fill="#f7b277" fill-opacity="0.45"/>`
  ),
  cobalt: svgDataUri(
    `<defs>
      <linearGradient id="bg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="280" y2="280">
        <stop offset="0%" stop-color="#0c1b47"/>
        <stop offset="50%" stop-color="#1d4ed8"/>
        <stop offset="100%" stop-color="#60a5fa"/>
      </linearGradient>
    </defs>
    <rect width="280" height="280" fill="url(#bg)"/>
    <circle cx="96" cy="174" r="74" fill="#dbeafe" fill-opacity="0.22"/>
    <circle cx="186" cy="98" r="46" fill="#eff6ff" fill-opacity="0.88"/>
    <circle cx="186" cy="98" r="16" fill="#1e3a8a" fill-opacity="0.92"/>`
  ),
  "amber-drift": svgDataUri(
    `<defs>
      <linearGradient id="bg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="280" y2="280">
        <stop offset="0%" stop-color="#3b1d0f"/>
        <stop offset="50%" stop-color="#b45309"/>
        <stop offset="100%" stop-color="#f59e0b"/>
      </linearGradient>
    </defs>
    <rect width="280" height="280" fill="url(#bg)"/>
    <circle cx="140" cy="140" r="84" fill="none" stroke="#fef3c7" stroke-width="2" stroke-opacity="0.35"/>
    <circle cx="140" cy="140" r="56" fill="#fde68a" fill-opacity="0.26"/>
    <circle cx="140" cy="140" r="30" fill="#fffbeb" fill-opacity="0.92"/>`
  ),
  moss: svgDataUri(
    `<defs>
      <linearGradient id="bg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="280" y2="280">
        <stop offset="0%" stop-color="#10241c"/>
        <stop offset="50%" stop-color="#1f513f"/>
        <stop offset="100%" stop-color="#6ea388"/>
      </linearGradient>
    </defs>
    <rect width="280" height="280" fill="url(#bg)"/>
    <circle cx="104" cy="102" r="66" fill="#d1fae5" fill-opacity="0.22"/>
    <circle cx="184" cy="188" r="58" fill="#0b1c15" fill-opacity="0.45"/>
    <circle cx="140" cy="140" r="36" fill="#ecfdf5" fill-opacity="0.90"/>`
  ),
};

const ITEMS = [
  { id: "low-tide", title: "Low Tide", subtitle: "Maren Sol" },
  { id: "night-drive", title: "Night Drive", subtitle: "Kento Takahashi" },
  { id: "paper-moon", title: "Paper Moon", subtitle: "Sora Lin" },
  { id: "alpenglow", title: "Alpenglow", subtitle: "Nadia Okafor" },
  { id: "cobalt", title: "Cobalt Study", subtitle: "Henrik Lind" },
  { id: "amber-drift", title: "Amber Drift", subtitle: "Tomasz Nowak" },
  { id: "moss", title: "Quiet Moss", subtitle: "Clara Meyer" },
].map((item) => ({
  ...item,
  cover: <img src={ART_SVGS[item.id]} alt="" decoding="sync" draggable={false} />,
}));

export default function render(props) {
  return (
    <div style={{ width: props.width ?? 680 }}>
      <CoverFlow
        items={ITEMS}
        defaultIndex={props.defaultIndex}
        itemWidth={props.itemWidth}
        itemHeight={props.itemHeight}
        angle={props.angle}
        reflection={props.reflection}
        caption={props.caption}
        controls={props.controls}
        ticks={props.ticks}
      />
    </div>
  );
}
