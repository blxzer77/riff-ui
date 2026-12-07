// Maps a stories/switch.json cell to riff-uiux's <Switch>.

import { Switch } from "@riff/component";

export const freezeCss = `
  .ui-sw *, .ui-sw *::before, .ui-sw *::after {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell({ width = 200, ...rest }) {
  return (
    <div style={{ width }}>
      <Switch {...rest} />
    </div>
  );
}
