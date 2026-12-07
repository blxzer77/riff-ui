// Maps a stories/tree-view.json cell to riff-uiux's <TreeView>.

import { TreeView } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-tv__row, .ui-tv__chev, .ui-tv__fold, .ui-tv__fold[data-open],
  .ui-tv[data-guides] .ui-tv__group::before { transition: none !important; }
`;

function mapNodes(list) {
  return list.map((node) => ({
    id: node.id,
    label: node.label,
    icon: node.icon ? <Icon name={node.icon} size={16} /> : undefined,
    openIcon: node.openIcon ? <Icon name={node.openIcon} size={16} /> : undefined,
    meta: node.meta,
    disabled: node.disabled,
    children: Array.isArray(node.children) ? mapNodes(node.children) : undefined,
  }));
}

export default function cell({
  width,
  items,
  defaultExpanded,
  defaultSelected,
  guides,
  emptyText,
}) {
  const el = (
    <TreeView
      aria-label="Tree"
      items={mapNodes(items)}
      defaultExpanded={defaultExpanded}
      defaultSelected={defaultSelected}
      guides={guides}
      emptyText={emptyText}
    />
  );
  return width ? <div style={{ width }}>{el}</div> : el;
}
