import { FrostCloud } from "@riff/component";

// Let each FrostCloud instance run its initial draw() at t=0 (float=0,
// shadow scaleX=0.94 / opacity=0.29) once, then freeze its rAF loop so the
// reference screenshot stays deterministic while gallery.jsx's native frame()
// promises continue normally.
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
  .ui-fc, .ui-fc * {
    animation-play-state: paused !important;
    transition: none !important;
  }
`;

export default function cell(props) {
  const size = props.size ?? 240;
  return (
    <div style={{ width: size, height: size }}>
      <FrostCloud
        color={props.color ?? "blue"}
        background={props.background ?? true}
        followPointer={props.followPointer ?? false}
        label={props.label}
      />
    </div>
  );
}
