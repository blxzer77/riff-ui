import { Skeleton, ShimmerText } from "@riff/component";

export const freezeCss = `
  .ui-shm, .ui-shm-text {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
`;

export default function cell(props) {
  if (props.kind === "text") {
    return (
      <div style={{ fontSize: 14, lineHeight: 1.45, fontFamily: 'var(--riff-font, "Inter", sans-serif)' }}>
        <ShimmerText duration={props.duration ?? 2}>{props.text}</ShimmerText>
      </div>
    );
  }
  return (
    <div style={{ width: props.width ?? 320, display: "flex", flexDirection: "column", gap: 12 }}>
      <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
        <Skeleton width={40} circle />
        <div style={{ flex: 1, display: "flex", flexDirection: "column", gap: 8 }}>
          <Skeleton width="60%" height={12} />
          <Skeleton width="40%" height={10} />
        </div>
      </div>
      <Skeleton height={12} />
      <Skeleton width="85%" height={12} />
      <Skeleton width="65%" height={12} />
    </div>
  );
}
