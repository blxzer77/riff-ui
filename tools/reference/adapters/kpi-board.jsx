import { KPIBoard } from "@riff/component";

if (typeof window !== "undefined") {
  const orig = window.matchMedia.bind(window);
  window.matchMedia = (q) =>
    q.includes("prefers-reduced-motion")
      ? {
          matches: true,
          media: q,
          onchange: null,
          addListener() {},
          removeListener() {},
          addEventListener() {},
          removeEventListener() {},
          dispatchEvent: () => false,
        }
      : orig(q);
}

export const freezeCss = `
  .ui-kb, .ui-kb *, .ui-stat, .ui-stat *, .ui-tr, .ui-tr * {
    animation: none !important;
    transition: none !important;
  }
`;

const LABELS_7 = ["6 Oct", "7 Oct", "8 Oct", "9 Oct", "10 Oct", "11 Oct", "Today"];
const LABELS_30 = [
  "13 Sep", "16 Sep", "19 Sep", "22 Sep", "25 Sep",
  "28 Sep", "1 Oct", "4 Oct", "7 Oct", "Today",
];

const DATA = {
  "7d": {
    stats: [
      {
        id: "revenue",
        label: "Total revenue",
        kind: "money",
        labels: LABELS_7,
        values: [148, 162, 155, 179, 192, 184, 210],
        previous: 1090,
      },
      {
        id: "emails",
        label: "Emails sent",
        kind: "count",
        labels: LABELS_7,
        values: [1520, 1680, 1490, 1740, 1810, 1620, 1890],
        previous: 11100,
      },
      {
        id: "refunds",
        label: "Refunds",
        kind: "count",
        labels: LABELS_7,
        values: [5, 4, 6, 3, 4, 2, 3],
        previous: 34,
        lowerIsBetter: true,
      },
    ],
    overview: {
      title: "Sales overview",
      labels: LABELS_7,
      current: [122, 138, 131, 154, 169, 160, 185],
      previous: [104, 112, 108, 119, 126, 121, 134],
      segments: {
        pro: {
          current: [78, 88, 84, 98, 108, 102, 118],
          previous: [66, 72, 69, 76, 80, 77, 86],
        },
      },
    },
    focus: {
      title: "Pro license",
      note: "One-time",
      metric: "Licenses sold",
      unit: "licenses",
      labels: LABELS_7,
      values: [18, 22, 19, 25, 29, 26, 31],
      previous: 152,
    },
  },
  "30d": {
    stats: [
      {
        id: "revenue",
        label: "Total revenue",
        kind: "money",
        labels: LABELS_30,
        values: [420, 465, 448, 512, 540, 525, 588, 610, 594, 648],
        previous: 4520,
      },
      {
        id: "emails",
        label: "Emails sent",
        kind: "count",
        labels: LABELS_30,
        values: [4120, 4480, 4390, 4620, 4810, 4590, 4920, 5140, 4980, 5260],
        previous: 44100,
      },
      {
        id: "refunds",
        label: "Refunds",
        kind: "count",
        labels: LABELS_30,
        values: [14, 12, 15, 11, 10, 12, 9, 8, 9, 7],
        previous: 132,
        lowerIsBetter: true,
      },
    ],
    overview: {
      title: "Sales overview",
      labels: LABELS_30,
      current: [340, 382, 368, 415, 442, 428, 476, 504, 492, 540],
      previous: [288, 304, 296, 318, 336, 329, 352, 368, 358, 384],
      segments: {
        pro: {
          current: [218, 244, 236, 266, 282, 274, 304, 322, 314, 346],
          previous: [184, 194, 189, 204, 215, 210, 225, 236, 229, 246],
        },
      },
    },
    focus: {
      title: "Pro license",
      note: "One-time",
      metric: "Licenses sold",
      unit: "licenses",
      labels: LABELS_30,
      values: [54, 62, 58, 71, 78, 74, 83, 88, 84, 92],
      previous: 664,
    },
  },
};

const RANGES = [
  { id: "7d", label: "Last 7 days" },
  { id: "30d", label: "Last 30 days" },
];

const SEGMENTS = [
  { id: "all", label: "All items" },
  { id: "pro", label: "Pro" },
];

export default function render() {
  return (
    <div style={{ width: 920 }}>
      <KPIBoard
        data={DATA}
        ranges={RANGES}
        defaultRange="30d"
        segments={SEGMENTS}
        defaultSegment="all"
        compareLabel="vs. last period"
        title="Dashboard"
        setup={{ label: "Set up", onClick: () => {} }}
        action={{ label: "See full analytics", onClick: () => {} }}
      />
    </div>
  );
}
