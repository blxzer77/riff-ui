import { MissionControl } from "@riff/component";

export const freezeCss = `
  .ui-agf__spin, .ui-ai__spin { animation-delay: -@@FREEZE_MS@@ms !important; animation-play-state: paused !important; }
  .ui-agf__amount { animation: none !important; }
`;

const NOW = 1760000000000;
const M = 60000;
const t = (mins) => NOW - mins * M;

const AGENTS = [
  {
    id: "launch",
    name: "Launch lead",
    model: "Opus 5.5",
    status: "running",
    task: "Launch the new pricing page by Friday",
    cost: 1.42,
    started: t(26),
    children: [
      {
        id: "research",
        name: "Researcher",
        model: "Sonnet 5.5",
        status: "done",
        task: "Compare the pricing of five competitors",
        cost: 0.18,
        started: t(24),
        ended: t(9),
      },
      {
        id: "writer",
        name: "Writer",
        model: "Sonnet 5.5",
        status: "running",
        task: "Write the copy for the three plans",
        cost: 0.21,
        started: t(18),
      },
      {
        id: "release",
        name: "Release",
        model: "GPT-6 Sol",
        status: "waiting",
        task: "Merge the checkout fix",
        ask: "All 212 tests are green – merge to main?",
        cost: 0.34,
        started: t(14),
      },
    ],
  },
  {
    id: "support",
    name: "Support lead",
    model: "Sonnet 5.5",
    status: "running",
    task: "Answer the open tickets in the queue",
    cost: 0.96,
    started: t(29),
    children: [
      {
        id: "billing",
        name: "Billing",
        model: "Sonnet 5.5",
        status: "failed",
        task: "Refund $240 to Acme Corp",
        error: "Stripe declined the refund – the card on file expired",
        cost: 0.06,
        started: t(21),
        ended: t(17),
      },
    ],
  },
  {
    id: "ops",
    name: "Ops",
    model: "Gemini 3.8 Flash",
    status: "waiting",
    task: "Rotate the API keys",
    ask: "Rotate the Stripe keys in production now?",
    cost: 0.05,
    started: t(11),
  },
];

const EVENTS = [
  {
    id: "e1",
    agent: "support",
    at: t(40),
    kind: "done",
    title: "Answered support tickets",
    detail: "first reply in 2 min",
    count: 38,
  },
  {
    id: "e2",
    agent: "research",
    at: t(9),
    kind: "done",
    title: "Compared competitor pricing",
    detail: "5 companies",
  },
  {
    id: "e3",
    agent: "ops",
    at: t(23),
    kind: "done",
    title: "Synced the CRM",
    count: 1312,
  },
  {
    id: "e4",
    agent: "billing",
    at: t(17),
    kind: "failed",
    title: "Refund to Acme Corp",
    detail: "card on file expired",
  },
  {
    id: "e5",
    agent: "release",
    at: t(14),
    kind: "needs",
    title: "Merge the checkout fix",
    detail: "all 212 tests green",
  },
  {
    id: "e6",
    agent: "writer",
    at: t(36),
    kind: "done",
    title: "Drafted the plan names",
    count: 3,
  },
  {
    id: "e7",
    agent: "ops",
    at: t(11),
    kind: "needs",
    title: "Rotate the API keys",
    detail: "production",
  },
];

export default function cell(props) {
  const width = props.width ?? 1060;
  return (
    <div style={{ width }}>
      <MissionControl
        agents={AGENTS}
        events={EVENTS}
        since={t(45)}
        now={NOW}
        filter={props.filter ?? "all"}
      />
    </div>
  );
}
