// Maps a stories/stepper-form.json cell to riff-uiux's <StepperForm>.

import { useEffect, useLayoutEffect, useRef } from "react";
import { StepperForm } from "@riff/component";

export const freezeCss = `
  .ui-stp *, .ui-stp *::before, .ui-stp *::after {
    animation: none !important;
    transition: none !important;
  }
  .ui-stp__draw path {
    stroke-dashoffset: 0 !important;
  }
  .ui-stp__pane[data-pane="leaving"] {
    display: none !important;
  }
`;

function CloseIcon() {
  return (
    <svg className="ui-stp__glyph" viewBox="0 0 16 16" aria-hidden="true">
      <path d="m4.5 4.5 7 7m0-7-7 7" />
    </svg>
  );
}

function CheckIcon() {
  return (
    <svg className="ui-stp__draw" viewBox="0 0 16 16" aria-hidden="true">
      <path d="M3.2 8.5 6.5 11.8 12.8 4.6" pathLength={1} />
    </svg>
  );
}

function ChoicesBody({ body }) {
  const wrapRef = useRef(null);
  const ringRef = useRef(null);

  useLayoutEffect(() => {
    const wrap = wrapRef.current;
    const ring = ringRef.current;
    const chosen = wrap?.querySelector('[aria-checked="true"]');
    if (!wrap || !ring || !chosen) return;
    ring.style.transform = `translate3d(${chosen.offsetLeft}px, ${chosen.offsetTop}px, 0)`;
    ring.style.width = `${chosen.offsetWidth}px`;
    ring.style.height = `${chosen.offsetHeight}px`;
    ring.style.opacity = "1";
  }, [body]);

  return (
    <div ref={wrapRef} className="ui-stp__choices" role="radiogroup" aria-label={body.label ?? "Options"}>
      <span ref={ringRef} className="ui-stp__ring" aria-hidden="true" />
      {(body.options ?? []).map((opt) => {
        const checked = opt.value === body.selected;
        return (
          <button
            key={opt.value}
            type="button"
            role="radio"
            aria-checked={checked}
            className="ui-stp__choice"
          >
            <span className="ui-stp__choice-top">
              <span className="ui-stp__choice-title">{opt.title}</span>
              {opt.badge && <span className="ui-stp__badge">{opt.badge}</span>}
              <span className="ui-stp__radio" aria-hidden="true" />
            </span>
            {opt.aside && <span className="ui-stp__choice-aside">{opt.aside}</span>}
            {opt.description && <span className="ui-stp__choice-desc">{opt.description}</span>}
          </button>
        );
      })}
    </div>
  );
}

function renderBody(body) {
  if (!body) return null;
  if (body.kind === "fields") {
    return (body.fields ?? []).map((f) => {
      const invalid = Boolean(f.error);
      return (
        <div key={f.name} className="ui-stp__field">
          <div className="ui-stp__label">
            <span className="ui-stp__label-text">{f.label}</span>
            {f.optional && <span className="ui-stp__optional">Optional</span>}
          </div>
          <div className="ui-stp__control">
            {Array.isArray(f.tags) ? (
              <div className="ui-stp__tags" data-invalid={invalid || undefined}>
                {f.tags.length > 0 && (
                  <ul className="ui-stp__chips">
                    {f.tags.map((t) => (
                      <li key={t} className="ui-stp__chip">
                        <span className="ui-stp__chip-text">{t}</span>
                        <button type="button" className="ui-stp__chip-x" aria-label={`Remove ${t}`}>
                          <CloseIcon />
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
                <input
                  readOnly
                  className="ui-stp__tags-input"
                  value=""
                  placeholder={f.tags.length ? "Add another" : (f.placeholder ?? "")}
                />
              </div>
            ) : (
              <div className="ui-stp__input" data-invalid={invalid || undefined}>
                {f.prefix && <span className="ui-stp__prefix">{f.prefix}</span>}
                <input readOnly value={f.value ?? ""} placeholder={f.placeholder ?? ""} />
              </div>
            )}
          </div>
          {f.error ? (
            <div className="ui-stp__fold" data-open="true">
              <div>
                <p className="ui-stp__msg">{f.error}</p>
              </div>
            </div>
          ) : f.hint ? (
            <p className="ui-stp__hint">{f.hint}</p>
          ) : null}
        </div>
      );
    });
  }
  if (body.kind === "choices") {
    return <ChoicesBody body={body} />;
  }
  if (body.kind === "review") {
    return (
      <dl className="ui-stp__review">
        {(body.rows ?? []).map((r) => (
          <div key={r.label} className="ui-stp__review-row">
            <dt>{r.label}</dt>
            <dd>{r.value}</dd>
            {r.step !== undefined && (
              <button type="button" className="ui-stp__edit">
                Edit
              </button>
            )}
          </div>
        ))}
      </dl>
    );
  }
  return null;
}

function StepperCell({
  width = 480,
  steps = [],
  initialStep = 0,
  submitLabel,
  completed,
  successTitle,
  successDescription,
}) {
  const hostRef = useRef(null);

  useEffect(() => {
    if (!completed) return;
    const form = hostRef.current?.querySelector("form");
    form?.requestSubmit();
  }, [completed]);

  const mappedSteps = steps.map((s) => ({
    id: s.id,
    title: s.title,
    heading: s.heading,
    description: s.description,
    render: () => renderBody(s.body),
    validate:
      !completed && s.body?.kind === "fields"
        ? () => {
            const errs = {};
            for (const f of s.body.fields ?? []) {
              if (f.error) errs[f.name] = f.error;
            }
            return errs;
          }
        : undefined,
  }));

  useEffect(() => {
    if (completed) return;
    const hasFieldErr = steps[initialStep]?.body?.fields?.some((f) => f.error);
    if (hasFieldErr) {
      hostRef.current?.querySelector("form")?.requestSubmit();
    }
  }, [completed, initialStep, steps]);

  return (
    <div ref={hostRef} style={{ width }}>
      <StepperForm
        steps={mappedSteps}
        initialValues={{}}
        initialStep={completed ? Math.max(0, mappedSteps.length - 1) : initialStep}
        submitLabel={submitLabel}
        onComplete={() => Promise.resolve()}
        success={() => (
          <div className="ui-stp__success">
            <span className="ui-stp__success-check">
              <CheckIcon />
            </span>
            <h2 className="ui-stp__heading">{successTitle ?? "All done"}</h2>
            {successDescription && <p className="ui-stp__desc">{successDescription}</p>}
          </div>
        )}
      />
    </div>
  );
}

export default function cell(props) {
  return <StepperCell {...props} />;
}
