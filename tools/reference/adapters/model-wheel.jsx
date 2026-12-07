import { ModelWheel, defaultModels } from "@riff/component";

export const freezeCss = `
  .ui-mw, .ui-mw *, .ui-mw *::before, .ui-mw *::after {
    animation: none !important;
    transition: none !important;
  }
`;

const byName = new Map(defaultModels.map((m) => [m.name, m]));

export default function render(props) {
  const width = props.width ?? 340;
  const models = Array.isArray(props.models)
    ? props.models.map((name) => byName.get(name)).filter(Boolean)
    : undefined;

  return (
    <div style={{ width }}>
      <ModelWheel models={models} hold={600000} label={props.label} />
    </div>
  );
}
