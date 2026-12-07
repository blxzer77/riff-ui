import { SmartRecommendation } from "@riff/component";

const DEFAULT_OPTIONS = [
  {
    id: "incremental",
    label: "Incremental sync",
    reason: "Only 4% of rows changed since yesterday – runs in under 20 seconds.",
    signal: 3,
  },
  {
    id: "batch",
    label: "Hourly batch",
    reason: "Groups updates on the hour to reduce API calls.",
    signal: 2,
  },
  {
    id: "full",
    label: "Full refresh",
    reason: "Rebuilds every table from scratch (~14 min).",
    signal: 1,
  },
];

const COLLAPSED_OPTIONS = [
  {
    id: "aws",
    label: "AWS backup",
    reason: "Matches your region policy with automatic encryption.",
    signal: 2,
  },
];

const WEAK_OPTIONS = [
  {
    id: "nightly",
    label: "Nightly window",
    reason: "Traffic data is still sparse; review again after a full week.",
    signal: 1,
  },
  {
    id: "manual",
    label: "Manual run",
    reason: "Wait until you trigger the first migration yourself.",
    signal: 0,
  },
];

export default function render(props) {
  const options =
    props.variant === "collapsed"
      ? COLLAPSED_OPTIONS
      : props.variant === "weak"
        ? WEAK_OPTIONS
        : DEFAULT_OPTIONS;
  return (
    <div style={{ width: 440 }}>
      <SmartRecommendation
        title={props.title ?? "Smart recommendation"}
        options={options}
        defaultOpen={props.default_open ?? true}
      />
    </div>
  );
}
