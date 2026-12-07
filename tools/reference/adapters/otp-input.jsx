// Maps a stories/otp-input.json cell to riff-uiux's <OtpInput>.

import { OtpInput } from "@riff/component";

export const freezeCss = `
  .ui-otp *, .ui-otp *::before, .ui-otp *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-otp[data-status="verifying"] .ui-otp__box::after {
    animation: ui-otp-shimmer 1.3s ease-in-out infinite !important;
    animation-delay: calc(var(--i) * 70ms - @@FREEZE_MS@@ms) !important;
    animation-play-state: paused !important;
  }
  .ui-otp[data-status="success"] .ui-otp__check path {
    stroke-dashoffset: 0 !important;
  }
`;

export default function cell({
  width = 360,
  resend,
  resendIn,
  resendReady,
  ...rest
}) {
  return (
    <div style={{ width }}>
      <OtpInput
        {...rest}
        onResend={resend ? () => {} : undefined}
        resendIn={resend ? (resendReady ? 0 : (resendIn ?? 30)) : undefined}
      />
    </div>
  );
}
