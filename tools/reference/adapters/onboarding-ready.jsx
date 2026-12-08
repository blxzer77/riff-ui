import React from "react";
import { OnboardingReady } from "@riff/component";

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
      <OnboardingReady
        domains={props.domains ?? ["northwind.com"]}
        tone={props.tone ?? "neutral"}
        length={props.length ?? "balanced"}
        handoverTo={props.handoverTo ?? "support@northwind.com"}
        layout={props.layout ?? "inset"}
        onBack={() => {}}
        onEdit={() => {}}
        onFinish={() => {}}
      />
    </div>
  );
}
