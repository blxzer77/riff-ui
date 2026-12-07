import { InspectComposer } from "@riff/component";

export const freezeCss = `
  .ui-icp, .ui-icp * {
    transition: none !important;
    animation: none !important;
  }
`;

export default function render(props) {
  const hasAbove = Object.prototype.hasOwnProperty.call(props, "above");
  return (
    <InspectComposer
      message={props.message}
      above={hasAbove ? props.above : undefined}
      mode={props.mode}
      playing={props.playing}
      hold={props.hold}
      delay={props.delay}
      mirror={props.mirror}
      flat={props.flat}
    />
  );
}
