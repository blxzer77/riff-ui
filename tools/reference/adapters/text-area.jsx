// Maps a stories/text-area.json cell to riff-uiux's <TextArea>.

import { TextArea } from "@riff/component";

export const freezeCss = `
  .ui-ta *, .ui-ta *::before, .ui-ta *::after {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell({
  width = 250,
  invalid,
  error,
  monospace,
  ...rest
}) {
  return (
    <div style={{ width }}>
      <TextArea
        {...rest}
        error={error ?? (invalid ? true : undefined)}
        inputClassName={monospace ? "ui-ta-mono" : undefined}
      />
      {monospace && (
        <style>{`.ui-ta-mono { font-family: var(--riff-mono, ui-monospace, monospace) !important; }`}</style>
      )}
    </div>
  );
}
