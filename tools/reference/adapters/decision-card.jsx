import { DecisionCard } from "@riff/component";

const DECISION_QUEUE = {
  id: "queue",
  kind: "decision",
  task: "Ingest pipeline",
  question: "Which queue should the ingest service use?",
  options: [
    {
      id: "kafka",
      title: "Kafka",
      summary: "A durable log – a day of events to replay after a bad deploy",
      recommended: true,
    },
    { id: "sqs", title: "SQS", summary: "Managed, nothing to run – but no replay" },
    {
      id: "pg",
      title: "Postgres queue",
      summary: "The database you already have – won't keep up with the bursts",
    },
    { id: "nats", title: "NATS JetStream", summary: "Light, with replay – a smaller community" },
  ],
};

const DECISION_PICK = {
  id: "empty-state",
  kind: "pick",
  task: "Client dashboard",
  question: "Which empty state for the dashboard?",
  options: [
    {
      id: "illustration",
      title: "Illustration",
      blocks: [
        { x: 48, y: 16, w: 24, h: 20, r: 5, tone: "mid" },
        { x: 34, y: 44, w: 52, h: 4, tone: "mid" },
        { x: 42, y: 52, w: 36, h: 3, tone: "soft" },
        { x: 50, y: 61, w: 20, h: 7, r: 3, tone: "ink" },
      ],
    },
    {
      id: "checklist",
      title: "Setup checklist",
      recommended: true,
      blocks: [
        { x: 12, y: 12, w: 44, h: 5, tone: "mid" },
        { x: 12, y: 22, w: 96, h: 3, r: 1.5, tone: "soft" },
        { x: 12, y: 22, w: 32, h: 3, r: 1.5, tone: "ink" },
        { x: 12, y: 34, w: 8, h: 8, r: 4, tone: "ink" },
        { x: 26, y: 36, w: 54, h: 4, tone: "mid" },
        { x: 12, y: 48, w: 8, h: 8, r: 4, tone: "soft" },
        { x: 26, y: 50, w: 46, h: 4, tone: "soft" },
        { x: 12, y: 62, w: 8, h: 8, r: 4, tone: "soft" },
        { x: 26, y: 64, w: 38, h: 4, tone: "soft" },
      ],
    },
    {
      id: "sample",
      title: "Sample data",
      blocks: [
        { x: 14, y: 46, w: 10, h: 22, tone: "soft" },
        { x: 30, y: 36, w: 10, h: 32, tone: "soft" },
        { x: 46, y: 50, w: 10, h: 18, tone: "soft" },
        { x: 62, y: 28, w: 10, h: 40, tone: "soft" },
        { x: 78, y: 40, w: 10, h: 28, tone: "soft" },
        { x: 94, y: 22, w: 10, h: 46, tone: "soft" },
        { x: 34, y: 12, w: 52, h: 12, r: 6, tone: "ink" },
      ],
    },
  ],
};

const DECISION_APPROVAL = {
  id: "weekly",
  kind: "approval",
  task: "Weekly update",
  question: "Send the weekly update to Northwind?",
  facts: [
    { label: "To", value: "Dana Reyes, Northwind" },
    { label: "Subject", value: "Week 45: ingest is live, dashboard in review" },
    {
      label: "Body",
      value: "Ingest runs on staging and took Tuesday's spike without losing an event…",
    },
  ],
};

export default function cell(props) {
  const width = props.width ?? 560;
  const decisions =
    props.preset === "pick"
      ? [DECISION_PICK]
      : props.preset === "approval"
        ? [DECISION_APPROVAL]
        : [DECISION_QUEUE, DECISION_PICK, DECISION_APPROVAL];
  return (
    <div style={{ width }}>
      <DecisionCard decisions={decisions} defaultFolded={props.defaultFolded ?? false} />
    </div>
  );
}
