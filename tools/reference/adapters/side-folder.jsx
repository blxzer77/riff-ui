// Maps a stories/side-folder.json cell to riff-uiux's <SideFolder>.

import { SideFolder } from "@riff/component";

export const freezeCss = `
  .ui-sf, .ui-sf * {
    transition: none !important;
    animation: none !important;
  }
`;

export default function cell({ width = 360, label }) {
  return (
    <div style={{ width }}>
      <SideFolder {...(label !== undefined ? { label } : {})} />
    </div>
  );
}
