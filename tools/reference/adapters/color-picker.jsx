// Maps a stories/color-picker.json cell to riff-uiux's <ColorPicker> / <ColorPickerPanel>.

import { ColorPicker, ColorPickerPanel } from "@riff/component";

export const freezeCss = `
  .ui-clp *, .ui-clp *::before, .ui-clp *::after {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell({
  variant,
  width,
  stageWidth,
  stageHeight,
  defaultOpen,
  ...rest
}) {
  if (variant === "panel") {
    return (
      <div style={width ? { width } : undefined}>
        <ColorPickerPanel {...rest} />
      </div>
    );
  }
  const picker = <ColorPicker {...rest} defaultOpen={defaultOpen} />;
  if (stageWidth && stageHeight) {
    return (
      <div style={{ width: stageWidth, height: stageHeight, position: "relative" }}>
        {picker}
      </div>
    );
  }
  return picker;
}
