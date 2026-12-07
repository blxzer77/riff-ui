import { FlowBuilder } from "@riff/component";

export const freezeCss = `
  .ui-flb, .ui-flb *, .ui-flb *::before, .ui-flb *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-flb__link::before, .ui-flb__fork::before {
    transform: none !important;
  }
  .ui-flb__act[data-live] {
    background: none !important;
    -webkit-text-fill-color: currentColor !important;
  }
  .ui-flb h2, .ui-flb h3, .ui-flb h4 {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

const noop = () => {};

export default function cell(props) {
  return (
    <div style={{ width: props.width ?? 640 }}>
      <FlowBuilder
        name={props.name}
        defaultSteps={props.steps ?? []}
        status={props.status}
        defaultSelected={props.default_selected}
        height={props.height}
        onRun={props.can_run ? noop : undefined}
        onStop={props.can_stop ? noop : undefined}
      />
    </div>
  );
}
