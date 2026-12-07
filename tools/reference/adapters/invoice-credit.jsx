import { InvoiceCreditNote } from "@riff/component";

export const freezeCss = `
  .ui-iv, .ui-iv * {
    animation: none !important;
    transition: none !important;
  }
  .ui-iv h2 {
    font: inherit;
    color: inherit;
    margin: 0;
  }
`;

export default function cell(props) {
  return (
    <div style={{ width: props.width ?? 760 }}>
      <InvoiceCreditNote
        seller={props.seller}
        buyer={props.buyer}
        invoiceNo={props.invoiceNo}
        creditNo={props.creditNo}
        invoiceDate={props.invoiceDate}
        dueDate={props.dueDate}
        period={props.period}
        lines={props.lines}
        currency={props.currency}
      />
    </div>
  );
}
