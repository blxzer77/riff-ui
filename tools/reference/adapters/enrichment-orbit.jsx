import { EnrichmentOrbit } from "@riff/component";

// Preserve each node's inline animationDelay (0s, -7.33s, -14.66s) by pausing
// .ui-eo-orbit / .ui-eo-upright without overwriting their animation-delay.
export const freezeCss = `
  .ui-eo-spin {
    animation-play-state: paused !important;
    animation-delay: calc(0ms - @@FREEZE_MS@@ms) !important;
  }
  .ui-eo-orbit, .ui-eo-upright {
    animation-play-state: paused !important;
  }
`;

export default function cell(props) {
  return (
    <div style={{ width: props.width ?? 360 }}>
      <EnrichmentOrbit label={props.label} />
    </div>
  );
}
