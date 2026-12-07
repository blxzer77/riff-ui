// Maps a stories/date-picker.json cell to riff-uiux's <DatePicker>.

import { DatePicker } from "@riff/component";

export const freezeCss = `
  .ui-dpk *, .ui-dpk *::before, .ui-dpk *::after {
    animation: none !important;
    transition: none !important;
  }
`;

function parseDate(s) {
  if (!s) return undefined;
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export default function cell({
  width = 220,
  stageWidth,
  stageHeight,
  defaultValue,
  min,
  max,
  today,
  defaultOpen,
  ...rest
}) {
  const picker = (
    <div style={{ width }}>
      <DatePicker
        {...rest}
        defaultValue={parseDate(defaultValue)}
        min={parseDate(min)}
        max={parseDate(max)}
        today={parseDate(today)}
        defaultOpen={defaultOpen}
      />
    </div>
  );
  if (stageWidth && stageHeight) {
    return (
      <div style={{ width: stageWidth, height: stageHeight, position: "relative" }}>
        {picker}
      </div>
    );
  }
  return picker;
}
