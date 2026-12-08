import React from "react";
import { OnboardingTone } from "@riff/component";

export const freezeCss = `
  .ui-obw *, .ui-obw *::after, .ui-obw *::before {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
  .ui-obw-win::after { display: none !important; }
`;

export default function cell(props) {
  const width = props.width ?? 1180;
  const height = props.height ?? 740;
  return (
    <div style={{ width, height, overflow: "hidden" }}>
      <OnboardingTone
        domain={props.domain ?? "northwind.com"}
        defaultTone={props.defaultTone ?? "neutral"}
        defaultLength={props.defaultLength ?? "balanced"}
        defaultHandover={props.defaultHandover ?? true}
        layout={props.layout ?? "inset"}
        onBack={() => {}}
        onContinue={() => {}}
      />
    </div>
  );
}
