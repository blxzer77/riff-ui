// Maps a stories/rating.json cell to riff-uiux's <Rating>.

import { Rating } from "@riff/component";

export const freezeCss = `
  .ui-rtg *, .ui-rtg *::before, .ui-rtg *::after {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell(props) {
  return <Rating {...props} />;
}
