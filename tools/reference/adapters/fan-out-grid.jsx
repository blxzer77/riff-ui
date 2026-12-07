import { FanOutGrid } from "@riff/component";

export const freezeCss = `
  .ui-fog, .ui-fog *, .ui-fog *::before, .ui-fog *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-fog h2 {
    font: inherit;
    color: inherit;
    margin: 0;
  }
`;

export default function render(props) {
  const width = props.width ?? 640;
  return (
    <div style={{ width }}>
      <FanOutGrid
        tasks={props.tasks ?? []}
        job={props.job}
        workers={props.workers}
        now={props.now ?? 0}
        title={props.title}
        onRetry={props.retry ? () => {} : undefined}
      />
    </div>
  );
}
