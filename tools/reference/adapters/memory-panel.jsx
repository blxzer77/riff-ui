import { MemoryPanel } from "@riff/component";

export const freezeCss = `
  .ui-mp, .ui-mp *, .ui-mp *::before, .ui-mp *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-mp :is(h2, h3, h4) {
    margin: 0;
    font: inherit;
    color: inherit;
  }
`;

const noop = () => {};

export default function cell(props) {
  return (
    <div style={{ width: props.width ?? 380 }}>
      <MemoryPanel
        title={props.title}
        memories={props.memories ?? []}
        categories={props.categories}
        enabled={props.enabled}
        defaultEnabled={props.default_enabled}
        maxHeight={props.max_height}
        addedSource={props.added_source}
        action={
          props.action_label
            ? { label: props.action_label, onClick: noop }
            : undefined
        }
        onEnabledChange={noop}
      />
    </div>
  );
}
