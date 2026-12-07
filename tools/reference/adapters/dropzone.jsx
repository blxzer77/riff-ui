// Maps a stories/dropzone.json cell to riff-uiux's <Dropzone>.

import { useEffect, useRef } from "react";
import { Dropzone } from "@riff/component";

export const freezeCss = `
  .ui-dz *, .ui-dz *::before, .ui-dz *::after {
    animation: none !important;
    transition: none !important;
  }
`;

function DropzoneCell({
  width = 440,
  accept,
  maxSize,
  hint,
  dragging,
  defaultItems,
}) {
  const hostRef = useRef(null);
  const itemsByNameRef = useRef(new Map());

  if (Array.isArray(defaultItems)) {
    const map = new Map();
    for (const item of defaultItems) {
      map.set(item.name, item);
    }
    itemsByNameRef.current = map;
  }

  useEffect(() => {
    const root = hostRef.current;
    if (!root) return;

    if (Array.isArray(defaultItems) && defaultItems.length > 0) {
      const input = root.querySelector('input[type="file"]');
      if (input && typeof DataTransfer !== "undefined") {
        const dt = new DataTransfer();
        for (const item of defaultItems) {
          const buf = new Uint8Array(Math.min(item.size, 8 * 1024 * 1024));
          dt.items.add(new File([buf], item.name));
        }
        input.files = dt.files;
        input.dispatchEvent(new Event("change", { bubbles: true }));
      }
    }

    if (dragging) {
      const area = root.querySelector(".ui-dz__area");
      if (area) {
        const evt = new Event("dragenter", { bubbles: true, cancelable: true });
        Object.defineProperty(evt, "dataTransfer", {
          value: { types: ["Files"], items: { length: 2 } },
        });
        area.dispatchEvent(evt);
      }
    }
  }, [dragging, defaultItems]);

  const onUpload = defaultItems
    ? (file, onProgress) => {
        const spec = itemsByNameRef.current.get(file.name);
        if (!spec || spec.status === "done") {
          return Promise.resolve();
        }
        if (spec.status === "error") {
          if (typeof spec.progress === "number" && spec.progress > 0) {
            onProgress(spec.progress);
          }
          return Promise.reject(new Error(spec.error ?? "Upload failed"));
        }
        if (typeof spec.progress === "number") {
          onProgress(spec.progress);
        }
        return new Promise(() => {});
      }
    : undefined;

  return (
    <div ref={hostRef} style={{ width }}>
      <Dropzone accept={accept} maxSize={maxSize} hint={hint} onUpload={onUpload} />
    </div>
  );
}

export default function cell(props) {
  return <DropzoneCell {...props} />;
}
