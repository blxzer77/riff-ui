import { DecisionTree } from "@riff/component";

export const freezeCss = `
  .ui-dct, .ui-dct * {
    animation: none !important;
    transition: none !important;
  }
  .ui-dct h2 {
    font-family: inherit;
    margin: 0;
  }
`;

function mapEffect(eff) {
  if (typeof eff === "string") return eff;
  if (eff && eff.note) {
    return [
      {
        text: eff.text,
        note: eff.note,
        ...(eff.source ? { source: eff.source } : {}),
      },
    ];
  }
  return eff?.text ?? "";
}

function mapDecision(d) {
  return {
    id: d.id,
    agent: d.agent,
    ...(d.model ? { model: d.model } : {}),
    ...(d.risk ? { risk: d.risk } : {}),
    question: d.question,
    ...(d.context ? { context: d.context } : {}),
    options: (d.options ?? []).map((o) => {
      const isPick = Boolean(o.pick ?? o.recommended);
      return {
        id: o.id,
        label: o.label,
        ...(isPick ? { pick: true, recommended: true } : {}),
        ...(o.outcome ? { outcome: o.outcome } : {}),
        effects: (o.effects ?? []).map(mapEffect),
      };
    }),
  };
}

export default function render(props) {
  const decisions = (props.decisions ?? []).map(mapDecision);
  const width = props.width ?? 880;
  return (
    <div style={{ width }}>
      <DecisionTree
        decisions={decisions}
        allowOther={props.allowOther ?? true}
        title={props.title ?? "Decisions"}
      />
    </div>
  );
}
