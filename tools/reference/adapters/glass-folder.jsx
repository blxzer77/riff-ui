import { GlassFolder } from "@riff/component";

export default function cell(props) {
  const width = props.width ?? 360;
  return (
    <div style={{ width }}>
      <GlassFolder label={props.label} />
    </div>
  );
}
