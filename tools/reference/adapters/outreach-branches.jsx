import { useLayoutEffect, useRef } from "react";
import { OutreachBranches } from "@riff/component";

function FrozenOutreachBranches({ label, freezeMs }) {
  const hostRef = useRef(null);

  useLayoutEffect(() => {
    const freeze = () => {
      const host = hostRef.current;
      if (!host || typeof host.getAnimations !== "function") return;
      for (const anim of host.getAnimations({ subtree: true })) {
        anim.pause();
        anim.currentTime = freezeMs;
      }
    };
    freeze();
    const raf = requestAnimationFrame(freeze);
    return () => cancelAnimationFrame(raf);
  }, [freezeMs]);

  return (
    <div ref={hostRef} style={{ width: 360 }}>
      <OutreachBranches label={label} />
    </div>
  );
}

export default function render(props) {
  return (
    <FrozenOutreachBranches
      label={props.label}
      freezeMs={props.freezeMs ?? 1500}
    />
  );
}
