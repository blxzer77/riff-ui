import { useEffect, useRef } from "react";
import { MessageActions } from "@riff/component";

export const freezeCss = `
  .ui-ma__swap-item,
  .ui-ma__thumb {
    animation: none !important;
  }
  .ui-ma__swap-item[data-out] {
    display: none !important;
  }
  .ui-ma__layer {
    transition: none !important;
  }
  .ui-ma__layer--check[data-on] .ui-ma__glyph {
    stroke-dashoffset: 0 !important;
  }
  .ui-ma__btn[data-busy] .ui-ma__spin {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
  .ui-ma__eq[data-on] i {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
  .ui-ma__eq[data-on] i:nth-child(2) {
    animation-delay: calc(-@@FREEZE_MS@@ms - 300ms) !important;
  }
  .ui-ma__eq[data-on] i:nth-child(3) {
    animation-delay: calc(-@@FREEZE_MS@@ms - 520ms) !important;
  }
  .ui-ma__eq[data-on] i:nth-child(4) {
    animation-delay: calc(-@@FREEZE_MS@@ms - 140ms) !important;
  }
`;

function ActionsCell({ props }) {
  const hostRef = useRef(null);

  useEffect(() => {
    const root = hostRef.current;
    if (!root) return;

    if (props.pin_copied) {
      root.querySelector(".ui-ma__btn--copy")?.click();
    }
    if (props.pin_vote === "up") {
      root.querySelector(".ui-ma__btn--up")?.click();
    } else if (props.pin_vote === "down" || props.pin_panel_open) {
      root.querySelector(".ui-ma__btn--down")?.click();
      if (props.pin_reason) {
        queueMicrotask(() => {
          const chips = [...root.querySelectorAll(".ui-ma__chip")];
          const match = chips.find((c) => c.textContent === props.pin_reason);
          match?.click();
          if (props.pin_sent) {
            queueMicrotask(() => {
              root.querySelector(".ui-ma__send")?.click();
            });
          }
        });
      }
    }
  }, []);

  return (
    <div
      ref={hostRef}
      style={{
        width: props.width ?? 280,
        paddingTop: props.pin_copied ? 28 : 0,
      }}
    >
      <MessageActions
        text={props.text ?? "Sample AI response text."}
        actions={props.actions}
        versions={props.versions}
        version={props.version}
        regenerating={props.regenerating}
        speaking={props.speaking}
        quiet={props.quiet ?? true}
      />
    </div>
  );
}

export default function cell(props) {
  return <ActionsCell props={props} />;
}
