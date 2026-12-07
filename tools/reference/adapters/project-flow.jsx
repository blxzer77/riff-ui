import { useLayoutEffect, useRef } from "react";
import { ProjectFlow } from "@riff/component";

// Pause every CSS animation without overwriting per-element staggered
// animation-delay values; FrozenProjectFlow seeks each animation to its exact
// freezeMs via the Web Animations API.
export const freezeCss = `
  .ui-pf, .ui-pf * {
    animation-play-state: paused !important;
  }
`;

function FrozenProjectFlow({ width, theme, label, fadeColor, freezeMs }) {
  const hostRef = useRef(null);

  useLayoutEffect(() => {
    const seek = () => {
      const root = hostRef.current;
      if (!root || typeof root.getAnimations !== "function") return;
      for (const anim of root.getAnimations({ subtree: true })) {
        anim.pause();
        anim.currentTime = freezeMs;
      }
    };
    seek();
    let raf2 = 0;
    const raf1 = requestAnimationFrame(() => {
      seek();
      raf2 = requestAnimationFrame(seek);
    });
    return () => {
      cancelAnimationFrame(raf1);
      cancelAnimationFrame(raf2);
    };
  }, [freezeMs, theme]);

  const style = { width };
  if (fadeColor) style["--ui-pf-fade"] = fadeColor;

  return (
    <div ref={hostRef} style={style}>
      <ProjectFlow theme={theme} label={label} />
    </div>
  );
}

export default function cell(props) {
  const isDark = document.documentElement.dataset.theme === "dark";
  return (
    <FrozenProjectFlow
      width={props.width ?? 720}
      theme={props.theme ?? (isDark ? "dark" : "light")}
      label={props.label}
      fadeColor={props.fadeColor}
      freezeMs={props.freezeMs ?? 6000}
    />
  );
}
