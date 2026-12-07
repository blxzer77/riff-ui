import { ApprovalCard } from "@riff/component";

// Pin Date.now so resolved timestamps deterministically render "just now".
const FIXED_NOW = 1_760_000_000_000;
Date.now = () => FIXED_NOW;

export const freezeCss = `
  .ui-ap, .ui-ap *, .ui-ap *::before, .ui-ap *::after {
    animation: none !important;
    transition: none !important;
  }
  :where(.ui-ap) h2,
  :where(.ui-ap) h3,
  :where(.ui-ap) p,
  :where(.ui-ap) dl,
  :where(.ui-ap) dd {
    margin: 0;
  }
  :where(.ui-ap) h2 {
    font: inherit;
    color: inherit;
  }
`;

const ICON_PATHS = {
  mail: "M4 6H20A2 2 0 0 1 22 8V16A2 2 0 0 1 20 18H4A2 2 0 0 1 2 16V8A2 2 0 0 1 4 6ZM22 7L13.03 12.7A1.94 1.94 0 0 1 10.97 12.7L2 7",
  trash: "M3 6H21M8 6V4A2 2 0 0 1 10 2H14A2 2 0 0 1 16 4V6M19 6V20A2 2 0 0 1 17 22H7A2 2 0 0 1 5 20V6M10 11V17M14 11V17",
  rocket: "M4.5 16.5C3 17.76 2.5 21.5 2.5 21.5C2.5 21.5 6.24 21 7.5 19.5C8.21 18.66 8.2 17.37 7.41 16.59C6.63 15.8 5.34 15.79 4.5 16.5ZM12 15L9 12A22 22 0 0 1 11 8.05A12.88 12.88 0 0 1 22 2C22 4.72 21.22 9.5 16 13A22.18 22.18 0 0 1 12 15ZM9 12H4C4 12 4.55 8.97 6 8C7.62 6.92 11 8 11 8M12 15V20C12 20 15.03 19.45 16 18C17.08 16.38 16 13 16 13",
  terminal: "M4 17L10 11L4 5M12 19H20",
  database: "M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5ZM3 5V19A9 3 0 0 0 21 19V5M3 12A9 3 0 0 0 21 12",
  "credit-card": "M4 5H20A2 2 0 0 1 22 7V17A2 2 0 0 1 20 19H4A2 2 0 0 1 2 17V7A2 2 0 0 1 4 5ZM2 10H22",
};

function renderIcon(kind) {
  const d = kind ? ICON_PATHS[kind] : undefined;
  if (!d) return undefined;
  return (
    <svg
      viewBox="0 0 24 24"
      width="16"
      height="16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={d} />
    </svg>
  );
}

const noop = () => {};

export default function render(props) {
  const width = props.width ?? 480;
  return (
    <div style={{ width }}>
      <ApprovalCard
        title={props.title}
        description={props.description}
        risk={props.risk}
        icon={renderIcon(props.icon)}
        details={props.details}
        preview={props.preview}
        defaultStatus={props.defaultStatus}
        expiresIn={props.expiresIn}
        allowAlways={props.allowAlways}
        alwaysLabel={props.alwaysLabel}
        approveLabel={props.approveLabel}
        denyLabel={props.denyLabel}
        editLabel={props.editLabel}
        shortcuts={props.shortcuts}
        label={props.label}
        actions={props.actions}
        onApprove={noop}
        onDeny={noop}
        onEdit={props.canEdit ? noop : undefined}
      />
    </div>
  );
}
