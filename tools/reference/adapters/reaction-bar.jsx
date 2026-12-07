import { ReactionBar } from "@riff/component";

export const freezeCss = `
  .ui-rb, .ui-rb * {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell(props) {
  const reactions = {};
  for (const key of ["like", "comment", "repost", "share"]) {
    if (props[key] !== undefined || props[`${key}_active`]) {
      reactions[key] = {
        count: props[key] ?? 0,
        active: Boolean(props[`${key}_active`]),
      };
    }
  }
  return <ReactionBar reactions={reactions} actions={props.actions} />;
}
