import { AppDirectory } from "@riff/component";

export const freezeCss = `
  .ui-ad, .ui-ad * {
    animation: none !important;
    transition: none !important;
  }
  .ui-ad__title {
    font-family: inherit;
    color: inherit;
  }
`;

export default function render() {
  return (
    <div style={{ width: 1040 }}>
      <AppDirectory />
    </div>
  );
}
