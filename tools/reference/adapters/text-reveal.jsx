import { TextReveal } from "@riff/component";

export const freezeCss = `
  .ui-trv,
  h1.ui-trv,
  h2.ui-trv,
  h3.ui-trv,
  p.ui-trv {
    margin: 0 !important;
    font-family: inherit !important;
    font-size: inherit !important;
    font-weight: inherit !important;
    line-height: inherit !important;
    color: inherit !important;
  }
  .ui-trv[data-shown] .ui-trv__p {
    animation-play-state: paused !important;
    animation-delay: calc(var(--ui-trv-delay, 0ms) + var(--ui-trv-i, 0) * var(--ui-trv-stagger, 40ms) - @@FREEZE_MS@@ms) !important;
  }
`;

export default function cell({
  text,
  by = "word",
  stagger = 40,
  delay = 0,
  duration = 700,
  as = "p",
  once = true,
  width,
  fontSize = 16,
  fontWeight = 400,
  lineHeight = 22,
}) {
  const style = {
    fontFamily: 'var(--riff-font, "Inter", sans-serif)',
    fontSize: `${fontSize}px`,
    fontWeight,
    lineHeight: `${lineHeight}px`,
    color: "var(--riff-ink)",
    ...(width ? { width: `${width}px` } : {}),
  };

  return (
    <div style={style}>
      <TextReveal
        text={text}
        by={by}
        stagger={stagger}
        delay={delay}
        duration={duration}
        as={as}
        once={once}
      />
    </div>
  );
}
