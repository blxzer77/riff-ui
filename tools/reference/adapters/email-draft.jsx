import { EmailDraft } from "@riff/component";

export default function render(props) {
  if (props.variant === "no-attachment") {
    return (
      <div style={{ width: 520 }}>
        <EmailDraft
          reference="INV-4091"
          account="Kestrel Labs"
          amount="$2,400"
          status="Overdue 3 days"
          agent="Billing agent"
          contacts={[{ name: "Maya Lin", email: "maya@kestrel.dev" }]}
          attachment={null}
          tones={[
            {
              id: "friendly",
              label: "Friendly",
              body: (c) =>
                `Hi ${c.name.split(" ")[0]}, quick reminder that invoice INV-4091 ($2,400) was due three days ago. You can settle it online here:`,
            },
            {
              id: "short",
              label: "Short",
              body: (c) =>
                `Hi ${c.name.split(" ")[0]}, invoice INV-4091 ($2,400) is 3 days past due:`,
            },
          ]}
          link={{ label: "Pay invoice", href: "#" }}
        />
      </div>
    );
  }
  return (
    <div style={{ width: 520 }}>
      <EmailDraft />
    </div>
  );
}
