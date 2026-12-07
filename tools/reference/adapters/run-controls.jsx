import { RunControls } from "@riff/component";

export const freezeCss = `
  .ui-rcl, .ui-rcl *, .ui-rcl *::before, .ui-rcl *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-rcl :is(h2, h3, h4) {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

const noop = () => {};

export default function cell(props) {
  return (
    <div style={{ width: props.width ?? 520 }}>
      <RunControls
        agent={props.agent}
        prompt={props.prompt}
        answer={props.answer ?? ""}
        status={props.status ?? "idle"}
        steers={props.steers ?? []}
        queue={props.queue ?? []}
        mode={props.mode ?? "act"}
        permission={props.permission ?? "ask"}
        context={props.context}
        took={props.took}
        placeholder={props.placeholder}
        onSend={noop}
        onSteer={noop}
        onQueue={noop}
        onUnqueue={noop}
        onStop={noop}
        onResume={noop}
        onRetry={noop}
        onDismiss={noop}
        onModeChange={noop}
        onPermissionChange={noop}
      />
    </div>
  );
}
