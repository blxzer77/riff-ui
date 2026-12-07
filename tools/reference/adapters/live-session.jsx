import { LiveSession } from "@riff/component";
import { Icon } from "@riff/gallery";

// Pin Date.now and suppress periodic clock ticks so running/done elapsed times
// match GPUI snapshots deterministically.
const FIXED_NOW = 1_700_000_000_000;
Date.now = () => FIXED_NOW;
const realSetInterval = window.setInterval.bind(window);
window.setInterval = (fn, delay = 0, ...args) => {
  if (typeof delay === "number" && delay >= 100) return 0;
  return realSetInterval(fn, delay, ...args);
};

export const freezeCss = `
  /* freeze_ms: @@FREEZE_MS@@ */
  .ui-lss, .ui-lss *, .ui-lss *::before, .ui-lss *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-st h2 {
    font-family: inherit;
    color: inherit;
    margin: 0;
  }
  .ui-crs h2, .ui-crs h3, .ui-crs h4 {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

const noop = () => {};

function NotionSvg({ size = 10 }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path
        fill="currentColor"
        d="M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z"
      />
    </svg>
  );
}

function FigmaSvg({ size = 10 }) {
  return (
    <svg width={size} height={size} viewBox="0 0 38 57" aria-hidden="true">
      <path fill="#0acf83" d="M9.5 57C14.7467 57 19 52.7467 19 47.5V38H9.5C4.25329 38 0 42.2533 0 47.5C0 52.7467 4.25329 57 9.5 57Z" />
      <path fill="#a259ff" d="M0 28.5C0 23.2533 4.25329 19 9.5 19H19V38H9.5C4.25329 38 0 33.7467 0 28.5Z" />
      <path fill="#f24e1e" d="M0 9.5C0 4.25329 4.25329 0 9.5 0H19V19H9.5C4.25329 19 0 14.7467 0 9.5Z" />
      <path fill="#ff7262" d="M19 0H28.5C33.7467 0 38 4.25329 38 9.5C38 14.7467 33.7467 19 28.5 19H19V0Z" />
      <path fill="#1abcfe" d="M38 28.5C38 33.7467 33.7467 38 28.5 38C23.2533 38 19 33.7467 19 28.5C19 23.2533 23.2533 19 28.5 19C33.7467 19 38 23.2533 38 28.5Z" />
    </svg>
  );
}

function StripeSvg({ size = 10 }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path
        fill="#635bff"
        d="M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z"
      />
    </svg>
  );
}

function GitHubSvg({ size = 10 }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path
        fill="currentColor"
        d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"
      />
    </svg>
  );
}

function SlackSvg({ size = 10 }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path fill="#36c5f0" d="M8.834 5.042a2.528 2.528 0 0 1-2.521-2.52A2.528 2.528 0 0 1 8.834 0a2.528 2.528 0 0 1 2.521 2.522v2.52H8.834zm0 1.271a2.528 2.528 0 0 1 2.521 2.521 2.528 2.528 0 0 1-2.521 2.521H2.522A2.528 2.528 0 0 1 0 8.834a2.528 2.528 0 0 1 2.522-2.521h6.312z" />
      <path fill="#2eb67d" d="M18.956 8.834a2.528 2.528 0 0 1 2.522-2.521A2.528 2.528 0 0 1 24 8.834a2.528 2.528 0 0 1-2.522 2.521h-2.522V8.834zm-1.268 0a2.528 2.528 0 0 1-2.523 2.521 2.527 2.527 0 0 1-2.52-2.521V2.522A2.527 2.527 0 0 1 15.165 0a2.528 2.528 0 0 1 2.523 2.522v6.312z" />
      <path fill="#ecb22e" d="M15.165 18.956a2.528 2.528 0 0 1 2.523 2.522A2.528 2.528 0 0 1 15.165 24a2.527 2.527 0 0 1-2.52-2.522v-2.522h2.52zm0-1.268a2.527 2.527 0 0 1-2.52-2.523 2.526 2.526 0 0 1 2.52-2.52h6.313A2.527 2.527 0 0 1 24 15.165a2.528 2.528 0 0 1-2.522 2.523h-6.313z" />
      <path fill="#e01e5a" d="M5.042 15.165a2.528 2.528 0 0 1-2.52 2.523A2.528 2.528 0 0 1 0 15.165a2.527 2.527 0 0 1 2.522-2.52h2.52v2.52zm1.271 0a2.527 2.527 0 0 1 2.521-2.52 2.527 2.527 0 0 1 2.521 2.52v6.313A2.528 2.528 0 0 1 8.834 24a2.528 2.528 0 0 1-2.521-2.522v-6.313z" />
    </svg>
  );
}

function mapIcon(name, size) {
  if (!name) return undefined;
  switch (String(name).toLowerCase()) {
    case "notion":
      return <NotionSvg size={size} />;
    case "figma":
      return <FigmaSvg size={size} />;
    case "stripe":
      return <StripeSvg size={size} />;
    case "github":
      return <GitHubSvg size={size} />;
    case "slack":
      return <SlackSvg size={size} />;
    default:
      return <Icon name={name} size={size} />;
  }
}

const CLAUDE_RAYS_PATH =
  "M600 600L1083 515M600 600L1018 752M600 600L912 972M600 600L679 1048M600 600L431 1065M600 600L263 883M600 600L117 685M600 600L177 446M600 600L288 228M600 600L523 162M600 600L769 135M600 600L945 311";

const OPENAI_KNOT_PATH =
  "M13.47 14.55L16.29 9.68A4.96 4.96 0 0 0 7.76 4.65M10.53 14.55L16.16 14.55A4.96 4.96 0 0 0 16.24 4.65M9.06 12.00L11.87 16.88A4.96 4.96 0 0 0 20.49 12.00M10.53 9.45L7.71 14.33A4.96 4.96 0 0 0 16.24 19.35M13.47 9.45L7.84 9.45A4.96 4.96 0 0 0 7.76 19.35M14.94 12.00L12.13 7.13A4.96 4.96 0 0 0 3.51 12.00";

const GEMINI_STAR_PATH =
  "M12 1C12 7.075 16.925 12 23 12C16.925 12 12 16.925 12 23C12 16.925 7.075 12 1 12C7.075 12 12 7.075 12 1Z";

let gradSeq = 0;

function mapModelIcon(kind) {
  if (kind === "claude") {
    return (
      <svg viewBox="0 0 1200 1200" width="12" height="12" fill="none" aria-hidden="true">
        <path
          d={CLAUDE_RAYS_PATH}
          stroke="#D97757"
          strokeWidth="76"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>
    );
  }
  if (kind === "openai") {
    return (
      <svg viewBox="0 0 24 24" width="12" height="12" fill="none" aria-hidden="true">
        <path
          d={OPENAI_KNOT_PATH}
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>
    );
  }
  if (kind === "gemini") {
    const gradId = `lss-gem-${++gradSeq}`;
    return (
      <svg viewBox="0 0 24 24" width="12" height="12" fill="none" aria-hidden="true">
        <defs>
          <linearGradient id={gradId} x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor="#1C7DFF" />
            <stop offset="50%" stopColor="#1C69FF" />
            <stop offset="100%" stopColor="#B04DFF" />
          </linearGradient>
        </defs>
        <path d={GEMINI_STAR_PATH} fill={`url(#${gradId})`} />
      </svg>
    );
  }
  return undefined;
}

export default function cell(props) {
  const logos = props.logos
    ? Object.fromEntries(props.logos.map((k) => [k, mapIcon(k, 10)]))
    : undefined;

  const agents = (props.agents ?? []).map((a) => ({
    id: a.id,
    name: a.name,
    model: a.model,
    avatar: mapIcon(a.avatar, 14),
  }));

  const messages = (props.messages ?? []).map((m) => ({
    id: m.id,
    from: m.from,
    to: m.to,
    kind: m.kind,
    text: m.text,
    at: m.at,
    replyTo: m.replyTo,
    typing: m.typing,
    attachments: m.attachments,
    details: m.details
      ? {
          facts: m.details.facts,
          items: m.details.items?.map((it) => ({
            label: it.label,
            detail: it.detail,
            icon: mapIcon(it.icon, 12),
          })),
        }
      : undefined,
  }));

  const steps = (props.steps ?? []).map((s) => {
    const stepElapsed = s.elapsedMs ?? s.elapsed_ms;
    return {
      id: s.id,
      title: s.title,
      status: s.status,
      agent: s.agent,
      duration: s.durationMs ?? s.duration_ms,
      startedAt: stepElapsed != null ? FIXED_NOW - stepElapsed : undefined,
      notes: s.notes,
    };
  });

  const context = props.context
    ? {
        parts: props.context.parts ?? [],
        limit: props.context.limit,
        model: props.context.model,
        modelIcon: mapModelIcon(props.context.modelIcon),
      }
    : undefined;

  const elapsed = props.elapsedMs ?? props.startedOffsetMs;
  const startedAt = elapsed != null ? FIXED_NOW - elapsed : undefined;

  return (
    <div style={{ width: props.width ?? 1016 }}>
      <LiveSession
        task={props.task}
        agents={agents}
        messages={messages}
        steps={steps}
        context={context}
        status={props.status}
        startedAt={startedAt}
        live={props.live}
        logos={logos}
        focusAgent={props.focusAgent}
        maxHeight={props.maxHeight}
        onSend={props.composer ? noop : undefined}
        onPause={props.canPause ? noop : undefined}
        onResume={props.canResume ? noop : undefined}
      />
    </div>
  );
}
