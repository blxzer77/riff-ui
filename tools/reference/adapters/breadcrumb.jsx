import { Breadcrumb } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-bcr__current, .ui-bcr__menu { animation: none !important; }
`;

export default function cell(props) {
  const items = (props.items ?? []).map((it) => ({
    label: it.label,
    href: it.href,
    icon: it.icon ? <Icon name={it.icon} size={14} /> : undefined,
    onClick: it.href ? (e) => e.preventDefault() : undefined,
  }));

  return (
    <Breadcrumb
      items={items}
      separator={props.separator}
      maxItems={props.maxItems}
      style={props.width ? { width: props.width } : undefined}
    />
  );
}
