import { CostWaterfall } from "@riff/component";

export const freezeCss = `
  .ui-cwf, .ui-cwf * {
    animation: none !important;
    transition: none !important;
  }
  .ui-cwf h2 {
    font-family: inherit;
    margin: 0;
  }
`;

function mapStep(s) {
  return {
    id: s.id,
    name: s.label,
    label: s.label,
    kind: s.kind ?? "llm",
    ...(s.model ? { model: s.model } : {}),
    cost: s.cost ?? 0,
    tokensIn: s.tokensIn ?? 0,
    tokensOut: s.tokensOut ?? 0,
    duration: s.durationMs ?? 0,
    durationMs: s.durationMs ?? 0,
    status: s.status ?? "done",
    ...(s.input ? { input: s.input } : {}),
    ...(s.output ? { output: s.output } : {}),
    ...(s.error ? { error: s.error } : {}),
    ...(Array.isArray(s.children) ? { children: s.children.map(mapStep) } : {}),
  };
}

export default function render(props) {
  const width = props.width ?? 820;
  const steps = (props.steps ?? []).map(mapStep);
  return (
    <div style={{ width }}>
      <CostWaterfall
        title={props.title ?? "Run cost"}
        task={props.task}
        steps={steps}
        status={props.status}
        defaultMode={props.defaultMode}
        defaultOpenId={props.defaultOpenId}
        defaultCollapsed={props.defaultCollapsed}
      />
    </div>
  );
}
