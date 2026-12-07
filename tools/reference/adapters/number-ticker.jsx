import { NumberTicker } from "@riff/component";

// Force reduced-motion in the static reference capture so digits settle
// immediately at their final value without mid-roll blur/offset races.
const realMatchMedia = window.matchMedia.bind(window);
window.matchMedia = (q) => {
  if (String(q).includes("prefers-reduced-motion")) {
    return {
      matches: true,
      media: q,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
    };
  }
  return realMatchMedia(q);
};

export const freezeCss = `
  .ui-nt, .ui-nt * {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell(props) {
  const value = props.value === null ? Number.NaN : props.value;
  let format;
  if (props.kind === "currency") {
    format = {
      style: "currency",
      currency: "USD",
      minimumFractionDigits: props.decimals ?? 2,
      maximumFractionDigits: props.decimals ?? 2,
    };
  } else if (props.kind === "percent") {
    format = {
      style: "percent",
      minimumFractionDigits: props.decimals ?? 1,
      maximumFractionDigits: props.decimals ?? 1,
    };
  }

  return (
    <div
      style={{
        fontFamily: 'var(--riff-font, "Inter", sans-serif)',
        fontSize: 28,
        fontWeight: 600,
        color: "var(--riff-ink)",
      }}
    >
      <NumberTicker value={value} locale="en-US" format={format} duration={1} />
    </div>
  );
}
