import { GlowCloud } from "@riff/component";

// Let each GlowCloud instance draw its initial t=0 frame once, then freeze its
// rAF loop so the reference screenshot stays deterministic while gallery.jsx's
// native frame() promises continue normally.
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
    return realRaf(() => cb(1000));
  }
  return realRaf(cb);
};

export const freezeCss = `
  .ui-gc, .ui-gc * {
    animation-play-state: paused !important;
    transition: none !important;
  }
`;

export default function render(props) {
  return (
    <div style={{ width: 240, height: 240 }}>
      <GlowCloud
        color={props.color ?? "orange"}
        background={props.background ?? true}
        followPointer={props.followPointer ?? false}
      />
    </div>
  );
}
