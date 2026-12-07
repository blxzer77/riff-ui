import { GradientFloor } from "@riff/component";

export const freezeCss = `
  .gf-cell {
    width: 100%;
    height: 100%;
  }
  [class*="ui-gf"], [class*="ui-gf"] * {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
  [class*="ui-gf"] h2 {
    font: inherit;
    color: inherit;
    margin: 0;
  }
`;

export default function cell(props) {
  const width = props.width ?? 480;
  const height = props.height ?? 240;
  return (
    <div style={{ width, height }}>
      <GradientFloor
        className="gf-cell"
        colors={props.colors}
        speed={props.speed ?? 0}
      >
        {props.headline ? (
          <div
            style={{
              width: "100%",
              height: "100%",
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              gap: 6,
              padding: "0 24px",
              boxSizing: "border-box",
              textAlign: "center",
              fontFamily: 'var(--riff-font, "Inter", sans-serif)',
            }}
          >
            <div
              style={{
                fontSize: 20,
                fontWeight: 500,
                lineHeight: "26px",
                color: "var(--riff-ink)",
              }}
            >
              {props.headline}
            </div>
            {props.subtitle ? (
              <div
                style={{
                  fontSize: 13,
                  lineHeight: "18px",
                  color: "var(--riff-muted)",
                }}
              >
                {props.subtitle}
              </div>
            ) : null}
          </div>
        ) : props.label ? (
          <div
            style={{
              width: "100%",
              height: "100%",
              display: "flex",
              alignItems: "flex-start",
              justifyContent: "flex-start",
              padding: "14px 16px",
              boxSizing: "border-box",
              fontFamily: 'var(--riff-font, "Inter", sans-serif)',
              fontSize: 13,
              fontWeight: 500,
              lineHeight: "18px",
              color: "var(--riff-muted)",
            }}
          >
            {props.label}
          </div>
        ) : null}
      </GradientFloor>
    </div>
  );
}
