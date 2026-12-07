import { FallbackChain } from "@riff/component";

const FIXED_NOW = 1_700_000_000_000;
Date.now = () => FIXED_NOW;

export const freezeCss = `
  .ui-fbk,
  .ui-fbk *,
  .ui-fbk *::before,
  .ui-fbk *::after {
    transition: none !important;
    animation: none !important;
  }
`;

export default function cell(props) {
  const attempts = (props.attempts ?? []).map((a) => ({
    id: a.id,
    model: a.model,
    provider: a.provider,
    region: a.region,
    status: a.status,
    startedAt: a.started_ago_ms != null ? FIXED_NOW - a.started_ago_ms : undefined,
    duration: a.duration,
    timeout: a.timeout,
    cost: a.cost,
    reason: a.reason,
    note: a.note,
    details: a.details,
  }));

  return (
    <div style={{ width: props.width ?? 748 }}>
      <FallbackChain
        title={props.title}
        route={props.route}
        attempts={attempts}
        now={FIXED_NOW}
        onRetry={props.with_retry ? () => {} : undefined}
      />
    </div>
  );
}
