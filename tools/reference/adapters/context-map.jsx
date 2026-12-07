import { ContextMap } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-cmp, .ui-cmp *, .ui-cmp *::before, .ui-cmp *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-cmp h2, .ui-cmp h3, .ui-cmp p {
    margin: 0;
    font-family: inherit;
  }
`;

function mapBlock(b) {
  return {
    id: b.id,
    label: b.label,
    kind: b.kind,
    tokens: b.tokens,
    detail: b.detail,
    icon: b.icon ? <Icon name={b.icon} size={14} /> : undefined,
    items: b.items
      ? b.items.map((it) => ({
          label: it.label,
          icon: it.icon ? <Icon name={it.icon} size={12} /> : undefined,
        }))
      : undefined,
  };
}

function mapAgent(a) {
  return {
    id: a.id,
    name: a.name,
    model: a.model,
    limit: a.limit,
    icon: a.icon ? <Icon name={a.icon} size={12} /> : undefined,
  };
}

function mapCompaction(c) {
  if (!c) return null;
  return {
    before: (c.before ?? []).map(mapBlock),
    summarized: c.summarized,
    dropped: c.dropped,
    summary: c.summary,
  };
}

export default function cell(props) {
  const compactionProp =
    "compaction" in props ? { compaction: mapCompaction(props.compaction) } : {};

  return (
    <div style={{ width: props.width ?? 640 }}>
      <ContextMap
        blocks={(props.blocks ?? []).map(mapBlock)}
        limit={props.limit}
        model={props.model}
        modelIcon={props.modelIcon ? <Icon name={props.modelIcon} size={12} /> : undefined}
        agents={props.agents ? props.agents.map(mapAgent) : undefined}
        agent={props.agent}
        view={props.view}
        status={props.status}
        title={props.title}
        {...compactionProp}
      />
    </div>
  );
}
