import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@riff/component";

function PaneBody({ label, sub }) {
  return (
    <div
      style={{
        height: "100%",
        padding: "12px 14px",
        display: "flex",
        flexDirection: "column",
        gap: 2,
        fontSize: "13px",
        lineHeight: "20px",
        color: "var(--riff-ink)",
        boxSizing: "border-box",
      }}
    >
      <span style={{ fontWeight: 500 }}>{label}</span>
      {sub && <span style={{ fontSize: "12px", color: "var(--riff-muted)" }}>{sub}</span>}
    </div>
  );
}

export default function cell(props) {
  const frameStyle = {
    width: props.width ?? 400,
    height: props.height ?? 160,
    border: "1px solid var(--riff-border)",
    borderRadius: "var(--riff-radius-lg, 10px)",
    background: "var(--riff-surface)",
    overflow: "hidden",
    boxSizing: "border-box",
  };

  if (props.nested) {
    return (
      <div style={frameStyle}>
        <ResizablePanelGroup direction="horizontal">
          <ResizablePanel defaultSize={32}>
            <PaneBody label="Runs" sub="32%" />
          </ResizablePanel>
          <ResizableHandle withHandle />
          <ResizablePanel defaultSize={68}>
            <ResizablePanelGroup direction="vertical">
              <ResizablePanel defaultSize={60}>
                <PaneBody label="Output" sub="60%" />
              </ResizablePanel>
              <ResizableHandle />
              <ResizablePanel defaultSize={40}>
                <PaneBody label="Trace" sub="40%" />
              </ResizablePanel>
            </ResizablePanelGroup>
          </ResizablePanel>
        </ResizablePanelGroup>
      </div>
    );
  }

  const panels = props.panels ?? [];
  return (
    <div style={frameStyle}>
      <ResizablePanelGroup direction={props.direction ?? "horizontal"}>
        {panels.flatMap((p, i) => {
          const nodes = [];
          if (i > 0) nodes.push(<ResizableHandle key={`h-${i}`} withHandle={props.withHandle} />);
          nodes.push(
            <ResizablePanel key={`p-${i}`} defaultSize={p.defaultSize}>
              <PaneBody label={p.label} sub={`${p.defaultSize}%`} />
            </ResizablePanel>,
          );
          return nodes;
        })}
      </ResizablePanelGroup>
    </div>
  );
}
