import React from "react";
import { OnboardingBrand } from "@riff/component";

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
      <OnboardingBrand
        domain={props.domain ?? "northwind.com"}
        defaultNames={props.defaultNames ?? ["Northwind", "Northwind Co."]}
        layout={props.layout ?? "inset"}
        onBack={() => {}}
        onContinue={() => {}}
      />
    </div>
  );
}
