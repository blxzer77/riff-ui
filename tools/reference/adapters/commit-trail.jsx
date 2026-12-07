import { CommitTrail } from "@riff/component";

export const freezeCss = `
  .ui-cmt, .ui-cmt * {
    animation: none !important;
    transition: none !important;
  }
  .ui-cmt h2 {
    font-family: inherit;
    margin: 0;
  }
`;

function mapCommit(c, idMap) {
  const mappedId = c.hash ?? c.id;
  if (c.id && mappedId) {
    idMap.set(c.id, mappedId);
  }
  const author =
    typeof c.author === "string"
      ? { name: c.author, ...(c.agent ? { agent: true } : {}) }
      : c.author;
  const coAuthor =
    typeof c.coAuthor === "string" ? { name: c.coAuthor } : c.coAuthor;
  return {
    id: mappedId,
    message: c.message,
    author,
    ...(coAuthor ? { coAuthor } : {}),
    time: c.time,
    ...(c.kind ? { kind: c.kind } : {}),
    ...(c.tag ? { tag: c.tag } : {}),
    ...(c.files != null ? { files: c.files } : {}),
    ...(c.added != null ? { added: c.added } : {}),
    ...(c.removed != null ? { removed: c.removed } : {}),
    ...(c.body ? { body: c.body } : {}),
    ...(c.pending ? { pending: true } : {}),
    ...(Array.isArray(c.commits)
      ? { commits: c.commits.map((sub) => mapCommit(sub, idMap)) }
      : {}),
  };
}

export default function render(props) {
  const width = props.width ?? 452;
  const idMap = new Map();
  const commits = (props.commits ?? []).map((c) => mapCommit(c, idMap));
  const defaultOpen = props.defaultOpen
    ? (idMap.get(props.defaultOpen) ?? props.defaultOpen)
    : undefined;
  const defaultExpanded = Array.isArray(props.defaultExpanded)
    ? props.defaultExpanded.map((id) => idMap.get(id) ?? id)
    : undefined;
  return (
    <div style={{ width }}>
      <CommitTrail
        branch={props.branch}
        branches={props.branches}
        commits={commits}
        refs={props.refs}
        hasMore={props.hasMore ?? false}
        defaultOpen={defaultOpen}
        defaultExpanded={defaultExpanded}
      />
    </div>
  );
}
