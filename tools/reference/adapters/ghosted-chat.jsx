import { GhostedChat } from "@riff/component";

export const freezeCss = `
  .ui-gc .ui-gc-status,
  .ui-gc .ui-gc-bubbles > * {
    animation: none !important;
  }
  .ui-gc:not(:hover):not([data-force-hover]) .ui-gc-status,
  .ui-gc:not(:hover):not([data-force-hover]) .ui-gc-bubbles > * {
    opacity: 1 !important;
  }
  .ui-gc[data-force-hover] .ui-gc-bubbles > .ui-gc-bubble,
  .ui-gc[data-force-hover] .ui-gc-bubbles > .ui-gc-bubble-last,
  .ui-gc[data-force-hover] .ui-gc-bubbles > :not(:last-child) {
    opacity: 1 !important;
  }
  .ui-gc .ui-gc-alert {
    background-position: 0% 0 !important;
    animation: none !important;
  }
`;

export default function cell(props) {
  return (
    <div style={{ width: props.width ?? 360 }}>
      <GhostedChat label={props.label} />
    </div>
  );
}
