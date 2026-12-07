import { CodeBlock } from "@riff/component";

export default function cell(props) {
  return (
    <CodeBlock
      code={props.code}
      language={props.language}
      filename={props.filename}
      showLineNumbers={props.showLineNumbers}
      highlightLines={props.highlightLines}
      wrap={props.wrap}
      maxHeight={props.maxHeight}
      copyable={props.copyable}
      style={props.width ? { width: props.width } : undefined}
    />
  );
}
