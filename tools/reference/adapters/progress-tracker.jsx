import { ProgressTracker } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-progress,
  .ui-progress *,
  .ui-progress *::before,
  .ui-progress *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-progress__shine { display: none !important; }
`;

export default function cell(props) {
  const steps = (props.steps ?? []).map((s) => ({
    id: s.id,
    label: s.label,
    done: s.done,
    icon: s.icon ? <Icon name={s.icon} size={18} /> : undefined,
  }));
  return (
    <div style={{ width: props.width ?? 340 }}>
      <ProgressTracker title={props.title} steps={steps} />
    </div>
  );
}
