import { ClientContext } from "@riff/component";

export const freezeCss = `
  .ui-cx, .ui-cx * {
    animation: none !important;
    transition: none !important;
  }
  .ui-cx__name {
    font-family: inherit;
    color: inherit;
  }
  .ui-cx__spark path {
    stroke-dashoffset: 0 !important;
  }
  .ui-cx__spark circle {
    opacity: 1 !important;
  }
`;

const PEOPLE = {
  lena: { name: "Lena Hart" },
  jonas: { name: "Jonas Weber" },
  mara: { name: "Mara Novak" },
  theo: { name: "Theo Brandt" },
};

const ME = { name: "Sofia Lind" };

const CLIENTS = [
  {
    id: "northwind",
    name: "Northwind Logistics",
    meta: "Northwind Logistics GmbH · EUR · Fiscal year ends Dec 31",
    mark: { letter: "N", bg: "#0190fe", fg: "#ffffff" },
    kpis: [
      {
        label: "MRR",
        value: "€48.2k",
        previous: "€44.9k",
        delta: 7.4,
        points: [31, 33, 32, 35, 36, 35, 38, 40, 41, 44],
        color: "#4fb0fe",
      },
      {
        label: "Cash",
        value: "€612k",
        previous: "€648k",
        delta: -5.6,
        points: [44, 43, 43, 41, 40, 41, 38, 37, 36, 35],
        color: "#14b3f0",
      },
      {
        label: "Gross margin",
        value: "64.1%",
        previous: "62.8%",
        delta: 1.3,
        points: [30, 31, 30, 32, 31, 33, 32, 33, 34, 34],
        color: "#a651f0",
      },
      {
        label: "Net burn",
        value: "€36.0k",
        previous: "€41.5k",
        delta: -13.3,
        points: [42, 41, 43, 40, 39, 38, 39, 36, 35, 33],
        color: "#ee3e9e",
      },
    ],
    reports: [
      {
        name: "Monthly P&L",
        when: "1d ago",
        summary:
          "Revenue up 7% on the new Hamburg routes; freight costs flat, so margin improved by 1.3 points.",
      },
      {
        name: "Cash runway",
        when: "6d ago",
        summary:
          "17 months at the current burn. The Q1 fleet lease pushes it to 15 if signed in January.",
      },
      {
        name: "Board pack Q3",
        when: "2w ago",
        summary:
          "Highlights, KPIs and the three decisions for the board: pricing, fleet lease and the Nordics pilot.",
      },
    ],
    context: [
      {
        id: "n1",
        kind: "note",
        author: PEOPLE.lena,
        when: "today",
        text: "CFO wants every figure in the @Monthly P&L in EUR, also for the Danish entity – no converted totals.",
      },
      {
        id: "n2",
        kind: "report",
        author: PEOPLE.jonas,
        when: "1d ago",
        report: "Monthly P&L",
      },
      {
        id: "n3",
        kind: "files",
        author: PEOPLE.jonas,
        when: "2d ago",
        files: [
          { name: "budget-2027.pdf", type: "pdf" },
          { name: "fleet-costs-Q3.xlsx", type: "xlsx" },
        ],
      },
      {
        id: "n4",
        kind: "note",
        author: PEOPLE.lena,
        when: "4d ago",
        text: "Renewal talks start in November. They'll ask for a lower rate if the Nordics pilot slips – keep the @Cash runway current.",
      },
      {
        id: "n5",
        kind: "integration",
        when: "1w ago",
        app: "Stripe",
        connected: true,
      },
    ],
  },
  {
    id: "lumen",
    name: "Lumen Labs",
    meta: "Lumen Labs, Inc. · GBP · Fiscal year ends Mar 31",
    mark: { letter: "L", bg: "#f28a2e", fg: "#ffffff" },
    kpis: [
      {
        label: "ARR",
        value: "£1.84m",
        previous: "£1.62m",
        delta: 13.6,
        points: [20, 22, 23, 25, 27, 28, 30, 33, 35, 38],
        color: "#4fb0fe",
      },
      {
        label: "Cash",
        value: "£980k",
        previous: "£1.06m",
        delta: -7.5,
        points: [46, 45, 43, 42, 41, 40, 38, 37, 36, 35],
        color: "#14b3f0",
      },
      {
        label: "Gross margin",
        value: "78.0%",
        previous: "77.2%",
        delta: 0.8,
        points: [36, 36, 37, 36, 37, 37, 38, 37, 38, 38],
        color: "#a651f0",
      },
      {
        label: "Runway",
        value: "17 mo",
        previous: "18 mo",
        delta: -5.6,
        points: [40, 39, 39, 38, 37, 37, 36, 35, 35, 34],
        color: "#ee3e9e",
      },
    ],
    reports: [
      {
        name: "Runway forecast",
        when: "today",
        summary: "Hiring four engineers in Q1 shortens the runway from 19 to 17 months.",
      },
    ],
    context: [
      {
        id: "l1",
        kind: "report",
        author: PEOPLE.mara,
        when: "today",
        report: "Runway forecast",
      },
      {
        id: "l2",
        kind: "note",
        author: PEOPLE.mara,
        when: "2d ago",
        text: "Hiring plan adds four engineers in Q1 – reflect it in the @Runway forecast before the board meeting.",
      },
      {
        id: "l3",
        kind: "files",
        author: PEOPLE.theo,
        when: "4d ago",
        files: [{ name: "hiring-plan.doc", type: "doc" }],
      },
    ],
  },
  {
    id: "halcyon",
    name: "Halcyon Health",
    meta: "Halcyon Health Ltd · USD · Fiscal year ends Jun 30",
    mark: { letter: "H", bg: "#0b8576", fg: "#ffffff" },
    kpis: [
      {
        label: "Revenue",
        value: "$212k",
        previous: "$198k",
        delta: 7.1,
        points: [30, 29, 31, 33, 32, 34, 35, 34, 36, 37],
        color: "#4fb0fe",
      },
      {
        label: "Cash",
        value: "$1.21m",
        previous: "$1.19m",
        delta: 1.7,
        points: [38, 38, 39, 38, 39, 40, 39, 40, 41, 41],
        color: "#14b3f0",
      },
      {
        label: "Gross margin",
        value: "58.3%",
        previous: "59.0%",
        delta: -0.7,
        points: [36, 35, 36, 35, 35, 34, 35, 34, 34, 33],
        color: "#a651f0",
      },
      {
        label: "Net profit",
        value: "$18.4k",
        previous: "$12.0k",
        delta: 53.3,
        points: [20, 21, 19, 22, 24, 23, 26, 27, 29, 31],
        color: "#ee3e9e",
      },
    ],
    reports: [
      {
        name: "Clinic margins",
        when: "3d ago",
        summary: "Two of nine clinics run below 40% margin; both opened this year.",
      },
    ],
    context: [
      {
        id: "h1",
        kind: "note",
        author: PEOPLE.theo,
        when: "yesterday",
        text: "New clinics need 12 months before they count in the @Clinic margins comparison.",
      },
      {
        id: "h2",
        kind: "integration",
        when: "2w ago",
        app: "Stripe",
        connected: true,
      },
    ],
  },
];

export default function render(props) {
  if (props.variant === "lumen") {
    return (
      <div style={{ width: 640 }}>
        <ClientContext clients={[CLIENTS[1], CLIENTS[0], CLIENTS[2]]} me={ME} />
      </div>
    );
  }
  return (
    <div style={{ width: 900 }}>
      <ClientContext clients={CLIENTS} me={ME} />
    </div>
  );
}
