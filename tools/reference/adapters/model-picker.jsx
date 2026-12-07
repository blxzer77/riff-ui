import { ModelPicker } from "@riff/component";

const SPARKLE = (
  <svg viewBox="0 0 12 12" fill="none" aria-hidden="true">
    <path
      d="M6 1.5 7.1 4.9 10.5 6 7.1 7.1 6 10.5 4.9 7.1 1.5 6 4.9 4.9Z"
      fill="currentColor"
    />
  </svg>
);

const MODELS = [
  {
    id: "opus",
    name: "Opus 5.5",
    description: "Hardest problems",
    speed: 2,
    quality: 5,
    cost: 5,
    latencyMs: 2100,
    pricePerM: 25,
  },
  {
    id: "sonnet",
    name: "Sonnet 5.5",
    description: "Everyday work",
    speed: 4,
    quality: 4,
    cost: 3,
    latencyMs: 900,
    pricePerM: 15,
  },
  {
    id: "haiku",
    name: "Haiku 5.5",
    description: "Quick and light",
    speed: 5,
    quality: 3,
    cost: 1,
    latencyMs: 400,
    pricePerM: 4,
  },
  {
    id: "auto",
    name: "Auto",
    description: "Picks per message",
    icon: SPARKLE,
  },
];

export const freezeCss = `
  .ui-mdp, .ui-mdp *, .ui-mdp *::before, .ui-mdp *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-mdp__swap-item[data-out] {
    display: none !important;
  }
  .mp-inline .ui-mdp__pop {
    position: static !important;
    margin-top: 6px;
    transform: none !important;
  }
`;

export default function cell(props) {
  return (
    <div className={props.inline_popover ? "mp-inline" : undefined}>
      <ModelPicker
        models={MODELS}
        value={props.value ?? "sonnet"}
        thinking={props.thinking ?? false}
        effort={props.effort ?? "medium"}
        webSearch={props.web_search ?? false}
        open={props.open ?? false}
        align={props.align ?? "start"}
        side={props.side ?? "bottom"}
      />
    </div>
  );
}
