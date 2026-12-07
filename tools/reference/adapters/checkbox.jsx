// Maps a stories/checkbox.json cell to riff-uiux's <Checkbox>.

import { Checkbox } from "@riff/component";

export const freezeCss = `
  .ui-chk *, .ui-chk *::before, .ui-chk *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-chk__input:checked:not(:indeterminate) + .ui-chk__box .ui-chk__tick,
  .ui-chk__input:indeterminate + .ui-chk__box .ui-chk__dash {
    stroke-dashoffset: 0 !important;
  }
`;

export default function cell({ width = 220, invalid, error, ...rest }) {
  return (
    <div style={{ width }}>
      <Checkbox {...rest} error={error ?? (invalid ? true : undefined)} />
    </div>
  );
}
