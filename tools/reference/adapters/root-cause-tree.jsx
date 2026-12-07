import { RootCauseTree } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-rct, .ui-rct *, .ui-rct *::before, .ui-rct *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-rct h2 {
    font-family: inherit;
    color: inherit;
    margin: 0;
  }
`;

function mapNode(node) {
  return {
    id: node.id,
    title: node.title,
    detail: node.detail,
    status: node.status,
    gate: node.gate,
    icon: node.icon ? <Icon name={node.icon} size={11} /> : undefined,
    files: node.files,
    verdict: node.verdict,
    evidence: node.evidence
      ? {
          kind: node.evidence.kind,
          source: node.evidence.source,
          content: node.evidence.content ?? node.evidence.body,
        }
      : undefined,
    children: node.children ? node.children.map(mapNode) : undefined,
  };
}

const noop = () => {};

export default function cell(props) {
  const failure = mapNode(props.failure);
  const hypotheses = failure.children ?? [];
  return (
    <div style={{ width: props.width ?? 640 }}>
      <RootCauseTree
        title={props.title}
        failure={failure}
        hypotheses={hypotheses}
        gate={props.failure.gate}
        onAction={props.can_action ? noop : undefined}
      />
    </div>
  );
}
