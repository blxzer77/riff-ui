import { ReasoningSummary } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-rs,
  .ui-rs *,
  .ui-rs *::before,
  .ui-rs *::after {
    transition: none !important;
    animation: none !important;
  }
`;

export default function cell(props) {
  const steps = (props.steps ?? []).map((s) => ({
    id: s.id,
    kind: s.kind,
    label: s.label,
    model: s.model,
    ms: s.ms,
    running: s.running,
  }));

  const models = (props.models ?? []).map((m) => ({
    id: m.id,
    name: m.name,
    logo: m.logo ? <Icon name={m.logo} size={13} /> : undefined,
    effort: m.effort,
    role: m.role,
    provider: m.provider,
    tokens: m.tokens,
    cost: m.cost,
    note: m.note,
  }));

  const sources = (props.sources ?? []).map((src) => ({
    id: src.id,
    name: src.name,
    logo: src.logo ? <Icon name={src.logo} size={13} /> : undefined,
    detail: src.detail,
    href: src.href,
  }));

  return (
    <div style={{ width: props.width ?? 420 }}>
      <ReasoningSummary
        steps={steps}
        models={models}
        sources={sources}
        sourceCount={props.source_count}
        running={props.running}
        estimate={props.estimate}
        defaultOpen={props.default_open}
        agent={props.agent}
      />
    </div>
  );
}
