// Maps a stories/form-field.json cell to riff-uiux's <FormField> wrapping a minimal plain <input>.

import { FormField } from "@riff/component";

export const freezeCss = `
  .ui-fld *, .ui-fld *::before, .ui-fld *::after {
    animation: none !important;
    transition: none !important;
  }
`;

export default function cell({
  width = 250,
  placeholder,
  defaultValue,
  invalid,
  error,
  disabled,
  ...rest
}) {
  const errProp = error ?? (invalid ? true : undefined);
  return (
    <div style={{ width }}>
      <FormField {...rest} error={errProp} disabled={disabled}>
        <input
          className="ui-ff-story-ctrl"
          type="text"
          placeholder={placeholder}
          defaultValue={defaultValue}
          disabled={disabled}
        />
      </FormField>
      <style>{`
        .ui-ff-story-ctrl {
          box-sizing: border-box;
          width: 100%;
          height: 36px;
          padding: 0 12px;
          border-radius: 8px;
          border: 1px solid var(--riff-border, #e6e6e8);
          background: var(--riff-surface, #ffffff);
          color: var(--riff-ink, #171717);
          font-family: var(--riff-font, "Inter", ui-sans-serif, sans-serif);
          font-size: 13.5px;
          line-height: 20px;
          outline: none;
        }
        .ui-ff-story-ctrl::placeholder {
          color: var(--riff-placeholder, #b5b5b5);
          opacity: 1;
        }
      `}</style>
    </div>
  );
}
