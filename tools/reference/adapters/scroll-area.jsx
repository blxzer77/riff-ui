import { ScrollArea } from "@riff/component";

export default function cell(props) {
  const frameStyle = {
    width: props.width ?? 260,
    border: "1px solid var(--riff-border)",
    borderRadius: "var(--riff-radius-lg, 10px)",
    background: "var(--riff-surface)",
    overflow: "hidden",
    boxSizing: "border-box",
  };

  if (props.chips) {
    return (
      <div style={frameStyle}>
        <ScrollArea orientation={props.orientation ?? "horizontal"} type={props.type ?? "always"} fade={props.fade}>
          <div style={{ display: "flex", gap: 6, padding: "12px 12px 16px" }}>
            {props.chips.map((c, i) => (
              <span
                key={i}
                style={{
                  flex: "none",
                  padding: "4px 10px",
                  borderRadius: 6,
                  background: "var(--riff-subtle)",
                  color: "var(--riff-ink)",
                  fontSize: "12.5px",
                  lineHeight: "18px",
                  whiteSpace: "nowrap",
                }}
              >
                {c}
              </span>
            ))}
          </div>
        </ScrollArea>
      </div>
    );
  }

  return (
    <div style={frameStyle}>
      <ScrollArea
        orientation={props.orientation ?? "vertical"}
        type={props.type ?? "hover"}
        fade={props.fade}
        style={{ height: props.height ?? 148 }}
      >
        <div style={{ display: "flex", flexDirection: "column", padding: "6px 0" }}>
          {(props.items ?? []).map((item, i) => (
            <div
              key={i}
              style={{
                padding: "6px 14px",
                fontSize: "13px",
                lineHeight: "20px",
                color: "var(--riff-ink)",
                whiteSpace: "nowrap",
              }}
            >
              {item}
            </div>
          ))}
        </div>
      </ScrollArea>
    </div>
  );
}
