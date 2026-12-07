import { EmptyState } from "@riff/component";
import { Icon } from "@riff/gallery";

function ActionBtn({ label, variant = "secondary", icon }) {
  const isPrimary = variant === "primary";
  const style = {
    height: 32,
    padding: "0 12px",
    borderRadius: "calc(var(--riff-radius, 7px) - 2px)",
    border: isPrimary ? "1px solid transparent" : "1px solid var(--riff-border)",
    background: isPrimary ? "var(--riff-primary)" : "var(--riff-surface)",
    color: isPrimary ? "var(--riff-on-primary)" : "var(--riff-ink)",
    fontFamily: "var(--riff-font)",
    fontSize: "13px",
    lineHeight: "18px",
    fontWeight: 500,
    letterSpacing: "-0.01em",
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    gap: 6,
    boxSizing: "border-box",
  };
  return (
    <button type="button" style={style}>
      {icon && <Icon name={icon} size={16} />}
      <span>{label}</span>
    </button>
  );
}

export default function cell(props) {
  let iconProp = undefined;
  if (props.icon === "none") {
    iconProp = null;
  } else if (props.icon) {
    iconProp = <Icon name={props.icon} size={20} />;
  }

  let actionNode = undefined;
  if (props.actions) {
    actionNode = props.actions.map((a, i) => (
      <ActionBtn key={i} label={a.label} variant={a.variant ?? "secondary"} icon={a.icon} />
    ));
  } else if (props.action) {
    actionNode = <ActionBtn label={props.action} variant="secondary" icon={props.actionIcon} />;
  }

  const inner = (
    <EmptyState
      title={props.title}
      text={props.text}
      icon={iconProp}
      action={actionNode}
      bare={props.bare}
      tall={props.tall}
      style={props.width && !props.height ? { width: props.width } : undefined}
    />
  );

  if (props.height) {
    return <div style={{ width: props.width ?? 380, height: props.height }}>{inner}</div>;
  }
  return inner;
}
