import { AgentPlan } from "@riff/component";

export const freezeCss = `
  .ui-pl *,
  .ui-pl *::before,
  .ui-pl *::after {
    animation: none !important;
  }
  .ui-pl__draw {
    stroke-dashoffset: 0 !important;
  }
  .ui-pl :is(h2, h3, h4) {
    font-family: inherit;
  }
`;

export default function cell(props) {
  const width = props.width ?? 460;
  return (
    <div style={{ width }}>
      <AgentPlan
        steps={props.steps ?? []}
        status={props.status ?? "draft"}
        title={props.title}
        estimate={props.estimate}
        onRun={props.runnable === false ? undefined : () => {}}
        onCancel={props.cancelable ? () => {} : undefined}
        onRetry={props.retryable ? () => {} : undefined}
      />
    </div>
  );
}
