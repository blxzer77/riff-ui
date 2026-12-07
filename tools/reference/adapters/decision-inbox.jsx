import { DecisionInbox } from "@riff/component";

export const freezeCss = `
  .ui-di, .ui-di * {
    animation: none !important;
    transition: none !important;
  }
`;

const QUEUE = [
  {
    id: "renewal",
    title: "Renew Figma for the design team?",
    detail: "12 seats · $1,800 per year · renews in 5 days",
    primary: "Renew",
    secondary: "Change seats",
  },
  {
    id: "export",
    title: "Share Q3 usage report with external auditors?",
    detail: "Read-only CSV snapshot · expires in 14 days",
    primary: "Approve",
    secondary: "Review scope",
    collapsed: true,
  },
  {
    id: "deploy",
    title: "Promote billing worker v2.14 to production?",
    primary: "Promote",
    secondary: "Hold",
    collapsed: true,
  },
];

export default function render(props) {
  const decisions = props.variant === "empty" ? [] : QUEUE;
  return (
    <div style={{ width: 440 }}>
      <DecisionInbox decisions={decisions} />
    </div>
  );
}
