import { AutonomyDial } from "@riff/component";

export const freezeCss = `
  .ui-adl, .ui-adl * {
    animation: none !important;
    transition: none !important;
  }
  h3, h4 {
    margin: 0;
    font: inherit;
  }
`;

function NotionIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true">
      <path fill="currentColor" d="M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z" />
    </svg>
  );
}

function HubSpotIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true">
      <path fill="#ff7a59" d="M18.164 7.93V5.084a2.198 2.198 0 001.267-1.978v-.067A2.2 2.2 0 0017.238.845h-.067a2.2 2.2 0 00-2.193 2.193v.067a2.196 2.196 0 001.252 1.973l.013.006v2.852a6.22 6.22 0 00-2.969 1.31l.012-.01-7.828-6.095A2.497 2.497 0 104.3 4.656l-.012.006 7.697 5.991a6.176 6.176 0 00-1.038 3.446c0 1.343.425 2.588 1.147 3.607l-.013-.02-2.342 2.343a1.968 1.968 0 00-.58-.095h-.002a2.033 2.033 0 102.033 2.033 1.978 1.978 0 00-.1-.595l.005.014 2.317-2.317a6.247 6.247 0 104.782-11.134l-.036-.005zm-.964 9.378a3.206 3.206 0 113.215-3.207v.002a3.206 3.206 0 01-3.207 3.207z" />
    </svg>
  );
}

function GmailIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true">
      <path fill="#4285f4" d="M1.636 20.182h3.818V10.91L0 6.818v11.727c0 .903.733 1.637 1.636 1.637Z" />
      <path fill="#34a853" d="M18.545 20.182h3.819c.903 0 1.636-.734 1.636-1.637V6.818L18.545 10.91Z" />
      <path fill="#fbbc04" d="M18.545 4.364v6.545L24 6.818V4.636c0-2.023-2.31-3.177-3.927-1.963Z" />
      <path fill="#ea4335" d="M5.455 10.91V4.363L12 9.273l6.545-4.91v6.546L12 15.818Z" />
      <path fill="#c5221f" d="M0 4.636v2.182l5.455 4.091V4.364L3.927 2.673C2.31 1.459 0 2.613 0 4.636Z" />
    </svg>
  );
}

function DriveIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 87.3 78" aria-hidden="true">
      <path fill="#0066da" d="M6.6 66.85L10.45 73.5C11.25 74.9 12.4 76.0 13.75 76.8L27.5 53.0H0.0C0.0 54.55 0.4 56.1 1.2 57.5Z" />
      <path fill="#00ac47" d="M43.65 25.0L29.9 1.2C28.55 2.0 27.4 3.1 26.6 4.5L1.2 48.5C0.4 49.9 0.0 51.45 0.0 53.0H27.5Z" />
      <path fill="#ea4335" d="M73.55 76.8C74.9 76.0 76.05 74.9 76.85 73.5L78.45 70.75L86.1 57.5C86.9 56.1 87.3 54.55 87.3 53.0H59.798L65.65 64.5Z" />
      <path fill="#00832d" d="M43.65 25.0L57.4 1.2C56.05 0.4 54.5 0.0 52.9 0.0H34.4C32.8 0.0 31.25 0.45 29.9 1.2Z" />
      <path fill="#2684fc" d="M59.8 53.0H27.5L13.75 76.8C15.1 77.6 16.65 78.0 18.25 78.0H69.05C70.65 78.0 72.2 77.55 73.55 76.8Z" />
      <path fill="#ffba00" d="M73.4 26.5L60.7 4.5C59.9 3.1 58.75 2.0 57.4 1.2L43.65 25.0L59.8 53.0H87.25C87.25 51.45 86.85 49.9 86.05 48.5Z" />
    </svg>
  );
}

function StripeIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true">
      <path fill="#635bff" d="M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z" />
    </svg>
  );
}

const ACTIONS = [
  {
    id: "notes",
    label: "Save meeting notes",
    detail: "Write summaries to the team workspace",
    risk: "safe",
    icon: <NotionIcon />,
  },
  {
    id: "crm",
    label: "Update deal stage",
    detail: "Sync fields on open opportunities",
    risk: "safe",
    icon: <HubSpotIcon />,
  },
  {
    id: "email",
    label: "Send client email",
    detail: "Replies directly from your inbox",
    risk: "risky",
    icon: <GmailIcon />,
  },
  {
    id: "share",
    label: "Share external files",
    detail: "Grants link access outside your org",
    risk: "risky",
    icon: <DriveIcon />,
  },
  {
    id: "spend",
    label: "Issue refunds",
    detail: "Moves funds back to customer cards",
    risk: "destructive",
    icon: <StripeIcon />,
  },
];

export default function render(props) {
  return (
    <div style={{ width: props.width ?? 400 }}>
      <AutonomyDial
        actions={ACTIONS}
        defaultLevel={props.level ?? 1}
        defaultPinned={props.pinned ?? []}
      />
    </div>
  );
}
