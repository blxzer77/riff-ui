import { EmptyCalendar } from "@riff/component";

export const freezeCss = `
  .ui-ec-bar, .ui-ec-blob {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
`;

export default function cell(props) {
  return (
    <div style={{ width: props.width ?? 360 }}>
      <EmptyCalendar label={props.label} />
    </div>
  );
}
