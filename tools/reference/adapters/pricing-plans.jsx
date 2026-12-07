import { PricingPlans } from "@riff/component";

export const freezeCss = `
  .ui-pp, .ui-pp * {
    animation: none !important;
    transition: none !important;
  }
  .ui-pp__title {
    font-family: inherit;
    color: inherit;
  }
`;

export default function render(props) {
  const variant = props.variant ?? "default";
  if (variant === "monthly-eur") {
    return (
      <div style={{ width: 1040 }}>
        <PricingPlans defaultBilling="monthly" currency="EUR" />
      </div>
    );
  }
  if (variant === "empty") {
    return (
      <div style={{ width: 640 }}>
        <PricingPlans plans={[]} />
      </div>
    );
  }
  if (variant === "narrow") {
    return (
      <div style={{ width: 420 }}>
        <PricingPlans />
      </div>
    );
  }
  return (
    <div style={{ width: 1040 }}>
      <PricingPlans />
    </div>
  );
}
