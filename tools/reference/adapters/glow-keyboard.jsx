import { useLayoutEffect, useRef } from "react";
import { GlowKeyboard } from "@riff/component";

// Prevent the 1700ms demo typing timer from firing during headless capture.
const realSetTimeout = window.setTimeout.bind(window);
let dummyTimerId = 1_000_000;
window.setTimeout = (fn, delay, ...args) => {
  if (typeof delay === "number" && delay >= 100) {
    return ++dummyTimerId;
  }
  return realSetTimeout(fn, delay, ...args);
};

// Let the floor wave morph run once at t=0, then freeze its rAF loop while
// keeping gallery.jsx's native Promise frame() callbacks intact.
const realRaf = window.requestAnimationFrame.bind(window);
const seenRaf = new WeakSet();
let dummyRafId = 1_000_000;
window.requestAnimationFrame = (cb) => {
  if (typeof cb === "function" && String(cb).includes("[native code]")) {
    return realRaf(cb);
  }
  if (typeof cb === "function") {
    if (seenRaf.has(cb)) {
      return ++dummyRafId;
    }
    seenRaf.add(cb);
    return realRaf((ts) => cb(ts));
  }
  return realRaf(cb);
};

export const freezeCss = `
  .ui-gk-composer,
  .ui-gk-keyboard {
    animation: none !important;
    opacity: 1 !important;
    transform: none !important;
  }
`;

function FrozenGlowKeyboard({ width, placeholder, prompts, label, freezeMs }) {
  const hostRef = useRef(null);

  useLayoutEffect(() => {
    const freeze = () => {
      const host = hostRef.current;
      if (!host || typeof host.getAnimations !== "function") return;
      for (const anim of host.getAnimations({ subtree: true })) {
        const timing = anim.effect?.getTiming?.();
        const isEntrance =
          (typeof anim.animationName === "string" && anim.animationName.includes("rise")) ||
          (timing && timing.iterations !== Infinity);
        if (isEntrance) {
          anim.finish();
        } else {
          anim.pause();
          anim.currentTime = freezeMs;
        }
      }
    };
    freeze();
    const raf = realRaf(freeze);
    return () => cancelAnimationFrame(raf);
  }, [freezeMs]);

  return (
    <div ref={hostRef} style={{ width }}>
      <GlowKeyboard
        placeholder={placeholder}
        prompts={prompts}
        label={label}
      />
    </div>
  );
}

export default function cell(props) {
  return (
    <FrozenGlowKeyboard
      width={props.width ?? 720}
      placeholder={props.placeholder}
      prompts={props.prompts}
      label={props.label}
      freezeMs={props.freezeMs ?? 0}
    />
  );
}
