import { IntegrationSettings } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-is, .ui-is * {
    animation: none !important;
    transition: none !important;
  }
`;

export default function render(props) {
  const variant = props.variant ?? "default";
  if (variant === "paused") {
    return (
      <div style={{ width: 520 }}>
        <IntegrationSettings
          name="Shopify store"
          count={128}
          meta="Connected on March 4, 2026 at 09:12"
          defaultValues={{
            enabled: false,
            siteUrl: "lumen-studio.com",
            timeZone: "(GMT +01:00) Berlin",
          }}
        />
      </div>
    );
  }
  if (variant === "with-key") {
    return (
      <div style={{ width: 520 }}>
        <IntegrationSettings
          name="Shopify store"
          logo={
            <span style={{ color: "#7AB55C", display: "inline-flex" }}>
              <Icon name="globe" size={22} />
            </span>
          }
          count={128}
          meta="Connected on March 4, 2026 at 09:12"
          siteHint="Your store's primary domain from Settings › Domains"
          defaultValues={{
            enabled: true,
            siteUrl: "lumen-studio.com",
            timeZone: "(GMT +01:00) Berlin",
            apiKey: "rk_demo_4a8b9c2d1e5f6a7b8c9d0e1f2a3b4c5d",
          }}
        />
      </div>
    );
  }
  return (
    <div style={{ width: 520 }}>
      <IntegrationSettings
        name="Shopify store"
        logo={
          <span style={{ color: "#7AB55C", display: "inline-flex" }}>
            <Icon name="globe" size={22} />
          </span>
        }
        count={128}
        meta="Connected on March 4, 2026 at 09:12"
        siteHint="Your store's primary domain from Settings › Domains"
        defaultValues={{
          enabled: true,
          siteUrl: "lumen-studio.com",
          timeZone: "(GMT +01:00) Berlin",
        }}
      />
    </div>
  );
}
