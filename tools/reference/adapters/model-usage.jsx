import { ModelUsage } from "@riff/component";

if (typeof window !== "undefined") {
  const orig = window.matchMedia.bind(window);
  window.matchMedia = (q) =>
    q.includes("prefers-reduced-motion")
      ? {
          matches: true,
          media: q,
          onchange: null,
          addListener() {},
          removeListener() {},
          addEventListener() {},
          removeEventListener() {},
          dispatchEvent: () => false,
        }
      : orig(q);
}

export const freezeCss = `
  .ui-mu, .ui-mu * {
    animation: none !important;
    transition: none !important;
  }
`;

const PRICES = {
  opus: 15,
  sonnet: 3,
  haiku: 0.8,
  gpt: 10,
  mini: 0.6,
  gpro: 7,
  flash: 0.4,
  grok: 6,
  fast: 0.5,
};

const metric = (id, tokens) => ({
  tokens,
  cost: (tokens / 1e6) * PRICES[id],
  requests: Math.round(tokens / 2600),
});

const model = (id, name, tokens, split) => ({
  id,
  name,
  usage: metric(id, tokens),
  tasks: Object.fromEntries(
    Object.entries(split).map(([k, frac]) => [k, metric(id, Math.round(tokens * frac))]),
  ),
});

const COMPANIES = [
  {
    id: "anthropic",
    name: "Anthropic",
    models: [
      model("sonnet", "Claude Sonnet 4.5", 2180000, { code: 0.5, test: 0.2, search: 0.2, analyze: 0.1 }),
      model("opus", "Claude Opus 4.5", 1240000, { analyze: 0.3, code: 0.4, test: 0.15, search: 0.15 }),
      model("haiku", "Claude Haiku 4.5", 640000, { search: 0.6, analyze: 0.4 }),
    ],
  },
  {
    id: "openai",
    name: "OpenAI",
    models: [
      model("gpt", "GPT-5", 1520000, { code: 0.35, analyze: 0.35, search: 0.3 }),
      model("mini", "GPT-5 mini", 930000, { search: 0.7, test: 0.3 }),
    ],
  },
  {
    id: "google",
    name: "Google",
    models: [
      model("flash", "Gemini 3 Flash", 1160000, { search: 0.8, test: 0.2 }),
      model("gpro", "Gemini 3 Pro", 820000, { analyze: 0.6, search: 0.4 }),
    ],
  },
  {
    id: "xai",
    name: "xAI",
    models: [
      model("grok", "Grok 4", 540000, { analyze: 0.5, search: 0.5 }),
      model("fast", "Grok 4 Fast", 420000, { search: 0.6, test: 0.4 }),
    ],
  },
];

const PREVIOUS = { tokens: 7050000, cost: 58.0, requests: 2810 };

export default function render(props) {
  if (props.variant === "empty") {
    return (
      <div style={{ width: 520 }}>
        <ModelUsage
          title="This week"
          companies={[
            { id: "anthropic", name: "Anthropic", models: [] },
            { id: "openai", name: "OpenAI", models: [] },
          ]}
        />
      </div>
    );
  }
  if (props.variant === "cost") {
    return (
      <div style={{ width: 520 }}>
        <ModelUsage
          title="This week"
          companies={COMPANIES}
          previous={PREVIOUS}
          defaultMetric="cost"
        />
      </div>
    );
  }
  return (
    <div style={{ width: 520 }}>
      <ModelUsage title="This week" companies={COMPANIES} previous={PREVIOUS} />
    </div>
  );
}
