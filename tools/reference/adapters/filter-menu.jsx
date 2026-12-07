// Maps a stories/filter-menu.json cell to riff-uiux's <FilterMenu>.

import { FilterMenu } from "@riff/component";

export const freezeCss = `
  .ui-fm *, .ui-fm *::before, .ui-fm *::after {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell({ width = 360, ...rest }) {
  return (
    <div style={{ width }}>
      <FilterMenu {...rest} />
    </div>
  );
}
