import { IntegrationPicker } from "@riff/component";

export const freezeCss = `
  .ui-ip, .ui-ip * {
    animation-play-state: paused !important;
    transition: none !important;
  }
  .ui-ip__rings * {
    animation-delay: calc(0ms - @@FREEZE_MS@@ms) !important;
  }
`;

export default function render(props) {
  const variant = props.variant ?? "default";
  if (variant === "available") {
    return (
      <div style={{ width: 640 }}>
        <IntegrationPicker defaultSelected="figma" />
      </div>
    );
  }
  if (variant === "with-back") {
    return (
      <div style={{ width: 640 }}>
        <IntegrationPicker defaultSelected="vercel" onBack={() => {}} />
      </div>
    );
  }
  if (variant === "narrow") {
    return (
      <div style={{ width: 440 }}>
        <IntegrationPicker />
      </div>
    );
  }
  return (
    <div style={{ width: 640 }}>
      <IntegrationPicker />
    </div>
  );
}
