import React from "react";
import { Screen } from "@riff/component";

export default function cell(props) {
  const width = props.width ?? 1180;
  const height = props.height ?? 740;
  return (
    <div style={{ width, height, overflow: "hidden" }}>
      <Screen defaultStep={props.defaultStep ?? 2} />
    </div>
  );
}
