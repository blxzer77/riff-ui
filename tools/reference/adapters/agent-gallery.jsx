import { AgentGallery } from "@riff/component";

export const freezeCss = `
  .ui-ag, .ui-ag * {
    animation: none !important;
    transition: none !important;
  }
  .ui-ag__head h2 {
    font-family: inherit;
    color: inherit;
  }
`;

export default function render() {
  return (
    <div style={{ width: 1080 }}>
      <AgentGallery />
    </div>
  );
}
