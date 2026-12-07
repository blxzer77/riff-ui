import { VoiceOrb } from "@riff/component";

// Let each VoiceOrb draw its initial deterministic t=0 frame once, then pause
// its rAF loop while letting gallery.jsx's native frame() promises resolve.
const realRaf = window.requestAnimationFrame.bind(window);
const seenCallbacks = new WeakSet();
let dummyRafId = 1_000_000;

window.requestAnimationFrame = (cb) => {
  if (typeof cb === "function" && String(cb).includes("[native code]")) {
    return realRaf(cb);
  }
  if (typeof cb === "function") {
    if (seenCallbacks.has(cb)) {
      return ++dummyRafId;
    }
    seenCallbacks.add(cb);
    return realRaf(() => cb(0));
  }
  return realRaf(cb);
};

// Hold the ui-vo-in label enter transition at its completed resting pose
// (opacity: 1, transform: none) and freeze ui-vo-blink at -@@FREEZE_MS@@ms.
export const freezeCss = `
  .ui-vo__label,
  .ui-vo__label > :not(.ui-vo__dots) {
    animation: none !important;
    opacity: 1 !important;
    transform: none !important;
  }
  .ui-vo__dots,
  .ui-vo__dots * {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
`;

export default function cell(props) {
  return (
    <VoiceOrb
      state={props.state ?? "idle"}
      level={props.level}
      size={props.size}
      dots={props.dots}
      accent={props.accent}
      label={props.label}
      interactive={props.interactive ?? true}
      onPress={props.pressable ? () => {} : undefined}
    />
  );
}
