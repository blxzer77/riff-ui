// Maps a stories/data-table.json cell to riff-uiux's <DataTable>.

import { DataTable } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-dt__morph, .ui-dt__table tbody tr, .ui-dt__check, .ui-dt__check svg,
  .ui-dt__sort, .ui-dt__picker { transition: none !important; animation: none !important; }
`;

export default function cell({ width, title, icon, columns, rows, tagTones, editable }) {
  const mappedColumns = columns.map((col) => ({
    ...col,
    icon: col.icon ? <Icon name={col.icon} size={15} /> : undefined,
  }));

  const mappedRows = rows.map((row) => ({
    ...row,
    logo: row.logo ? <Icon name={row.logo} size={18} /> : undefined,
  }));

  const el = (
    <DataTable
      title={title}
      icon={icon ? <Icon name={icon} size={18} /> : undefined}
      columns={mappedColumns}
      rows={mappedRows}
      tagTones={tagTones}
      editable={editable}
    />
  );

  return width ? <div style={{ width }}>{el}</div> : el;
}
