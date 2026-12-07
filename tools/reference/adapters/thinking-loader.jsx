// Maps a stories/thinking-loader.json cell to riff-uiux's <ThinkingLoader>.

import { ThinkingLoader } from "@riff/component";

export const freezeCss = `
  .ui-tl__spinner line {
    animation-play-state: paused !important;
  }
  .ui-tl__spinner line:nth-child(1) { animation-delay: calc(-800ms - @@FREEZE_MS@@ms) !important; }
  .ui-tl__spinner line:nth-child(2) { animation-delay: calc(-700ms - @@FREEZE_MS@@ms) !important; }
  .ui-tl__spinner line:nth-child(3) { animation-delay: calc(-600ms - @@FREEZE_MS@@ms) !important; }
  .ui-tl__spinner line:nth-child(4) { animation-delay: calc(-500ms - @@FREEZE_MS@@ms) !important; }
  .ui-tl__spinner line:nth-child(5) { animation-delay: calc(-400ms - @@FREEZE_MS@@ms) !important; }
  .ui-tl__spinner line:nth-child(6) { animation-delay: calc(-300ms - @@FREEZE_MS@@ms) !important; }
  .ui-tl__spinner line:nth-child(7) { animation-delay: calc(-200ms - @@FREEZE_MS@@ms) !important; }
  .ui-tl__spinner line:nth-child(8) { animation-delay: calc(-100ms - @@FREEZE_MS@@ms) !important; }
  .ui-tl__shine::after {
    animation-play-state: paused !important;
    animation-delay: calc(0ms - @@FREEZE_MS@@ms) !important;
  }
  .ui-tl[data-done] .ui-tl__check path {
    animation: none !important;
    stroke-dashoffset: 0 !important;
  }
  .ui-tl__text { transition: none !important; }
`;

export default function cell(props) {
  return <ThinkingLoader {...props} />;
}
