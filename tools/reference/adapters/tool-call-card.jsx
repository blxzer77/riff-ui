import { ToolCallCard, ToolCallGroup } from "@riff/component";

export const freezeCss = `
  .ui-tcl, .ui-tcl *, .ui-tcl-group, .ui-tcl-group *, .ui-tcl *::after, .ui-tcl-group *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-tcl__ok path {
    stroke-dashoffset: 0 !important;
  }
  .ui-tcl__shine::after {
    display: none !important;
  }
  .ui-tcl :is(h2, h3, h4), .ui-tcl-group :is(h2, h3, h4) {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

const noop = () => {};

function ToolIcon({ name }) {
  const common = {
    width: 14,
    height: 14,
    viewBox: "0 0 16 16",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.45,
    strokeLinecap: "round",
    strokeLinejoin: "round",
    "aria-hidden": "true",
  };
  switch (name) {
    case "globe":
      return (
        <svg {...common}>
          <circle cx="8" cy="8" r="5.5" />
          <path d="M2.5 8h11" />
          <ellipse cx="8" cy="8" rx="2.6" ry="5.5" />
        </svg>
      );
    case "database":
      return (
        <svg {...common}>
          <ellipse cx="8" cy="4.2" rx="4.8" ry="1.8" />
          <path d="M3.2 4.2v7.6c0 1 2.15 1.8 4.8 1.8s4.8-.8 4.8-1.8V4.2" />
          <path d="M3.2 8c0 1 2.15 1.8 4.8 1.8s4.8-.8 4.8-1.8" />
        </svg>
      );
    case "search":
      return (
        <svg {...common}>
          <circle cx="7" cy="7" r="4.4" />
          <path d="M10.3 10.3L13.6 13.6" />
        </svg>
      );
    case "file":
      return (
        <svg {...common}>
          <path d="M3.8 2.2h5.6l3 3v8.6H3.8z" />
          <path d="M9.4 2.2v3h3" />
        </svg>
      );
    case "terminal":
      return (
        <svg {...common}>
          <path d="M3.2 5.2l3.6 3-3.6 3" />
          <path d="M8.2 11.2H13" />
        </svg>
      );
    case "mail":
      return (
        <svg {...common}>
          <rect x="2.4" y="3.8" width="11.2" height="8.4" />
          <path d="M2.6 4.4L8 8.6l5.4-4.2" />
        </svg>
      );
    case "wrench":
      return (
        <svg {...common}>
          <path d="M10 4l2 2 1.6-1.6v2.4l-2 2H9.2l-4.8 4.8-2-2 4.8-4.8V4.4l2-2h2.4z" />
        </svg>
      );
    default:
      return undefined;
  }
}

function parsePayload(raw) {
  if (raw == null) return undefined;
  if (typeof raw !== "string") return raw;
  const trimmed = raw.trim();
  if (
    trimmed.startsWith("{") ||
    trimmed.startsWith("[") ||
    trimmed === "true" ||
    trimmed === "false" ||
    trimmed === "null"
  ) {
    try {
      return JSON.parse(trimmed);
    } catch {
      return raw;
    }
  }
  return raw;
}

function renderCard(p, key) {
  return (
    <ToolCallCard
      key={key}
      name={p.name}
      status={p.status ?? "success"}
      summary={p.summary}
      icon={p.icon ? <ToolIcon name={p.icon} /> : undefined}
      args={parsePayload(p.args)}
      result={parsePayload(p.result)}
      error={p.error}
      duration={p.duration}
      defaultOpen={p.default_open}
      openOnError={p.open_on_error}
      maxCodeHeight={p.max_code_height}
      onRetry={p.can_retry ? noop : undefined}
    />
  );
}

export default function cell(props) {
  const width = props.width ?? 440;
  if (props.kind === "group") {
    return (
      <div style={{ width }}>
        <ToolCallGroup
          label={props.label}
          runningLabel={props.running_label}
          duration={props.duration}
          defaultOpen={props.default_open}
        >
          {(props.cards ?? []).map((c, idx) => renderCard(c, `${c.name}-${idx}`))}
        </ToolCallGroup>
      </div>
    );
  }
  return <div style={{ width }}>{renderCard(props, props.name)}</div>;
}
