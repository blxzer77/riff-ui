import { TestimonialWall } from "@riff/component";

export const freezeCss = `
  .ui-tw, .ui-tw * {
    animation: none !important;
    transition: none !important;
  }
  .ui-tw__track {
    transform: translate3d(0px, 0px, 0px) !important;
  }
`;

const ITEMS = [
  {
    quote:
      "We cut onboarding time in half once every team shared the same live workspace instead of juggling docs.",
    name: "Mara Lindqvist",
    role: "VP Engineering",
    company: "Northwind",
    rating: 5,
    verified: true,
  },
  {
    quote:
      "The typography and spacing held up across every breakpoint without a single CSS override on our side.",
    name: "Jonas Weber",
    role: "Design Lead",
    company: "Lumen Labs",
    rating: 5,
    verified: true,
  },
  {
    quote:
      "Our finance reviews now take ten minutes instead of an hour. Everyone sees the exact same numbers.",
    name: "Lena Hart",
    role: "Head of Finance",
    company: "Halcyon",
    rating: 5,
  },
  {
    quote:
      "Keyboard navigation works out of the box everywhere — our power users noticed on day one.",
    name: "Theo Brandt",
    role: "Staff Engineer",
    company: "Kestrel",
    rating: 4,
    verified: true,
  },
  {
    quote:
      "Switched our billing workflows over in one afternoon. Clean defaults, zero bloat.",
    name: "Sofia Marin",
    role: "Product Manager",
    company: "Solstice",
    rating: 5,
  },
  {
    quote:
      "Dark mode actually looks intentional rather than an inverted afterthought.",
    name: "Devon Park",
    role: "Founder",
    company: "Cinder",
    rating: 5,
    verified: true,
  },
];

export default function render(props) {
  if (props.variant === "two-col") {
    return (
      <div style={{ width: 680, "--ui-tw-height": "380px" }}>
        <TestimonialWall items={ITEMS} columns={2} speed={0} />
      </div>
    );
  }
  return (
    <div style={{ width: 920, "--ui-tw-height": "420px" }}>
      <TestimonialWall items={ITEMS} columns={3} speed={0} />
    </div>
  );
}
