import { useId, useLayoutEffect } from "react";
import { Toaster, toast } from "@riff/component";
import { Icon } from "@riff/gallery";

export const freezeCss = `
  .ui-ts__spin { animation-delay: -@@FREEZE_MS@@ms !important; animation-play-state: paused !important; }
  .ui-ts__timer { animation-delay: -@@FREEZE_MS@@ms !important; animation-play-state: paused !important; }
  .ui-ts__toast { transition: none !important; }
  .ui-ts__status, .ui-ts__check, .ui-ts__x1, .ui-ts__x2, .ui-ts__copy { animation: none !important; }
`;

function seed(toasterId, preset) {
  const base = { toaster: toasterId, duration: 4000 };
  if (preset === "default") {
    toast("Link copied", { ...base, description: "Ready to paste in chat" });
  } else if (preset === "success") {
    toast.success("Draft saved", {
      ...base,
      description: "Q3 Board Report · all changes kept",
    });
  } else if (preset === "error") {
    toast.error("Couldn't sync", {
      ...base,
      description: "Google Drive didn't respond. Try again in a minute.",
    });
  } else if (preset === "info") {
    toast.info("New version ready", {
      ...base,
      description: "Reload when you have a moment",
    });
  } else if (preset === "loading") {
    toast.loading("Uploading report…", {
      ...base,
      duration: Infinity,
      description: "Q3-Board-Report.pdf · 4.2 MB",
    });
  } else if (preset === "action") {
    toast("File moved to trash", {
      ...base,
      description: "Budget-2027.xlsx",
      icon: <Icon name="trash" size={18} />,
      action: { label: "Undo", onClick: () => {} },
    });
  } else if (preset === "stack") {
    toast.success("Draft saved", {
      ...base,
      description: "Q3 Board Report · all changes kept",
    });
    toast("File moved to trash", {
      ...base,
      description: "Budget-2027.xlsx",
      action: { label: "Undo", onClick: () => {} },
    });
    toast.loading("Uploading report…", {
      ...base,
      duration: Infinity,
      description: "Q3-Board-Report.pdf · 4.2 MB",
    });
  }
}

function ToasterCell({ preset, expand, hairline }) {
  const id = useId();
  useLayoutEffect(() => {
    seed(id, preset);
  }, [id, preset]);

  const height = preset === "stack" ? (expand ? 260 : 120) : 96;
  return (
    <div style={{ position: "relative", width: 396, height }}>
      <Toaster
        id={id}
        inline={true}
        position="top-center"
        offset={12}
        expand={expand}
        hairline={hairline}
      />
    </div>
  );
}

export default function cell(props) {
  return (
    <ToasterCell
      preset={props.preset ?? "success"}
      expand={props.expand ?? false}
      hairline={props.hairline ?? true}
    />
  );
}
