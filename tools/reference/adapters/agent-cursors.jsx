import { AgentCursors } from "@riff/component";

export const freezeCss = `
  .ui-acu, .ui-acu *, .ui-acu *::before, .ui-acu *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-acu h2 {
    font-family: inherit;
  }
`;

const noop = () => {};

const DIAGRAM_SVG =
  "data:image/svg+xml;utf8," +
  encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 200">` +
      `<rect width="320" height="200" fill="#eef2f7"/>` +
      `<rect x="22" y="36" width="84" height="128" rx="10" fill="#ffffff" stroke="#d8e0ec" stroke-width="1.5"/>` +
      `<rect x="34" y="52" width="46" height="8" rx="4" fill="#93c5fd"/>` +
      `<rect x="34" y="70" width="60" height="6" rx="3" fill="#e2e8f0"/>` +
      `<rect x="34" y="84" width="48" height="6" rx="3" fill="#e2e8f0"/>` +
      `<rect x="34" y="134" width="38" height="16" rx="8" fill="#dbeafe"/>` +
      `<rect x="118" y="24" width="84" height="152" rx="10" fill="#ffffff" stroke="#c7d2fe" stroke-width="1.5"/>` +
      `<rect x="130" y="40" width="52" height="8" rx="4" fill="#a78bfa"/>` +
      `<rect x="130" y="58" width="60" height="6" rx="3" fill="#e2e8f0"/>` +
      `<rect x="130" y="72" width="54" height="6" rx="3" fill="#e2e8f0"/>` +
      `<rect x="130" y="86" width="40" height="6" rx="3" fill="#e2e8f0"/>` +
      `<rect x="130" y="126" width="14" height="34" rx="3" fill="#c4b5fd"/>` +
      `<rect x="150" y="114" width="14" height="46" rx="3" fill="#818cf8"/>` +
      `<rect x="170" y="134" width="14" height="26" rx="3" fill="#93c5fd"/>` +
      `<rect x="214" y="36" width="84" height="128" rx="10" fill="#ffffff" stroke="#d8e0ec" stroke-width="1.5"/>` +
      `<rect x="226" y="52" width="44" height="8" rx="4" fill="#6ee7b7"/>` +
      `<rect x="226" y="70" width="60" height="6" rx="3" fill="#e2e8f0"/>` +
      `<rect x="226" y="84" width="50" height="6" rx="3" fill="#e2e8f0"/>` +
      `<circle cx="234" cy="142" r="8" fill="#bbf7d0"/>` +
      `<rect x="248" y="138" width="36" height="8" rx="4" fill="#b7e7d8"/>` +
      `</svg>`,
  );

function AgentGlyph({ name }) {
  switch (name) {
    case "spark":
      return (
        <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
          <path d="M8 1.5C8.5 5.8 10.2 7.5 14.5 8C10.2 8.5 8.5 10.2 8 14.5C7.5 10.2 5.8 8.5 1.5 8C5.8 7.5 7.5 5.8 8 1.5Z" />
        </svg>
      );
    case "pen":
      return (
        <svg
          width="14"
          height="14"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.45"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <path d="M11.5 2.5L13.5 4.5L5.5 12.5L2.5 13.5L3.5 10.5Z" />
        </svg>
      );
    case "code":
      return (
        <svg
          width="14"
          height="14"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.45"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <path d="M5.5 4.5L2 8L5.5 11.5" />
          <path d="M10.5 4.5L14 8L10.5 11.5" />
        </svg>
      );
    case "image":
      return (
        <svg
          width="14"
          height="14"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.45"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <rect x="2" y="2.5" width="12" height="11" rx="2" />
          <path d="M2.6 11.4L6 8L9 11L11 9L13.4 11.4" />
          <circle cx="10.5" cy="5.6" r="1" fill="currentColor" stroke="none" />
        </svg>
      );
    case "table":
      return (
        <svg
          width="14"
          height="14"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.45"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <rect x="2" y="2.5" width="12" height="11" rx="2" />
          <path d="M2 6.5H14" />
          <path d="M6.5 6.5V13.5" />
        </svg>
      );
    case "comment":
      return (
        <svg
          width="14"
          height="14"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.45"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <path d="M3 3.2H13L13.8 4V10.2L13 11H6.5L3.5 13.5V11L2.2 10.2V4Z" />
        </svg>
      );
    default:
      return null;
  }
}

export default function cell(props) {
  const agents = (props.agents ?? []).map((a) => ({
    id: a.id,
    name: a.name,
    color: a.color,
    tint: a.tint,
    cost: a.cost,
    avatar: a.icon ? <AgentGlyph name={a.icon} /> : a.monogram,
  }));

  const blocks = (props.blocks ?? []).map((b) => ({
    id: b.id,
    kind: b.kind,
    text: b.text,
    width: b.width,
    ratio: b.ratio,
    float: b.float,
    loading: b.loading,
    src: b.src === "preset:diagram" ? DIAGRAM_SVG : b.src,
    alt: b.alt,
    addRow: b.addRow,
    rows: b.rows ? b.rows.map((row) => row.cells) : undefined,
  }));

  return (
    <div style={{ width: props.width ?? 680 }}>
      <AgentCursors
        title={props.title}
        agents={agents}
        blocks={blocks}
        suggestions={props.suggestions ?? []}
        comments={props.comments ?? []}
        cursors={props.cursors ?? {}}
        following={props.following}
        height={props.height}
        tabs={props.tabs}
        tab={props.tab}
        onAccept={noop}
        onReject={noop}
        onAcceptAll={props.can_accept_all ? noop : undefined}
        onResolveComment={props.can_comment_actions ? noop : undefined}
        onReply={props.can_comment_actions ? noop : undefined}
        onFollowingChange={noop}
        onTabChange={props.tabs ? noop : undefined}
      />
    </div>
  );
}
