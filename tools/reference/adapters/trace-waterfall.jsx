import { TraceWaterfall } from "@riff/component";

export const freezeCss = `
  .ui-trw,
  .ui-trw *,
  .ui-trw *::before,
  .ui-trw *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-trw h2 {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

function normalizeSpan(span) {
  if (!span) return span;
  const status =
    span.status ?? (span.error ? "failed" : span.end == null ? "running" : "done");
  const out = { ...span, status };
  if (typeof span.tokensIn === "number" || typeof span.tokensOut === "number") {
    out.tokens = { in: span.tokensIn ?? 0, out: span.tokensOut ?? 0 };
  }
  if (Array.isArray(span.children)) {
    out.children = span.children.map(normalizeSpan);
  }
  return out;
}

export default function render(props) {
  const width = props.width ?? 720;
  return (
    <div style={{ width }}>
      <TraceWaterfall
        root={normalizeSpan(props.root)}
        title={props.title}
        now={props.now}
        minRange={props.minRange}
        markSlowest={props.markSlowest}
        defaultCollapsed={props.defaultCollapsed}
      />
    </div>
  );
}
