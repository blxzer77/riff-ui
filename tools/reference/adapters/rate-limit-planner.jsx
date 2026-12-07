import { RateLimitPlanner } from "@riff/component";

export const freezeCss = `
  .ui-rlp,
  .ui-rlp *,
  .ui-rlp *::before,
  .ui-rlp *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-rlp h2 {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

function runCurve(run, t) {
  if (t < 0) return 0;
  const rise = Math.max(1, run.rise ?? 20);
  const hl = Math.max(1, run.halfLife ?? 40);
  if (t < rise) {
    const u = t / rise;
    return run.peak * u * u * (3 - 2 * u);
  }
  const dt = t - rise;
  return run.peak * Math.pow(0.5, (Math.sqrt(dt * dt + 784) - 28) / hl);
}

function makeActual(runs, startHour, now) {
  const origin = (startHour ?? 6) * 60;
  const nowRel = (((now - origin) % 1440) + 1440) % 1440;
  const out = new Array(1440).fill(0);
  for (let m = 0; m <= nowRel; m++) {
    let sum = 0;
    for (const run of runs) {
      const s = (((run.start - origin) % 1440) + 1440) % 1440;
      const t = m - s;
      if (t >= 0) sum += runCurve(run, t);
    }
    out[m] = sum * (1.1 + 0.06 * Math.sin(m / 28));
  }
  return out;
}

export default function render(props) {
  const width = props.width ?? 680;
  const rawRuns = props.runs ?? [];
  const runs = rawRuns.map((run) => ({
    ...run,
    at: run.at ?? run.start ?? 0,
  }));
  const actual =
    props.withActual && typeof props.now === "number"
      ? makeActual(rawRuns, props.startHour ?? 6, props.now)
      : undefined;

  return (
    <div style={{ width }}>
      <RateLimitPlanner
        title={props.title}
        limit={props.limit}
        buffer={props.buffer}
        startHour={props.startHour}
        today={props.today}
        checkpoint={props.checkpoint}
        now={props.now}
        actual={actual}
        runs={runs}
      />
    </div>
  );
}
