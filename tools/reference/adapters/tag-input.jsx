// Maps a stories/tag-input.json cell to riff-uiux's <TagInput>.

import { TagInput } from "@riff/component";

export const freezeCss = `
  .ui-tag *, .ui-tag *::before, .ui-tag *::after {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell({ width = 280, invalid, error, ...rest }) {
  return (
    <div style={{ width }}>
      <TagInput {...rest} error={error ?? (invalid ? true : undefined)} />
    </div>
  );
}
