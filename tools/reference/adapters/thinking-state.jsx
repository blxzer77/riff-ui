import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { ThinkingState } from "@riff/component";
import { Icon } from "@riff/gallery";

// Deterministic virtual clock for ThinkingState's reveal timers so reference
// captures match the exact pinned step/elapsed states synchronously before
// gallery.jsx measures boxes.
const realSetTimeout = window.setTimeout.bind(window);
const realClearTimeout = window.clearTimeout.bind(window);
const realSetInterval = window.setInterval.bind(window);
const realClearInterval = window.clearInterval.bind(window);

let virtualNow = 1_000_000;
let nextId = 1;
const pendingTimeouts = new Map();
const pendingIntervals = new Map();
let flushScheduled = false;

Date.now = () => virtualNow;

window.setTimeout = (fn, delay = 0, ...args) => {
  if (typeof delay === "number" && delay >= 50) {
    const id = nextId++;
    pendingTimeouts.set(id, { fn, args, due: virtualNow + delay });
    scheduleFlush();
    return id;
  }
  return realSetTimeout(fn, delay, ...args);
};

window.clearTimeout = (id) => {
  if (pendingTimeouts.has(id)) {
    pendingTimeouts.delete(id);
  } else {
    realClearTimeout(id);
  }
};

window.setInterval = (fn, delay = 0, ...args) => {
  if (typeof delay === "number" && delay >= 50) {
    const id = nextId++;
    pendingIntervals.set(id, { fn, args, delay, due: virtualNow + delay });
    scheduleFlush();
    return id;
  }
  return realSetInterval(fn, delay, ...args);
};

window.clearInterval = (id) => {
  if (pendingIntervals.has(id)) {
    pendingIntervals.delete(id);
  } else {
    realClearInterval(id);
  }
};

const postAdvanceHooks = [];

function scheduleFlush() {
  if (flushScheduled) return;
  flushScheduled = true;
  // Advance virtual clock to +4200ms in a microtask right after React commits
  // effects so all cells settle BEFORE gallery.jsx's pinStates + 2 rAFs.
  queueMicrotask(() => {
    const target = 1_000_000 + 4200;
    let guard = 0;
    while (guard++ < 200) {
      let earliest = Infinity;
      let kind = null;
      let pickId = null;
      for (const [id, entry] of pendingTimeouts) {
        if (entry.due <= target && entry.due < earliest) {
          earliest = entry.due;
          kind = "timeout";
          pickId = id;
        }
      }
      for (const [id, entry] of pendingIntervals) {
        if (entry.due <= target && entry.due < earliest) {
          earliest = entry.due;
          kind = "interval";
          pickId = id;
        }
      }
      if (!kind) break;
      virtualNow = earliest;
      if (kind === "timeout") {
        const entry = pendingTimeouts.get(pickId);
        pendingTimeouts.delete(pickId);
        flushSync(() => entry?.fn(...entry.args));
      } else {
        const entry = pendingIntervals.get(pickId);
        if (entry) {
          entry.due += entry.delay;
          flushSync(() => entry.fn(...entry.args));
        }
      }
    }
    virtualNow = target;
    // All virtual-clock updates are flushed into the DOM now; run post-advance clicks synchronously.
    flushSync(() => {
      for (const hook of postAdvanceHooks.splice(0)) hook();
    });
  });
}

export const freezeCss = `
  .ui-think__title,
  .ui-think__item,
  .ui-think__item::before,
  .ui-think__source,
  .ui-think__check {
    animation: none !important;
  }
  .ui-think__check path {
    animation: none !important;
    stroke-dashoffset: 0 !important;
  }
  .ui-think__shimmer::after {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
  .ui-think__item[data-active] .ui-think__dot {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
`;

function mapSource(s) {
  return {
    label: s.label,
    href: s.href,
    tooltip: s.tooltip,
    icon: s.icon ? <Icon name={s.icon} size={14} /> : undefined,
  };
}

function ThinkingCell({ props }) {
  const hostRef = useRef(null);
  const steps = (props.steps ?? []).map((st) =>
    st.kind === "search"
      ? {
          kind: "search",
          label: st.label,
          activeLabel: st.active_label,
          sources: (st.sources ?? []).map(mapSource),
          moreSources: (st.more_sources ?? []).map(mapSource),
        }
      : {
          kind: "step",
          label: st.label,
        },
  );

  useEffect(() => {
    postAdvanceHooks.push(() => {
      const root = hostRef.current;
      if (!root) return;
      if (Array.isArray(props.pin_expanded_more) && props.pin_expanded_more.length > 0) {
        const btns = root.querySelectorAll(".ui-think__more");
        for (const idx of props.pin_expanded_more) {
          btns[idx]?.click();
        }
      }
      if (props.pin_open === false) {
        root.querySelector(".ui-think__head")?.click();
      }
    });
  }, []);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 360 }}>
      <ThinkingState
        steps={steps}
        doneLabel={props.done_label}
        stepMs={props.step_ms}
      />
    </div>
  );
}

export default function cell(props) {
  return <ThinkingCell props={props} />;
}
