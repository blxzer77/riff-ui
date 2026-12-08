import { RunInspector } from "@riff/component";

export const freezeCss = `
  .ui-agt__spin { animation-delay: -@@FREEZE_MS@@ms !important; animation-play-state: paused !important; }
  .ui-rin__bar { animation: none !important; }
  .ui-agt__amount { animation: none !important; }
`;

const SAMPLE_RUN = {
  id: "main",
  name: "Orchestrator",
  kind: "agent",
  status: "running",
  start: 0,
  model: "Opus 5.5",
  task: "Launch the new pricing page by Friday",
  children: [
    {
      id: "plan",
      name: "Plan the launch",
      kind: "llm",
      status: "done",
      start: 200,
      end: 7100,
      model: "Opus 5.5",
      tokensIn: 6200,
      tokensOut: 900,
      cost: 0.03,
      output: "Split into 3 streams: research, copy, checkout",
    },
    {
      id: "researcher",
      name: "Researcher",
      kind: "agent",
      status: "done",
      start: 7400,
      end: 28000,
      model: "Sonnet 5.5",
      task: "Compare five competitors' tiers",
      children: [
        {
          id: "search",
          name: "Fetch pricing pages",
          kind: "tool",
          status: "done",
          start: 7800,
          end: 15200,
          tool: "web.fetch",
          args: { urls: 5 },
          result: "5 pricing pages parsed",
        },
        {
          id: "synth",
          name: "Synthesize tiers",
          kind: "llm",
          status: "done",
          start: 15600,
          end: 27400,
          model: "Sonnet 5.5",
          tokensIn: 8400,
          tokensOut: 1900,
          cost: 0.06,
          output: "Free / Pro ($8) / Team ($12)",
        },
      ],
    },
    {
      id: "writer",
      name: "Writer",
      kind: "agent",
      status: "done",
      start: 10000,
      end: 36000,
      model: "Sonnet 5.5",
      task: "Write copy for the three plans",
      children: [
        {
          id: "draft",
          name: "Draft plan copy",
          kind: "llm",
          status: "done",
          start: 11000,
          end: 29500,
          model: "Sonnet 5.5",
          tokensIn: 9800,
          tokensOut: 4100,
          cost: 0.091,
          output: "Free: Start for free · Pro: For growing teams · Team: Everything, together",
        },
        {
          id: "save",
          name: "Save draft",
          kind: "tool",
          status: "done",
          start: 30000,
          end: 35400,
          tool: "notion.update_page",
          args: { page: "Launch / Pricing copy v1" },
          result: "Page updated – 3 sections",
        },
      ],
    },
    {
      id: "coder",
      name: "Coder",
      kind: "agent",
      status: "running",
      start: 14000,
      model: "GPT-6 Sol",
      task: "Build the page and wire up checkout",
      children: [
        {
          id: "code",
          name: "Write pricing page",
          kind: "llm",
          status: "done",
          start: 15000,
          end: 31000,
          model: "GPT-6 Sol",
          tokensIn: 18400,
          tokensOut: 6200,
          cost: 0.162,
          output: "pricing/page.tsx, PlanCard.tsx – 412 lines",
        },
        {
          id: "tests",
          name: "Run checkout tests",
          kind: "tool",
          status: "failed",
          start: 32000,
          end: 41000,
          tool: "run_tests",
          args: { command: "pnpm test checkout" },
          error: "2 of 14 checkout tests fail – coupon codes aren't applied to seat prices",
        },
        {
          id: "fix",
          name: "Fix coupon handling",
          kind: "llm",
          status: "running",
          start: 42000,
          model: "GPT-6 Sol",
          tokensIn: 12600,
          tokensOut: 1100,
          cost: 0.054,
        },
      ],
    },
  ],
};

const SUPERVISOR = {
  id: "inspector",
  name: "Inspector",
  kind: "agent",
  status: "running",
  start: 600,
  model: "Haiku 5.5",
  task: "Watches cost, errors and what reaches main",
  children: [
    {
      id: "budget",
      name: "Check budget",
      kind: "tool",
      status: "done",
      start: 2000,
      end: 6500,
      tool: "budget.check",
      result: "Within budget – 6% used",
    },
    {
      id: "review",
      name: "Review failed tests",
      kind: "llm",
      status: "done",
      start: 41500,
      end: 45500,
      model: "Haiku 5.5",
      tokensIn: 4200,
      tokensOut: 310,
      cost: 0.004,
      output: "Retry allowed – only touches checkout/coupon.ts",
    },
  ],
};

export default function cell(props) {
  const width = props.width ?? 1020;
  return (
    <div style={{ width }}>
      <RunInspector
        run={SAMPLE_RUN}
        supervisor={props.supervisor ? SUPERVISOR : undefined}
        now={48000}
        startedAt={1760000000000}
        selected={props.selected ?? null}
        call={props.call ?? null}
      />
    </div>
  );
}
