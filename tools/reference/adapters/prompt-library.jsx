import { PromptLibrary } from "@riff/component";

export const freezeCss = `
  .ui-pli, .ui-pli * {
    animation: none !important;
    transition: none !important;
  }
`;

const TEMPLATES = [
  {
    id: "meeting",
    title: "Summarize a meeting",
    category: "Notes",
    body: "Summarize the meeting below for {audience} in under {length}. Lead with the decisions, then list open questions about {topic}.",
    variables: {
      audience: { description: "Who reads the summary" },
      length: { description: "How long it may be", default: "150 words" },
      topic: { description: "What the open questions are about" },
    },
  },
  {
    id: "release",
    title: "Write release notes",
    category: "Product",
    body: "Write release notes for {product} {version} for {audience}. Keep the tone {tone} and group the changes into New, Improved and Fixed.",
    variables: {
      tone: { default: "friendly" },
    },
  },
  {
    id: "error",
    title: "Explain an error",
    category: "Debug",
    body: "Explain this {language} error in plain words: {error}. Say what most likely caused it and suggest a fix that works with {framework}.",
  },
  {
    id: "email",
    title: "Draft a cold email",
    category: "Sales",
    body: "Draft a short cold email to {name}, {role} at {company}. Open with {hook} and ask for a 15-minute call. No more than {length}.",
    variables: {
      length: { default: "120 words" },
    },
  },
];

const FILLED_TEMPLATES = [
  {
    id: "meeting",
    title: "Summarize a meeting",
    category: "Notes",
    body: "Summarize the meeting below for {audience} in under {length}. Lead with the decisions, then list open questions about {topic}.",
    variables: {
      audience: { description: "Who reads the summary", default: "product leads" },
      length: { description: "How long it may be", default: "150 words" },
      topic: { description: "What the open questions are about", default: "Q3 pricing" },
    },
  },
  ...TEMPLATES.slice(1),
];

export default function render(props) {
  const variant = props.variant ?? "default";
  if (variant === "filled") {
    return (
      <div style={{ width: 640 }}>
        <PromptLibrary templates={FILLED_TEMPLATES} />
      </div>
    );
  }
  if (variant === "narrow") {
    return (
      <div style={{ width: 440 }}>
        <PromptLibrary templates={TEMPLATES} />
      </div>
    );
  }
  return (
    <div style={{ width: 640 }}>
      <PromptLibrary templates={TEMPLATES} />
    </div>
  );
}
