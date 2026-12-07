import { ScheduledRuns } from "@riff/component";

export const freezeCss = `
  .ui-sch, .ui-sch *, .ui-sch *::before, .ui-sch *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-sch :where(h2, h3, p) {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

const CLAUDE_RAYS_PATH =
  "M600 600L1083 515M600 600L1018 752M600 600L912 972M600 600L679 1048M600 600L431 1065M600 600L263 883M600 600L117 685M600 600L177 446M600 600L288 228M600 600L523 162M600 600L769 135M600 600L945 311";

const OPENAI_KNOT_PATH =
  "M13.47 14.55L16.29 9.68A4.96 4.96 0 0 0 7.76 4.65M10.53 14.55L16.16 14.55A4.96 4.96 0 0 0 16.24 4.65M9.06 12.00L11.87 16.88A4.96 4.96 0 0 0 20.49 12.00M10.53 9.45L7.71 14.33A4.96 4.96 0 0 0 16.24 19.35M13.47 9.45L7.84 9.45A4.96 4.96 0 0 0 7.76 19.35M14.94 12.00L12.13 7.13A4.96 4.96 0 0 0 3.51 12.00";

const GEMINI_STAR_PATH =
  "M12 1C12 7.075 16.925 12 23 12C16.925 12 12 16.925 12 23C12 16.925 7.075 12 1 12C7.075 12 12 7.075 12 1Z";

function brandLogo(kind, size, key) {
  if (kind === "claude") {
    return (
      <svg viewBox="0 0 1200 1200" width={size} height={size} fill="none" aria-hidden="true">
        <path d={CLAUDE_RAYS_PATH} stroke="#D97757" strokeWidth="82" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    );
  }
  if (kind === "openai") {
    return (
      <svg viewBox="0 0 24 24" width={size} height={size} fill="none" aria-hidden="true">
        <path d={OPENAI_KNOT_PATH} stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    );
  }
  if (kind === "gemini") {
    const gradId = `sch-gem-${key}`;
    return (
      <svg viewBox="0 0 24 24" width={size} height={size} fill="none" aria-hidden="true">
        <defs>
          <linearGradient id={gradId} x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor="#1C7DFF" />
            <stop offset="50%" stopColor="#1C69FF" />
            <stop offset="100%" stopColor="#B04DFF" />
          </linearGradient>
        </defs>
        <path d={GEMINI_STAR_PATH} fill={`url(#${gradId})`} />
      </svg>
    );
  }
  return undefined;
}

export default function render(props) {
  const width = props.width ?? 760;
  const tasks = (props.tasks ?? []).map((t, i) => ({
    id: t.id,
    title: t.title,
    usage: t.usage,
    agent: t.agent,
    detail: t.detail,
    logo: t.logo ? brandLogo(t.logo, 12, `t-${width}-${i}-${t.id}`) : undefined,
    stats: t.stats,
    at: t.at,
  }));
  const agents = props.agents
    ? props.agents.map((a, i) => ({
        name: a.name,
        logo: a.logo ? brandLogo(a.logo, 16, `a-${width}-${i}-${a.name}`) : undefined,
      }))
    : undefined;

  return (
    <div style={{ width }}>
      <ScheduledRuns
        tasks={tasks}
        days={props.days}
        sessions={props.sessions}
        now={props.now}
        limit={props.limit}
        minPiece={props.min_piece}
        agents={agents}
        defaultMode={props.default_mode}
        autoRun={false}
        title={props.title}
        note={props.note}
      />
    </div>
  );
}
