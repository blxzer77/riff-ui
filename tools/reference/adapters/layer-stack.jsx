import { LayerStack } from "@riff/component";

export default function render(props) {
  return (
    <div style={{ width: props.width ?? 600 }}>
      <LayerStack
        defaultIndex={props.defaultIndex ?? 0}
        interval={props.interval ?? 999999}
      />
    </div>
  );
}
