import { AppShellFlat } from "@riff/component";
import { Icon } from "@riff/gallery";

const DEMO_SOURCES = [
  { id: "geo", title: "GEO: Generative Engine Optimization", source: "arxiv.org", mark: "A" },
  { id: "tokens", title: "Design tokens – naming guide", source: "notion.so", mark: "N" },
  { id: "q3", title: "Q3 launch checklist", source: "linear.app", mark: "L" },
  { id: "budget", title: "Q3 launch budget", source: "sheets.google.com", mark: "S" },
];

export default function cell(props) {
  const width = props.width ?? 1180;
  const height = props.height ?? 740;
  const active = props.active ?? "New chat";
  return (
    <div style={{ width, height, overflow: "hidden" }}>
      <AppShellFlat
        layout="flat"
        active={active}
        workspace={props.workspace ?? "Acme"}
        defaultPanelOpen={props.defaultPanelOpen ?? true}
        sideCards={props.sideCards ?? true}
        header={{
          title: <span>{active}</span>,
          actions: (
            <>
              <button className="ui-as-icon-btn" type="button" aria-label="Share">
                <Icon name="share" size={16} />
              </button>
              <button className="ui-as-icon-btn" type="button" aria-label="More">
                <Icon name="ellipsis" size={16} />
              </button>
            </>
          ),
        }}
        workArea={{ newTab: { sources: DEMO_SOURCES } }}
      >
        <div className="ui-as-center">
          <div style={{ textAlign: "center", maxWidth: 430 }}>
            <div style={{ fontSize: 15, fontWeight: 500, color: "var(--strong)" }}>
              Your page goes here
            </div>
            <div style={{ marginTop: 6, fontSize: 13, color: "var(--muted)" }}>
              The flat shell brings both sidebars and the scroll container – put any screen inside.
            </div>
          </div>
        </div>
      </AppShellFlat>
    </div>
  );
}
