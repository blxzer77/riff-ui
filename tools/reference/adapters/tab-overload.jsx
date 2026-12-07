import { TabOverload } from "@riff/component";

export const freezeCss = `
  .ui-to *,
  .ui-to *::before,
  .ui-to *::after {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
`;

export default function cell(props) {
  return (
    <div style={{ width: props.width ?? 360 }}>
      <TabOverload label={props.label} />
    </div>
  );
}
