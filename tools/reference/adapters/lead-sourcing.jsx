import { useLayoutEffect, useRef } from "react";
import { LeadSourcing } from "@riff/component";

function FrozenLeadSourcing({ label, freezeMs }) {
  const hostRef = useRef(null);

  useLayoutEffect(() => {
    const freeze = () => {
      const svg = hostRef.current?.querySelector("svg");
      if (!svg) return;
      if (typeof svg.pauseAnimations === "function") svg.pauseAnimations();
      if (typeof svg.setCurrentTime === "function") svg.setCurrentTime(freezeMs / 1000);
    };
    freeze();
    const raf = requestAnimationFrame(freeze);
    return () => cancelAnimationFrame(raf);
  }, [freezeMs]);

  return (
    <div ref={hostRef} style={{ width: 360 }}>
      <LeadSourcing label={label} />
    </div>
  );
}

export default function render(props) {
  return (
    <FrozenLeadSourcing
      label={props.label}
      freezeMs={props.freezeMs ?? 540}
    />
  );
}
