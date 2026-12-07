import { GridBackground } from "@riff/component";

export const freezeCss = `
  .ui-gb-lines, .ui-gb-reveal {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
`;

export default function cell(props) {
  const color = props.color === "blue" ? "rgba(1, 144, 254, 0.16)" : undefined;
  return (
    <div style={{ width: props.width ?? 320, height: props.height ?? 180 }}>
      <GridBackground
        size={props.size ?? 48}
        fade={props.fade ?? 70}
        speed={props.speed ?? 0}
        reveal={props.reveal ?? false}
        color={color}
      >
        <div
          style={{
            width: props.width ?? 320,
            height: props.height ?? 180,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            fontFamily: 'var(--riff-font, "Inter", sans-serif)',
            fontSize: 13,
            fontWeight: 500,
            color: "var(--riff-muted)",
          }}
        >
          {props.label}
        </div>
      </GridBackground>
    </div>
  );
}
