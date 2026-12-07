import { AgentLedger } from "@riff/component";

export const freezeCss = `
  .ui-ldg, .ui-ldg *, .ui-ldg *::before, .ui-ldg *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-ldg h2 {
    font: inherit;
    color: inherit;
    margin: 0;
  }
  /* Headless Chrome reports @media (hover: none), which forces Undo always visible.
     Restore desktop hover-capable resting appearance for side-by-side comparison. */
  .ui-ldg .ui-ldg__act {
    opacity: 0;
  }
  .ui-ldg .ui-ldg__time[data-hide] {
    opacity: 1;
  }
  .ui-ldg .ui-ldg__row:is(:hover, :focus-within, [data-preview]) .ui-ldg__act {
    opacity: 1;
  }
  .ui-ldg .ui-ldg__row:is(:hover, :focus-within, [data-preview]) .ui-ldg__time[data-hide] {
    opacity: 0;
  }
`;

const GITHUB_PATH =
  "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";

const VERCEL_PATH = "M12 1.608L24 22.392H0Z";

const STRIPE_S_PATH =
  "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

const NOTION_PATH =
  "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

const HUBSPOT_PATH =
  "M18.164 7.93V5.084a2.198 2.198 0 001.267-1.978v-.067A2.2 2.2 0 0017.238.845h-.067a2.2 2.2 0 00-2.193 2.193v.067a2.196 2.196 0 001.252 1.973l.013.006v2.852a6.22 6.22 0 00-2.969 1.31l.012-.01-7.828-6.095A2.497 2.497 0 104.3 4.656l-.012.006 7.697 5.991a6.176 6.176 0 00-1.038 3.446c0 1.343.425 2.588 1.147 3.607l-.013-.02-2.342 2.343a1.968 1.968 0 00-.58-.095h-.002a2.033 2.033 0 102.033 2.033 1.978 1.978 0 00-.1-.595l.005.014 2.317-2.317a6.247 6.247 0 104.782-11.134l-.036-.005zm-.964 9.378a3.206 3.206 0 113.215-3.207v.002a3.206 3.206 0 01-3.207 3.207z";

const SLACK_PATHS = [
  ["M5.24 13.13H18.38A5.24 5.24 0 0 1 23.62 18.37A5.24 5.24 0 0 1 18.38 23.61H5.24A5.24 5.24 0 0 1 0 18.37A5.24 5.24 0 0 1 5.24 13.13Z", "#36C5F0"],
  ["M18.37 0A5.24 5.24 0 0 1 23.61 5.24V10.48H18.37A5.24 5.24 0 0 1 13.13 5.24A5.24 5.24 0 0 1 18.37 0Z", "#36C5F0"],
  ["M31.50 0A5.24 5.24 0 0 1 36.74 5.24V18.38A5.24 5.24 0 0 1 31.50 23.62A5.24 5.24 0 0 1 26.26 18.38V5.24A5.24 5.24 0 0 1 31.50 0Z", "#2EB67D"],
  ["M44.64 13.13A5.24 5.24 0 0 1 49.88 18.37A5.24 5.24 0 0 1 44.64 23.61H39.40V18.37A5.24 5.24 0 0 1 44.64 13.13Z", "#2EB67D"],
  ["M31.50 26.26H44.64A5.24 5.24 0 0 1 49.88 31.50A5.24 5.24 0 0 1 44.64 36.74H31.50A5.24 5.24 0 0 1 26.26 31.50A5.24 5.24 0 0 1 31.50 26.26Z", "#ECB22E"],
  ["M26.26 39.40H31.50A5.24 5.24 0 0 1 36.74 44.64A5.24 5.24 0 0 1 31.50 49.88A5.24 5.24 0 0 1 26.26 44.64V39.40Z", "#ECB22E"],
  ["M18.37 26.26A5.24 5.24 0 0 1 23.61 31.50V44.64A5.24 5.24 0 0 1 18.37 49.88A5.24 5.24 0 0 1 13.13 44.64V31.50A5.24 5.24 0 0 1 18.37 26.26Z", "#E01E5A"],
  ["M5.24 26.26H10.48V31.50A5.24 5.24 0 0 1 5.24 36.74A5.24 5.24 0 0 1 0 31.50A5.24 5.24 0 0 1 5.24 26.26Z", "#E01E5A"],
];

function systemIcon(kind) {
  if (kind === "github") {
    return (
      <svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor" aria-hidden="true">
        <path d={GITHUB_PATH} />
      </svg>
    );
  }
  if (kind === "vercel") {
    return (
      <svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor" aria-hidden="true">
        <path d={VERCEL_PATH} />
      </svg>
    );
  }
  if (kind === "stripe") {
    return (
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" aria-hidden="true">
        <rect width="24" height="24" rx="6" fill="#635BFF" />
        <g transform="translate(5.28 5.28) scale(0.56)">
          <path d={STRIPE_S_PATH} fill="#FFFFFF" />
        </g>
      </svg>
    );
  }
  if (kind === "notion") {
    return (
      <svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor" aria-hidden="true">
        <path d={NOTION_PATH} />
      </svg>
    );
  }
  if (kind === "hubspot") {
    return (
      <svg viewBox="0 0 24 24" width="16" height="16" fill="#FF7A59" aria-hidden="true">
        <path d={HUBSPOT_PATH} />
      </svg>
    );
  }
  if (kind === "slack") {
    return (
      <svg viewBox="0 0 49.883 49.877" width="16" height="16" fill="none" aria-hidden="true">
        {SLACK_PATHS.map(([d, fill], i) => (
          <path key={i} d={d} fill={fill} />
        ))}
      </svg>
    );
  }
  return undefined;
}

export default function render(props) {
  const width = props.width ?? 640;
  const entries = (props.entries ?? []).map((e) => ({
    ...e,
    icon: e.icon ? systemIcon(e.icon) : undefined,
  }));
  return (
    <div style={{ width }}>
      <AgentLedger
        entries={entries}
        agent={props.agent}
        now={props.now}
        undone={props.undone}
        defaultUndone={props.defaultUndone}
        pointAt={props.pointAt}
        title={props.title}
      />
    </div>
  );
}
