import { ChangeSummary } from "@riff/component";

export const freezeCss = `
  .ui-cs, .ui-cs * {
    animation: none !important;
    transition: none !important;
  }
`;

const CHANGES = [
  { label: "Active users", change: "Up 6.1% to 18.2K", tone: "good" },
  { label: "Churn", change: "Down to 2.1% from 2.6%", tone: "good", direction: "down" },
  { label: "Support tickets", change: "Up 14% to 312", tone: "bad", direction: "up" },
  { label: "Uptime", change: "Steady at 99.98%", tone: "neutral" },
];

export default function render(props) {
  return (
    <div style={{ width: props.width ?? 480 }}>
      <ChangeSummary
        title={props.title ?? "What's changed"}
        period={props.period}
        changes={CHANGES}
      />
    </div>
  );
}
