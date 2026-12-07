import { NotificationStack } from "@riff/component";

export default function cell(props) {
  const notices = (props.notices ?? []).map((n) => ({
    ...n,
    action: n.action
      ? {
          ...n.action,
          onClick: (e) => e?.preventDefault?.(),
        }
      : undefined,
  }));
  return (
    <div style={{ width: props.width ?? 360 }}>
      <NotificationStack notices={notices} />
    </div>
  );
}
