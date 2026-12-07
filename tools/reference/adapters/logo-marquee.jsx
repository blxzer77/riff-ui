import { LogoMarquee } from "@riff/component";

export const freezeCss = `
  .ui-lm, .ui-lm * {
    animation: none !important;
    transition: none !important;
  }
  .ui-lm__track {
    transform: translate3d(0px, 0px, 0px) !important;
  }
`;

const VercelMark = () => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <path d="M12 3L22 20H2L12 3Z" />
  </svg>
);

const LinearMark = () => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <circle cx="12" cy="12" r="9.5" />
  </svg>
);

const StripeMark = () => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <rect x="3" y="4" width="18" height="4.5" rx="2" />
    <rect x="3" y="10" width="14" height="4.5" rx="2" />
    <rect x="3" y="16" width="10" height="4.5" rx="2" />
  </svg>
);

const FigmaMark = () => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <circle cx="9" cy="6.5" r="3.2" />
    <circle cx="15" cy="6.5" r="3.2" />
    <circle cx="9" cy="12" r="3.2" />
    <circle cx="15" cy="12" r="3.2" />
    <circle cx="9" cy="17.5" r="3.2" />
  </svg>
);

const NotionMark = () => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <rect x="3" y="3" width="18" height="18" rx="4" />
  </svg>
);

const RaycastMark = () => (
  <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <path d="M12 2L22 12L12 22L2 12L12 2Z" />
  </svg>
);

const LOGOS = [
  { name: "Vercel", svg: <VercelMark />, scale: 0.86 },
  { name: "Linear", svg: <LinearMark />, color: "#5E6AD2" },
  { name: "Stripe", svg: <StripeMark />, color: "#635BFF" },
  { name: "Figma", svg: <FigmaMark />, color: "#F24E1E" },
  { name: "Notion", svg: <NotionMark />, scale: 0.92 },
  { name: "Raycast", svg: <RaycastMark />, color: "#FF6363" },
];

export default function render(props) {
  const variant = props.variant ?? "beside-gray";
  if (variant === "two-rows-color") {
    return (
      <div style={{ width: 780 }}>
        <LogoMarquee logos={LOGOS} rows={2} speed={0} labels="below" grayscale={false} />
      </div>
    );
  }
  if (variant === "marks-only") {
    return (
      <div style={{ width: 780 }}>
        <LogoMarquee logos={LOGOS} rows={1} speed={0} labels="none" grayscale={true} />
      </div>
    );
  }
  return (
    <div style={{ width: 780 }}>
      <LogoMarquee logos={LOGOS} rows={1} speed={0} labels="beside" grayscale={true} />
    </div>
  );
}
