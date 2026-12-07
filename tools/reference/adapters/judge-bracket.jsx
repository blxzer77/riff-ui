import { JudgeBracket } from "@riff/component";

export const freezeCss = `
  .ui-jb, .ui-jb *, .ui-jb *::before, .ui-jb *::after {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
    transition: none !important;
  }
`;

const CLAUDE_ICON = (
  <svg width="11" height="11" viewBox="0 0 11 11" fill="none" aria-hidden="true">
    <path
      d="M5.5 1.7v7.6M1.7 5.5h7.6M2.81 2.81l5.38 5.38M8.19 2.81L2.81 8.19"
      stroke="#d97757"
      strokeWidth="1.3"
      strokeLinecap="round"
    />
  </svg>
);

const OPENAI_ICON = (
  <svg width="11" height="11" viewBox="0 0 11 11" fill="none" aria-hidden="true">
    <polygon
      points="8.62,3.7 8.62,7.3 5.5,9.1 2.38,7.3 2.38,3.7 5.5,1.9"
      stroke="currentColor"
      strokeWidth="1.2"
      fill="none"
    />
    <circle cx="5.5" cy="5.5" r="1.3" fill="currentColor" />
  </svg>
);

const GROK_ICON = (
  <svg width="11" height="11" viewBox="0 0 11 11" fill="none" aria-hidden="true">
    <path d="M8.8 5.5A3.3 3.3 0 1 1 5.5 2.2" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" />
    <path d="M3.2 8.5L8.5 2.5" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
  </svg>
);

const GEMINI_ICON = (
  <svg width="11" height="11" viewBox="0 0 11 11" fill="none" aria-hidden="true">
    <path
      d="M5.5 1.3 6.6 4.4 9.7 5.5 6.6 6.6 5.5 9.7 4.4 6.6 1.3 5.5 4.4 4.4Z"
      fill="#4285f4"
    />
  </svg>
);

const FOUR_CONTENDERS = [
  {
    id: "claude",
    name: "Claude Opus",
    icon: CLAUDE_ICON,
    meta: "$0.014 · 1.6s",
    output: "Wraps fetch with full-jitter exponential backoff and preserves AbortError.",
  },
  {
    id: "gpt",
    name: "GPT-5",
    icon: OPENAI_ICON,
    meta: "$0.011 · 1.2s",
    output: "Retries 5xx and 429 responses up to 3 times using Retry-After when present.",
  },
  {
    id: "grok",
    name: "Grok 3",
    icon: GROK_ICON,
    meta: "$0.009 · 1.1s",
    output: "Combines a lightweight circuit breaker with bounded backoff per host.",
  },
  {
    id: "gemini",
    name: "Gemini Pro",
    icon: GEMINI_ICON,
    meta: "$0.007 · 0.9s",
    output: "Uses AbortSignal.timeout with two fast retries on transient network faults.",
  },
];

const SETTLED_VERDICTS = {
  "0:0": {
    winner: "claude",
    scores: [9.4, 8.7],
    reason: "Claude Opus preserves AbortError and avoids thundering herds with full jitter.",
  },
  "0:1": {
    winner: "grok",
    scores: [8.9, 8.2],
    reason: "Grok 3 prevents cascading overload with its per-host breaker.",
  },
  "1:0": {
    winner: "claude",
    scores: [9.5, 8.8],
    reason: "Cleaner edge-case handling, concise API, and zero extra state to manage.",
  },
};

const JUDGING_VERDICTS = {
  "0:0": {
    winner: "claude",
    scores: [9.4, 8.7],
    reason: "Claude Opus preserves AbortError and avoids thundering herds with full jitter.",
  },
};

export default function render(props) {
  const width = props.width ?? 580;
  const variant = props.variant ?? "settled";

  if (variant === "final-only") {
    return (
      <div style={{ width }}>
        <JudgeBracket
          task="Write concise release note"
          judge="Sonnet 4.5"
          contenders={FOUR_CONTENDERS.slice(0, 2)}
          verdicts={{
            "0:0": {
              winner: "claude",
              scores: [9.2, 8.5],
              reason: "More specific impact framing and clearer upgrade steps.",
            },
          }}
          onPick={() => {}}
        />
      </div>
    );
  }

  return (
    <div style={{ width }}>
      <JudgeBracket
        task="Retry helper with jitter"
        judge="Sonnet 4.5"
        contenders={FOUR_CONTENDERS}
        verdicts={variant === "judging" ? JUDGING_VERDICTS : SETTLED_VERDICTS}
        judging={variant === "judging" ? "0:1" : undefined}
        onPick={variant === "judging" ? undefined : () => {}}
      />
    </div>
  );
}
