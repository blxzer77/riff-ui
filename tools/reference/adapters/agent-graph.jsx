import { AgentGraph } from "@riff/component";

export const freezeCss = `
  .ui-agg, .ui-agg *, .ui-agg *::before, .ui-agg *::after {
    transition: none !important;
  }
  .ui-agg__edge {
    animation: none !important;
    stroke-dasharray: none !important;
    stroke-dashoffset: 0 !important;
  }
  .ui-agg__body {
    animation: none !important;
    opacity: 1 !important;
    transform: none !important;
  }
  .ui-agg__badge {
    animation: none !important;
    opacity: 1 !important;
    transform: none !important;
  }
  .ui-agg__halo {
    animation: none !important;
    opacity: 1 !important;
  }
  .ui-agg__chip, .ui-agg__card, .ui-agg__call {
    animation: none !important;
    opacity: 1 !important;
    transform: none !important;
  }
  .ui-agg__ring, .ui-agg__spin, .ui-agg__pulse, .ui-agg__badge svg {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
  .ui-agg h2, .ui-agg h3 {
    font-family: inherit;
  }
`;

const noop = () => {};
const DEFAULT_NOW = 1_700_000_000_000;

function NodeGlyph({ name }) {
  switch (name) {
    case "claude":
      return (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none" aria-hidden="true">
          <g stroke="#d97757" strokeWidth="1.65" strokeLinecap="round">
            <line x1="12.7" y1="10.5" x2="18.6" y2="11.7" />
            <line x1="11.6" y1="12.3" x2="15.0" y2="17.3" />
            <line x1="9.5" y1="12.7" x2="8.3" y2="18.6" />
            <line x1="7.7" y1="11.6" x2="2.7" y2="15.0" />
            <line x1="7.3" y1="9.5" x2="1.4" y2="8.3" />
            <line x1="8.4" y1="7.7" x2="5.0" y2="2.7" />
            <line x1="10.5" y1="7.3" x2="11.7" y2="1.4" />
            <line x1="12.3" y1="8.4" x2="17.3" y2="5.0" />
          </g>
          <circle cx="10" cy="10" r="2.6" fill="#d97757" />
        </svg>
      );
    case "openai":
      return (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none" aria-hidden="true">
          <polygon
            points="10,3.2 15.9,6.6 15.9,13.4 10,16.8 4.1,13.4 4.1,6.6"
            stroke="currentColor"
            strokeWidth="1.65"
            strokeLinejoin="round"
          />
          <circle cx="10" cy="10" r="2.4" fill="currentColor" />
        </svg>
      );
    case "gemini":
      return (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="#4fb0fe" aria-hidden="true">
          <path d="M10 1.5C10.8 7.2 12.8 9.2 18.5 10C12.8 10.8 10.8 12.8 10 18.5C9.2 12.8 7.2 10.8 1.5 10C7.2 9.2 9.2 7.2 10 1.5Z" />
        </svg>
      );
    case "github":
      return (
        <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">
          <path
            fill="currentColor"
            d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"
          />
        </svg>
      );
    case "notion":
      return (
        <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">
          <path
            fill="currentColor"
            d="M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z"
          />
        </svg>
      );
    case "slack":
      return (
        <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">
          <path fill="#36c5f0" d="M8.834 5.042a2.528 2.528 0 0 1-2.521-2.52A2.528 2.528 0 0 1 8.834 0a2.528 2.528 0 0 1 2.521 2.522v2.52H8.834zm0 1.271a2.528 2.528 0 0 1 2.521 2.521 2.528 2.528 0 0 1-2.521 2.521H2.522A2.528 2.528 0 0 1 0 8.834a2.528 2.528 0 0 1 2.522-2.521h6.312z" />
          <path fill="#2eb67d" d="M18.956 8.834a2.528 2.528 0 0 1 2.522-2.521A2.528 2.528 0 0 1 24 8.834a2.528 2.528 0 0 1-2.522 2.521h-2.522V8.834zm-1.268 0a2.528 2.528 0 0 1-2.523 2.521 2.527 2.527 0 0 1-2.52-2.521V2.522A2.527 2.527 0 0 1 15.165 0a2.528 2.528 0 0 1 2.523 2.522v6.312z" />
          <path fill="#ecb22e" d="M15.165 18.956a2.528 2.528 0 0 1 2.523 2.522A2.528 2.528 0 0 1 15.165 24a2.527 2.527 0 0 1-2.52-2.522v-2.522h2.52zm0-1.268a2.527 2.527 0 0 1-2.52-2.523 2.526 2.526 0 0 1 2.52-2.52h6.313A2.527 2.527 0 0 1 24 15.165a2.528 2.528 0 0 1-2.522 2.523h-6.313z" />
          <path fill="#e01e5a" d="M5.042 15.165a2.528 2.528 0 0 1-2.52 2.523A2.528 2.528 0 0 1 0 15.165a2.527 2.527 0 0 1 2.522-2.52h2.52v2.52zm1.271 0a2.527 2.527 0 0 1 2.521-2.52 2.527 2.527 0 0 1 2.521 2.52v6.313A2.528 2.528 0 0 1 8.834 24a2.528 2.528 0 0 1-2.521-2.522v-6.313z" />
        </svg>
      );
    case "linear":
      return (
        <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">
          <path fill="#5e6ad2" d="M2.6 14.3L9.7 21.4A10.2 10.2 0 0 1 2.6 14.3Z" />
          <path fill="#5e6ad2" d="M1.8 11.4L12.6 22.2A10.5 10.5 0 0 1 10.5 22.1L1.9 13.5A10.5 10.5 0 0 1 1.8 11.4Z" />
          <path fill="#5e6ad2" d="M2.3 8.6L15.4 21.7A10.5 10.5 0 0 1 13.8 22.1L1.9 10.2A10.5 10.5 0 0 1 2.3 8.6Z" />
          <path fill="#5e6ad2" d="M3.7 5.8A10.2 10.2 0 0 1 18.2 20.3L3.7 5.8Z" />
        </svg>
      );
    case "search":
      return (
        <svg
          width="18"
          height="18"
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinecap="round"
          aria-hidden="true"
        >
          <circle cx="8.8" cy="8.8" r="5.2" />
          <line x1="12.8" y1="12.8" x2="17.2" y2="17.2" />
        </svg>
      );
    case "db":
      return (
        <svg
          width="18"
          height="18"
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinecap="round"
          aria-hidden="true"
        >
          <ellipse cx="10" cy="5.2" rx="6" ry="2.2" />
          <path d="M4 5.2V14.8C4 16 6.7 17 10 17C13.3 17 16 16 16 14.8V5.2" />
          <path d="M4 10C4 11.2 6.7 12.2 10 12.2C13.3 12.2 16 11.2 16 10" />
        </svg>
      );
    default:
      return undefined;
  }
}

export default function cell(props) {
  const nodes = (props.nodes ?? []).map((n) => ({
    id: n.id,
    name: n.name,
    short: n.short,
    kind: n.kind,
    lead: n.lead,
    status: n.status,
    detail: n.detail,
    doing: n.doing,
    cost: n.cost,
    icon: n.icon ? <NodeGlyph name={n.icon} /> : undefined,
  }));

  const edges = (props.edges ?? []).map((e) => (Array.isArray(e) ? e : [e.from, e.to]));

  return (
    <div style={{ width: props.width ?? 720 }}>
      <AgentGraph
        title={props.title}
        nodes={nodes}
        edges={edges}
        calls={props.calls ?? []}
        height={props.height}
        heatWindow={props.heat_window}
        now={props.now ?? DEFAULT_NOW}
        onSelect={noop}
      />
    </div>
  );
}
