import { AgentTree } from "@riff/component";

export const freezeCss = `
  .ui-agt,
  .ui-agt *,
  .ui-agt *::before,
  .ui-agt *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-agt__links [data-fresh] .ui-agt__link {
    stroke-dashoffset: 0 !important;
    stroke-dasharray: none !important;
  }
  .ui-agt h2 {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

export default function render(props) {
  const width = props.width ?? 760;
  return (
    <div style={{ width }}>
      <AgentTree
        root={props.root}
        beside={props.beside}
        title={props.title}
        now={props.now}
        defaultCollapsed={props.defaultCollapsed}
      />
    </div>
  );
}
