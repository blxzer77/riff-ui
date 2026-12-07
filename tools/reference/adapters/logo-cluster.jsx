import { LogoCluster } from "@riff/component";

export const freezeCss = `
  .ui-lc, .ui-lc * {
    animation: none !important;
    transition: none !important;
  }
  .ui-lc-mid {
    opacity: 1 !important;
    scale: 1 !important;
  }
  .ui-lc-bubble {
    opacity: 1 !important;
    scale: 1 !important;
    translate: calc(var(--ui-lc-u) * var(--x)) calc(var(--ui-lc-u) * var(--y)) !important;
  }
`;

export default function render(props) {
  return (
    <div style={{ width: props.width ?? 320 }}>
      <LogoCluster label={props.label} />
    </div>
  );
}
