import { RegionDach } from "@riff/component";

export const freezeCss = `
  .ui-rd-band {
    animation-play-state: paused !important;
    animation-delay: calc(0ms - @@FREEZE_MS@@ms) !important;
  }
  .ui-rd-band--1 {
    animation-delay: calc(-420ms - @@FREEZE_MS@@ms) !important;
  }
  .ui-rd-band--2 {
    animation-delay: calc(-840ms - @@FREEZE_MS@@ms) !important;
  }
`;

export default function render(props) {
  return (
    <div style={{ width: 540 }}>
      <RegionDach
        defaultRegion={props.region ?? "dach"}
        showSwitcher={props.showSwitcher ?? true}
      />
    </div>
  );
}
