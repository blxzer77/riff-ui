import { BlurCrossfade } from "@riff/component";

export const freezeCss = `
  .cell-inner h2 {
    margin: 0;
    font-family: var(--riff-font, "Inter", sans-serif);
    color: inherit;
  }
  .ui-bcf, .ui-bcf * {
    animation: none !important;
    transition: none !important;
  }
`;

const TONES = {
  neutral: { bg: "var(--riff-subtle)", fg: "var(--riff-ink)" },
  info: { bg: "var(--riff-info-soft)", fg: "var(--riff-info)" },
  success: { bg: "var(--riff-success-soft)", fg: "var(--riff-success)" },
};

function renderInner(props) {
  if (props.variant === "pill") {
    const tone = TONES[props.tone ?? "neutral"] ?? TONES.neutral;
    return (
      <div
        style={{
          height: 28,
          padding: "0 12px",
          borderRadius: 999,
          display: "inline-flex",
          alignItems: "center",
          background: tone.bg,
          color: tone.fg,
          fontFamily: 'var(--riff-font, "Inter", sans-serif)',
          fontSize: 13,
          fontWeight: 500,
          lineHeight: "18px",
          whiteSpace: "nowrap",
        }}
      >
        {props.label}
      </div>
    );
  }
  if (props.variant === "inline") {
    return (
      <span
        style={{
          display: "inline-block",
          fontFamily: 'var(--riff-font, "Inter", sans-serif)',
          fontSize: 13,
          fontWeight: 500,
          lineHeight: "18px",
          color: "var(--riff-muted)",
          whiteSpace: "nowrap",
        }}
      >
        {props.label}
      </span>
    );
  }
  return (
    <div
      style={{
        boxSizing: "border-box",
        padding: "12px 14px",
        borderRadius: 10,
        background: "var(--riff-surface)",
        border: "1px solid var(--riff-border)",
        display: "flex",
        flexDirection: "column",
        gap: 4,
        fontFamily: 'var(--riff-font, "Inter", sans-serif)',
      }}
    >
      <div
        style={{
          fontSize: 13,
          fontWeight: 500,
          lineHeight: "18px",
          color: "var(--riff-ink)",
        }}
      >
        {props.title}
      </div>
      <div
        style={{
          fontSize: 13,
          fontWeight: 400,
          lineHeight: "19px",
          color: "var(--riff-muted)",
        }}
      >
        {props.body}
      </div>
    </div>
  );
}

export default function cell(props) {
  const el = (
    <BlurCrossfade
      id={props.contentKey ?? "default"}
      morph={props.morph ?? "height"}
      as={props.as ?? "div"}
      duration={props.duration ?? 420}
      blur={props.blur ?? 10}
    >
      {renderInner(props)}
    </BlurCrossfade>
  );

  if (props.width) {
    return <div style={{ width: props.width }}>{el}</div>;
  }
  return el;
}
