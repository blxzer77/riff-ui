import React from "react";
import { OnboardingWebsite } from "@riff/component";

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
      <OnboardingWebsite
        defaultDomains={props.defaultDomains ?? ["northwind.com"]}
        layout={props.layout ?? "inset"}
        onContinue={() => {}}
      />
    </div>
  );
}
