import { AppShellInset } from "@riff/component";

const DEMO_ARTIFACTS = {
  "q3-launch-checklist.md": {
    updated: "Updated 2h ago",
    doc: {
      title: "Q3 launch checklist",
      paragraphs: [
        "Everything that has to be true before the launch on Sep 30. Tick it off as it lands.",
      ],
      bullets: [
        "[x] Pricing page copy final",
        "[x] Changelog drafted",
        "[ ] Onboarding emails scheduled",
        "[ ] Support macros updated",
        "[ ] Launch post reviewed",
      ],
    },
  },
  "q3-launch-budget.csv": {
    updated: "Updated yesterday",
    table: [
      ["Channel", "Weekly", "Weeks", "Total"],
      ["Search", "1,200", "6", "=B2*C2"],
      ["Social", "800", "6", "=B3*C3"],
      ["Newsletter", "300", "4", "=B4*C4"],
      ["Events", "2,500", "1", "=B5*C5"],
      ["Total", "=SUM(B2:B5)", "", "=SUM(D2:D5)"],
    ],
    sheet: {
      styles: {
        "5:0": { bold: true },
        "1:3": { format: "currency" },
        "2:3": { format: "currency" },
        "3:3": { format: "currency" },
        "4:3": { format: "currency" },
        "5:3": { format: "currency", bold: true },
      },
    },
  },
  "design-tokens-naming.md": {
    updated: "Updated Mon",
    doc: {
      title: "Design tokens – naming guide",
      paragraphs: [
        "Tokens are named for what they do, not for how they look: color-text-muted, not gray-500. A name reads from the general to the specific.",
      ],
      bullets: [
        "Category first: color, space, radius, shadow",
        "Then the role: text, surface, line",
        "State last: hover, pressed, disabled",
      ],
    },
  },
};

const DEMO_SOURCES = [
  { id: "geo", title: "GEO: Generative Engine Optimization", source: "arxiv.org", mark: "A" },
  {
    id: "tokens",
    title: "Design tokens – naming guide",
    source: "notion.so",
    mark: "N",
    artifact: "design-tokens-naming.md",
  },
  {
    id: "q3",
    title: "Q3 launch checklist",
    source: "linear.app",
    mark: "L",
    artifact: "q3-launch-checklist.md",
  },
  {
    id: "budget",
    title: "Q3 launch budget",
    source: "sheets.google.com",
    mark: "S",
    artifact: "q3-launch-budget.csv",
  },
];

export default function cell(props) {
  const width = props.width ?? 1180;
  const height = props.height ?? 740;
  const workArea =
    props.workArea === "budget"
      ? {
          artifacts: DEMO_ARTIFACTS,
          tabs: [{ artifact: "q3-launch-budget.csv", from: "sheets.google.com" }],
          newTab: { sources: DEMO_SOURCES },
        }
      : {
          artifacts: DEMO_ARTIFACTS,
          newTab: { sources: DEMO_SOURCES },
        };

  return (
    <div style={{ width, height, overflow: "hidden" }}>
      <AppShellInset
        layout="inset"
        active={props.active ?? "New chat"}
        workspace={props.workspace ?? "Acme"}
        defaultPanelOpen={props.defaultPanelOpen ?? true}
        sideCards={props.sideCards ?? true}
        workArea={workArea}
      >
        <div className="ui-as-center">
          <div style={{ textAlign: "center", maxWidth: 430 }}>
            <div style={{ fontSize: 15, fontWeight: 500, color: "var(--strong)" }}>
              Your page goes here
            </div>
            <div style={{ marginTop: 6, fontSize: 13, color: "var(--muted)" }}>
              The shell brings both sidebars and the scroll container – put any screen inside.
            </div>
          </div>
        </div>
      </AppShellInset>
    </div>
  );
}
