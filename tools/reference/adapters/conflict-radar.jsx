import { ConflictRadar } from "@riff/component";

export const freezeCss = `
  .ui-cr, .ui-cr *, .ui-cr *::before, .ui-cr *::after {
    animation: none !important;
    transition: none !important;
  }
`;

const CLAUDE_MARK = (
  <svg width="18" height="18" viewBox="0 0 18 18" fill="none" aria-hidden="true">
    <rect width="18" height="18" rx="5" fill="#d97757" />
    <path
      d="M9 4.8v8.4M4.8 9h8.4M6.03 6.03l5.94 5.94M11.97 6.03l-5.94 5.94"
      stroke="#ffffff"
      strokeWidth="1.4"
      strokeLinecap="round"
    />
  </svg>
);

const OPENAI_MARK = (
  <svg width="18" height="18" viewBox="0 0 18 18" fill="none" aria-hidden="true">
    <rect width="18" height="18" rx="5" fill="var(--ui-cr-chip, #171717)" />
    <polygon
      points="12.29,7.1 12.29,10.9 9,12.8 5.71,10.9 5.71,7.1 9,5.2"
      stroke="var(--ui-cr-chip-ink, #ffffff)"
      strokeWidth="1.25"
      fill="none"
    />
    <circle cx="9" cy="9" r="1.4" fill="var(--ui-cr-chip-ink, #ffffff)" />
  </svg>
);

const GROK_MARK = (
  <svg width="18" height="18" viewBox="0 0 18 18" fill="none" aria-hidden="true">
    <rect width="18" height="18" rx="5" fill="#18181b" />
    <path
      d="M12.6 9A3.6 3.6 0 1 1 9 5.4"
      stroke="#ffffff"
      strokeWidth="1.3"
      strokeLinecap="round"
    />
    <path
      d="M6.5 12.2L12.2 5.8"
      stroke="#ffffff"
      strokeWidth="1.4"
      strokeLinecap="round"
    />
  </svg>
);

const AGENTS_MAIN = [
  { id: "stripe", name: "Stripe v2", model: "Claude Opus", avatar: CLAUDE_MARK, status: "done" },
  { id: "retries", name: "Retries", model: "GPT-5", avatar: OPENAI_MARK, status: "done" },
  { id: "tax", name: "Tax calc", model: "Grok 3", avatar: GROK_MARK, status: "done" },
];

const FILES_MAIN = [
  {
    path: "src/checkout/payment.ts",
    edits: [
      {
        agentId: "stripe",
        lines: [40, 68],
        summary: "Moves capture into PaymentIntent v2 with automatic 3DS confirmation.",
      },
      {
        agentId: "retries",
        lines: [52, 74],
        summary: "Wraps charge calls with idempotent exponential backoff on 5xx errors.",
      },
    ],
  },
  {
    path: "src/checkout/receipt.ts",
    edits: [
      {
        agentId: "stripe",
        lines: [14, 32],
        summary: "Reads card brand and receipt URL from the latest charge object.",
      },
      {
        agentId: "tax",
        lines: [24, 48],
        summary: "Splits VAT and regional tax lines before formatting totals.",
      },
    ],
  },
  {
    path: "src/checkout/tax.ts",
    edits: [{ agentId: "tax", lines: [1, 44], summary: "Adds EU VAT lookup table." }],
  },
  {
    path: "src/checkout/backoff.ts",
    edits: [{ agentId: "retries", lines: [1, 29], summary: "Jittered retry helper." }],
  },
];

const AGENTS_CLEAN = [
  { id: "docs", name: "Docs sync", status: "done" },
  { id: "lint", name: "Lint pass", status: "done" },
];

const FILES_CLEAN = [
  { path: "src/checkout/payment.ts", edits: [{ agentId: "lint", lines: [1, 18] }] },
  { path: "docs/checkout.md", edits: [{ agentId: "docs", lines: [10, 42] }] },
  { path: "src/checkout/tax.ts", edits: [{ agentId: "lint", lines: [50, 72] }] },
];

export default function render(props) {
  const width = props.width ?? 560;
  const variant = props.variant ?? "open";
  let agents = AGENTS_MAIN;
  let files = FILES_MAIN;
  let resolved;

  if (variant === "settled") {
    resolved = {
      "src/checkout/payment.ts": "stripe",
      "src/checkout/receipt.ts": "tax",
    };
  } else if (variant === "clean") {
    agents = AGENTS_CLEAN;
    files = FILES_CLEAN;
  } else if (variant === "narrow") {
    files = FILES_MAIN.slice(0, 3);
  }

  return (
    <div style={{ width }}>
      <ConflictRadar agents={agents} files={files} resolved={resolved} />
    </div>
  );
}
