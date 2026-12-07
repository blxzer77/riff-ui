// Maps a stories/time-picker.json cell to riff-uiux's <TimePicker>.

import { useEffect, useRef } from "react";
import { TimePicker } from "@riff/component";

export const freezeCss = `
  .ui-tpk *, .ui-tpk *::before, .ui-tpk *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-tpk__tick {
    stroke-dashoffset: 0 !important;
  }
`;

function TimeCell({ width = 200, stageWidth, stageHeight, open, ...rest }) {
  const wrapRef = useRef(null);
  useEffect(() => {
    if (!open || !wrapRef.current) return;
    const btn = wrapRef.current.querySelector(".ui-tpk__toggle");
    if (btn) btn.click();
  }, [open]);

  const picker = (
    <div ref={wrapRef} style={{ width }}>
      <TimePicker {...rest} />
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

export default function cell(props) {
  return <TimeCell {...props} />;
}
