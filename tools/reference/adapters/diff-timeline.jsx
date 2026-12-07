import { DiffTimeline } from "@riff/component";

export const freezeCss = `
  .ui-dtl, .ui-dtl *, .ui-dtl *::before, .ui-dtl *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-dtl h2, .ui-dtl h3, .ui-dtl h4 {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

export default function cell(props) {
  return (
    <div style={{ width: props.width ?? 560 }}>
      <DiffTimeline
        agent={props.agent}
        context={props.context}
        edits={props.edits ?? []}
        elapsed={props.elapsed}
        live={props.live}
        duration={props.duration}
        maxRows={props.max_rows}
      />
    </div>
  );
}
