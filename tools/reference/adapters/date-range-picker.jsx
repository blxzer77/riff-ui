// Maps a stories/date-range-picker.json cell to riff-uiux's <DateRangePicker>.

import { DateRangePicker } from "@riff/component";

export const freezeCss = `
  .ui-drp *, .ui-drp *::before, .ui-drp *::after {
    animation: none !important;
    transition: none !important;
  }
`;

function parseDate(s) {
  if (!s) return undefined;
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

function parseRange(r) {
  if (!r) return undefined;
  return { start: parseDate(r.start), end: parseDate(r.end) };
}

export default function cell({
  stageWidth,
  stageHeight,
  defaultValue,
  today,
  min,
  max,
  ...rest
}) {
  const picker = (
    <DateRangePicker
      {...rest}
      defaultValue={parseRange(defaultValue)}
      today={parseDate(today)}
      min={parseDate(min)}
      max={parseDate(max)}
    />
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
