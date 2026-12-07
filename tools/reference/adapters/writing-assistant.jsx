import { useEffect, useRef } from "react";
import { WritingAssistant } from "@riff/component";

// Virtual clock to fast-forward WritingAssistant's simulated dictation and
// streaming reply timers synchronously for deterministic story captures.
const realSetTimeout = window.setTimeout.bind(window);
const realClearTimeout = window.clearTimeout.bind(window);
const realSetInterval = window.setInterval.bind(window);
const realClearInterval = window.clearInterval.bind(window);

let virtualNow = 1_000_000;
let nextId = 1;
const pendingTimeouts = new Map();
const pendingIntervals = new Map();

window.setTimeout = (fn, delay = 0, ...args) => {
  if (typeof delay === "number" && delay >= 30) {
    const id = nextId++;
    pendingTimeouts.set(id, { fn, args, due: virtualNow + delay });
    return id;
  }
  return realSetTimeout(fn, delay, ...args);
};

window.clearTimeout = (id) => {
  if (pendingTimeouts.has(id)) pendingTimeouts.delete(id);
  else realClearTimeout(id);
};

window.setInterval = (fn, delay = 0, ...args) => {
  if (typeof delay === "number" && delay >= 30) {
    const id = nextId++;
    pendingIntervals.set(id, { fn, args, delay, due: virtualNow + delay });
    return id;
  }
  return realSetInterval(fn, delay, ...args);
};

window.clearInterval = (id) => {
  if (pendingIntervals.has(id)) pendingIntervals.delete(id);
  else realClearInterval(id);
};

function advanceVirtual(ms) {
  const target = virtualNow + ms;
  let guard = 0;
  while (guard++ < 500) {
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
      entry?.fn(...entry.args);
    } else {
      const entry = pendingIntervals.get(pickId);
      if (entry) {
        entry.due += entry.delay;
        entry.fn(...entry.args);
      }
    }
  }
  virtualNow = target;
}

const nativeTextareaValue = Object.getOwnPropertyDescriptor(
  HTMLTextAreaElement.prototype,
  "value",
).set;

export const freezeCss = `
  .ui-wa {
    box-sizing: border-box;
  }
  .ui-wa__welcome,
  .ui-wa__msg,
  .ui-wa__send {
    animation: none !important;
  }
  .ui-wa__blob,
  .ui-wa__mic[data-listening] .ui-wa__pulse,
  .ui-wa__wave i,
  .ui-wa__typing i {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
  .ui-wa__wave i:nth-child(2) {
    animation-delay: calc(-@@FREEZE_MS@@ms - 350ms) !important;
  }
  .ui-wa__wave i:nth-child(3) {
    animation-delay: calc(-@@FREEZE_MS@@ms - 700ms) !important;
  }
`;

function AssistantCell({ props }) {
  const hostRef = useRef(null);

  useEffect(() => {
    const root = hostRef.current;
    if (!root) return;

    if (props.pin_draft) {
      const ta = root.querySelector("textarea");
      if (ta) {
        nativeTextareaValue.call(ta, props.pin_draft);
        ta.dispatchEvent(new Event("input", { bubbles: true }));
      }
    }

    if (props.pin_chat_prompt) {
      const chips = [...root.querySelectorAll(".ui-wa__chip")];
      const match = chips.find((c) => c.textContent === props.pin_chat_prompt);
      if (match) {
        match.click();
        // Flush async Promise.all + 700ms typing + word stream
        Promise.resolve().then(() => {
          advanceVirtual(750);
          Promise.resolve().then(() => {
            advanceVirtual(3000);
          });
        });
      }
    }

    if (props.pin_dictating) {
      const mic = root.querySelector(".ui-wa__mic");
      if (mic) {
        // Snapshot existing timers from other cells so we only advance dictation's own timers.
        const before = new Set(pendingTimeouts.keys());
        mic.click();
        const mine = [...pendingTimeouts.keys()].filter((k) => !before.has(k));
        // 4 words ("Write a friendly reminder"): 260 + 3*170 = 770ms -> fire first 4 timers and cancel the rest.
        const target = virtualNow + 780;
        for (const id of mine) {
          const entry = pendingTimeouts.get(id);
          pendingTimeouts.delete(id);
          if (entry && entry.due <= target) {
            entry.fn(...entry.args);
          }
        }
      }
    }
  }, []);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 380 }}>
      <WritingAssistant
        name={props.name}
        tagline={props.tagline}
        greeting={props.greeting}
        suggestions={props.suggestions}
        placeholder={props.placeholder}
        speech="simulate"
        dictation={props.dictation}
      />
    </div>
  );
}

export default function cell(props) {
  return <AssistantCell props={props} />;
}
