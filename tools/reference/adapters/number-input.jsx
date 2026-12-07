// Maps a stories/number-input.json cell to riff-uiux's <NumberInput>.

import { NumberInput } from "@riff/component";

export const freezeCss = `
  .ui-nmi *, .ui-nmi *::before, .ui-nmi *::after {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell({
  width = 230,
  decimals,
  percent,
  invalid,
  error,
  ...rest
}) {
  const formatOptions = percent
    ? { style: "percent" }
    : decimals != null
      ? { minimumFractionDigits: decimals, maximumFractionDigits: decimals }
      : undefined;

  return (
    <div style={{ width }}>
      <NumberInput
        {...rest}
        locale="en-US"
        formatOptions={formatOptions}
        error={error ?? (invalid ? true : undefined)}
      />
    </div>
  );
}
