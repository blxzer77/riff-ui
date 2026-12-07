// Maps a stories/tilt-card.json cell to riff-uiux's <TiltCard>.

import { useLayoutEffect, useRef } from "react";
import { TiltCard } from "@riff/component";

export const freezeCss = `
  .ui-tc, .ui-tc * {
    transition: none !important;
    animation: none !important;
  }
`;

function ContactlessIcon() {
  return (
    <svg
      width="18"
      height="18"
      viewBox="0 0 18 18"
      fill="none"
      aria-hidden="true"
      style={{ display: "block", flex: "none" }}
    >
      <path
        d="M 6.81 6.41 A 4.2 4.2 0 0 1 6.81 11.59"
        stroke="rgba(255, 255, 255, 0.55)"
        strokeWidth="1.5"
        strokeLinecap="round"
      />
      <path
        d="M 9.49 4.32 A 7.6 7.6 0 0 1 9.49 13.68"
        stroke="rgba(255, 255, 255, 0.55)"
        strokeWidth="1.5"
        strokeLinecap="round"
      />
      <path
        d="M 12.17 2.23 A 11.0 11.0 0 0 1 12.17 15.77"
        stroke="rgba(255, 255, 255, 0.55)"
        strokeWidth="1.5"
        strokeLinecap="round"
      />
    </svg>
  );
}

function MembershipCard({ width, height, radius }) {
  return (
    <div
      style={{
        width,
        height,
        boxSizing: "border-box",
        padding: "20px 22px",
        borderRadius: radius,
        background: "linear-gradient(135deg, #16171d 0%, #2a2d3a 100%)",
        border: "1px solid rgba(255, 255, 255, 0.12)",
        display: "flex",
        flexDirection: "column",
        justifyContent: "space-between",
        fontFamily: 'var(--riff-font, "Inter", sans-serif)',
        color: "#ffffff",
      }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
        }}
      >
        <span
          style={{
            fontSize: 14,
            fontWeight: 500,
            lineHeight: "20px",
            color: "#ffffff",
          }}
        >
          riff-uiux Pro
        </span>
        <ContactlessIcon />
      </div>

      <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
        <div
          style={{
            width: 34,
            height: 24,
            borderRadius: 5,
            boxSizing: "border-box",
            background: "linear-gradient(135deg, #e7c97a 0%, #b58d3d 100%)",
            border: "1px solid rgba(255, 255, 255, 0.25)",
            flex: "none",
          }}
        />
        <span
          style={{
            fontSize: 14,
            fontWeight: 500,
            lineHeight: "20px",
            color: "rgba(255, 255, 255, 0.88)",
            whiteSpace: "nowrap",
          }}
        >
          •••• •••• •••• 4821
        </span>
      </div>

      <div
        style={{
          display: "flex",
          alignItems: "flex-end",
          justifyContent: "space-between",
        }}
      >
        <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
          <span
            style={{
              fontSize: 11,
              fontWeight: 400,
              lineHeight: "14px",
              color: "rgba(255, 255, 255, 0.50)",
            }}
          >
            Member
          </span>
          <span
            style={{
              fontSize: 13,
              fontWeight: 500,
              lineHeight: "18px",
              color: "#ffffff",
            }}
          >
            Alex Morgan
          </span>
        </div>
        <div
          style={{
            display: "flex",
            flexDirection: "column",
            alignItems: "flex-end",
            gap: 2,
          }}
        >
          <span
            style={{
              fontSize: 11,
              fontWeight: 400,
              lineHeight: "14px",
              color: "rgba(255, 255, 255, 0.50)",
            }}
          >
            Since
          </span>
          <span
            style={{
              fontSize: 13,
              fontWeight: 500,
              lineHeight: "18px",
              color: "#ffffff",
            }}
          >
            10/26
          </span>
        </div>
      </div>
    </div>
  );
}

function ShowcaseCard({ width, height, radius }) {
  return (
    <div
      style={{
        width,
        height,
        boxSizing: "border-box",
        padding: 20,
        borderRadius: radius,
        background: "var(--riff-surface)",
        border: "1px solid var(--riff-border-strong)",
        display: "flex",
        flexDirection: "column",
        justifyContent: "space-between",
        fontFamily: 'var(--riff-font, "Inter", sans-serif)',
      }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
        }}
      >
        <span
          style={{
            fontSize: 15,
            fontWeight: 500,
            lineHeight: "20px",
            color: "var(--riff-ink)",
          }}
        >
          Team Plan
        </span>
        <span
          style={{
            padding: "2px 8px",
            borderRadius: 999,
            background: "var(--riff-info-soft)",
            color: "var(--riff-info)",
            fontSize: 11,
            fontWeight: 500,
            lineHeight: "16px",
          }}
        >
          Popular
        </span>
      </div>

      <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
        <div style={{ display: "flex", alignItems: "flex-end", gap: 4 }}>
          <span
            style={{
              fontSize: 24,
              fontWeight: 500,
              lineHeight: "28px",
              color: "var(--riff-ink)",
            }}
          >
            $29
          </span>
          <span
            style={{
              fontSize: 13,
              fontWeight: 400,
              lineHeight: "20px",
              paddingBottom: 2,
              color: "var(--riff-muted)",
            }}
          >
            / month
          </span>
        </div>
        <div
          style={{
            fontSize: 13,
            fontWeight: 400,
            lineHeight: "18px",
            color: "var(--riff-muted)",
          }}
        >
          Unlimited workspaces and priority sync.
        </div>
      </div>

      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
        }}
      >
        <span
          style={{
            fontSize: 12,
            fontWeight: 400,
            lineHeight: "16px",
            color: "var(--riff-muted)",
          }}
        >
          10 seats included
        </span>
        <span
          style={{
            fontSize: 12,
            fontWeight: 500,
            lineHeight: "16px",
            color: "var(--riff-info)",
          }}
        >
          Upgrade →
        </span>
      </div>
    </div>
  );
}

function TiltCardCell({
  preset = "membership",
  width,
  height,
  maxTilt = 10,
  glare = true,
  scale = 1.02,
  perspective = 900,
  radius = 20,
  active = false,
  pointer,
}) {
  const hostRef = useRef(null);
  const w = width ?? (preset === "showcase" ? 300 : 320);
  const h = height ?? (preset === "showcase" ? 184 : 200);
  const px = pointer?.x ?? 0.5;
  const py = pointer?.y ?? 0.5;

  useLayoutEffect(() => {
    const root =
      hostRef.current?.querySelector(".ui-tc") ??
      hostRef.current?.firstElementChild;
    if (!root) return;
    root.style.setProperty("--ui-tc-radius", `${radius}px`);
    if (active) {
      const nx = Math.max(0, Math.min(1, px));
      const ny = Math.max(0, Math.min(1, py));
      const rx = (0.5 - ny) * 2 * maxTilt;
      const ry = (nx - 0.5) * 2 * maxTilt;
      root.setAttribute("data-active", "");
      root.style.setProperty("--rx", `${rx.toFixed(3)}deg`);
      root.style.setProperty("--ry", `${ry.toFixed(3)}deg`);
      root.style.setProperty("--gx", `${(nx * 100).toFixed(2)}%`);
      root.style.setProperty("--gy", `${(ny * 100).toFixed(2)}%`);
    }
  }, [active, px, py, maxTilt, radius]);

  const cardStyle = { "--ui-tc-radius": `${radius}px` };

  return (
    <div ref={hostRef} style={{ display: "inline-flex" }}>
      <TiltCard
        maxTilt={maxTilt}
        glare={glare}
        scale={scale}
        perspective={perspective}
        style={cardStyle}
      >
        {preset === "showcase" ? (
          <ShowcaseCard width={w} height={h} radius={radius} />
        ) : (
          <MembershipCard width={w} height={h} radius={radius} />
        )}
      </TiltCard>
    </div>
  );
}

export default function cell(props) {
  return <TiltCardCell {...props} />;
}
