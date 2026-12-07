import { ApprovalGates } from "@riff/component";

export const freezeCss = `
  .ui-gate *,
  .ui-gate *::before,
  .ui-gate *::after {
    animation: none !important;
  }
  .ui-gate__pulse {
    animation: none !important;
  }
  .ui-gate__card {
    animation: none !important;
  }
  .ui-gate :is(h2, h3, h4) {
    font-family: inherit;
  }
`;

function mapGate(gate) {
  const status = gate.status === "pending" || !gate.status ? "open" : gate.status;
  const diff = Array.isArray(gate.diff)
    ? gate.diff.map((file) => ({
        ...file,
        lines: (file.lines ?? []).map((line) => ({
          ...line,
          type: line.type ?? line.kind ?? "ctx",
        })),
      }))
    : undefined;
  return {
    ...gate,
    status,
    ...(diff ? { diff } : {}),
  };
}

export default function cell(props) {
  const width = props.width ?? 600;
  const gates = (props.gates ?? []).map(mapGate);
  return (
    <div style={{ width }}>
      <ApprovalGates
        title={props.title}
        task={props.task}
        live={props.live}
        gates={gates}
      />
    </div>
  );
}
