import { IntegrationGrid } from "@riff/component";

export default function render(props) {
  const columns = props.columns ?? 9;
  const defaultWidth = columns === 5 ? 440 : columns === 7 ? 600 : 760;
  return (
    <div style={{ width: props.width ?? defaultWidth }}>
      <IntegrationGrid columns={columns} />
    </div>
  );
}
