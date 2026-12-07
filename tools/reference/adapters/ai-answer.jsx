import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { AIAnswer } from "@riff/component";

// AIAnswer needs ~3 React effect/rAF cycles even with animate={false}
// (reading -> writing -> rAF word fill -> done -> optional feedback click).
// Hold gallery.jsx's final frame() check until all mounted AIAnswer cells have
// finished settling so getBoundingClientRect() measures their full height.
const realRaf = window.requestAnimationFrame.bind(window);
const pendingFeedbackClicks = new Set();

function allSettled() {
  const roots = document.querySelectorAll(".ui-ans");
  if (roots.length === 0) return true;
  for (const el of roots) {
    const phase = el.getAttribute("data-phase");
    if (phase === "reading") return false;
    if (phase === "writing" && el.querySelectorAll(".ui-ans__w").length === 0) return false;
  }
  return pendingFeedbackClicks.size === 0;
}

window.requestAnimationFrame = (cb) => {
  // Native Promise resolver from gallery.jsx's `frame()`
  if (typeof cb === "function" && String(cb).includes("[native code]")) {
    let tries = 0;
    const wait = (ts) => {
      if (allSettled() || tries++ > 40) {
        cb(ts);
      } else {
        realRaf(wait);
      }
    };
    return realRaf(wait);
  }
  return realRaf(cb);
};

function IconBox({ bg, pad, viewBox, children }) {
  return (
    <svg viewBox="0 0 24 24">
      <rect width="24" height="24" fill={bg} />
      <svg x={pad} y={pad} width={24 - 2 * pad} height={24 - 2 * pad} viewBox={viewBox}>
        {children}
      </svg>
    </svg>
  );
}

const ICONS = {
  notion: (
    <IconBox bg="#fff" pad={3} viewBox="0 0 256 268">
      <path
        fill="#FFF"
        d="M16.092 11.538 164.09.608c18.179-1.56 22.85-.508 34.28 7.801l47.243 33.282C253.406 47.414 256 48.975 256 55.207v182.527c0 11.439-4.155 18.205-18.696 19.24L65.44 267.378c-10.913.517-16.11-1.043-21.825-8.327L8.826 213.814C2.586 205.487 0 199.254 0 191.97V29.726c0-9.352 4.155-17.153 16.092-18.188Z"
      />
      <path d="M164.09.608 16.092 11.538C4.155 12.573 0 20.374 0 29.726v162.245c0 7.284 2.585 13.516 8.826 21.843l34.789 45.237c5.715 7.284 10.912 8.844 21.825 8.327l171.864-10.404c14.532-1.035 18.696-7.801 18.696-19.24V55.207c0-5.911-2.336-7.614-9.21-12.66l-1.185-.856L198.37 8.409C186.94.1 182.27-.952 164.09.608ZM69.327 52.22c-14.033.945-17.216 1.159-25.186-5.323L23.876 30.778c-2.06-2.086-1.026-4.69 4.163-5.207l142.274-10.395c11.947-1.043 18.17 3.12 22.842 6.758l24.401 17.68c1.043.525 3.638 3.637.517 3.637L71.146 52.095l-1.819.125Zm-16.36 183.954V81.222c0-6.767 2.077-9.887 8.3-10.413L230.02 60.93c5.724-.517 8.31 3.12 8.31 9.879v153.917c0 6.767-1.044 12.49-10.387 13.008l-161.487 9.361c-9.343.517-13.489-2.594-13.489-10.921ZM212.377 89.53c1.034 4.681 0 9.362-4.681 9.897l-7.783 1.542v114.404c-6.758 3.637-12.981 5.715-18.18 5.715-8.308 0-10.386-2.604-16.609-10.396l-50.898-80.079v77.476l16.1 3.646s0 9.362-12.989 9.362l-35.814 2.077c-1.043-2.086 0-7.284 3.63-8.318l9.351-2.595V109.823l-12.98-1.052c-1.044-4.68 1.55-11.439 8.826-11.965l38.426-2.585 52.958 81.113v-71.76l-13.498-1.552c-1.043-5.733 3.111-9.896 8.3-10.404l35.84-2.087Z" />
    </IconBox>
  ),
  slack: (
    <IconBox bg="#fff" pad={4} viewBox="0 0 2447.6 2452.5">
      <g clipRule="evenodd" fillRule="evenodd">
        <path
          d="m897.4 0c-135.3.1-244.8 109.9-244.7 245.2-.1 135.3 109.5 245.1 244.8 245.2h244.8v-245.1c.1-135.3-109.5-245.1-244.9-245.3.1 0 .1 0 0 0m0 654h-652.6c-135.3.1-244.9 109.9-244.8 245.2-.2 135.3 109.4 245.1 244.7 245.3h652.7c135.3-.1 244.9-109.9 244.8-245.2.1-135.4-109.5-245.2-244.8-245.3z"
          fill="#36c5f0"
        />
        <path
          d="m2447.6 899.2c.1-135.3-109.5-245.1-244.8-245.2-135.3.1-244.9 109.9-244.8 245.2v245.3h244.8c135.3-.1 244.9-109.9 244.8-245.3zm-652.7 0v-654c.1-135.2-109.4-245-244.7-245.2-135.3.1-244.9 109.9-244.8 245.2v654c-.2 135.3 109.4 245.1 244.7 245.3 135.3-.1 244.9-109.9 244.8-245.3z"
          fill="#2eb67d"
        />
        <path
          d="m1550.1 2452.5c135.3-.1 244.9-109.9 244.8-245.2.1-135.3-109.5-245.1-244.8-245.2h-244.8v245.2c-.1 135.2 109.5 245 244.8 245.2zm0-654.1h652.7c135.3-.1 244.9-109.9 244.8-245.2.2-135.3-109.4-245.1-244.7-245.3h-652.7c-135.3.1-244.9 109.9-244.8 245.2-.1 135.4 109.4 245.2 244.7 245.3z"
          fill="#ecb22e"
        />
        <path
          d="m0 1553.2c-.1 135.3 109.5 245.1 244.8 245.2 135.3-.1 244.9-109.9 244.8-245.2v-245.2h-244.8c-135.3.1-244.9 109.9-244.8 245.2zm652.7 0v654c-.2 135.3 109.4 245.1 244.7 245.3 135.3-.1 244.9-109.9 244.8-245.2v-653.9c.2-135.3-109.4-245.1-244.7-245.3-135.4 0-244.9 109.8-244.8 245.1 0 0 0 .1 0 0"
          fill="#e01e5a"
        />
      </g>
    </IconBox>
  ),
  wikipedia: (
    <IconBox bg="#fff" pad={3} viewBox="0 0 24 24">
      <path
        fill="#000"
        d="M12.09 13.119c-.936 1.932-2.217 4.548-2.853 5.728-.616 1.074-1.127.931-1.532.029-1.406-3.321-4.293-9.144-5.651-12.409-.251-.601-.441-.987-.619-1.139-.181-.15-.554-.24-1.122-.271C.103 5.033 0 4.982 0 4.898v-.455l.052-.045c.924-.005 5.401 0 5.401 0l.051.045v.434c0 .119-.075.176-.225.176l-.564.031c-.485.029-.727.164-.727.436 0 .135.053.33.166.601 1.082 2.646 4.818 10.521 4.818 10.521l.136.046 2.411-4.81-.482-1.067-1.658-3.264s-.318-.654-.428-.872c-.728-1.443-.712-1.518-1.447-1.617-.207-.023-.313-.05-.313-.149v-.468l.06-.045h4.292l.113.037v.451c0 .105-.076.15-.227.15l-.308.047c-.792.061-.661.381-.136 1.422l1.582 3.252 1.758-3.504c.293-.64.233-.801.111-.947-.07-.084-.305-.22-.812-.24l-.201-.021c-.052 0-.098-.015-.145-.051-.045-.031-.067-.076-.067-.129v-.427l.061-.045c1.247-.008 4.043 0 4.043 0l.059.045v.436c0 .121-.059.178-.193.178-.646.03-.782.095-1.023.439-.12.186-.375.589-.646 1.039l-2.301 4.273-.065.135 2.792 5.712.17.048 4.396-10.438c.154-.422.129-.722-.064-.895-.197-.172-.346-.273-.857-.295l-.42-.016c-.061 0-.105-.014-.152-.045-.043-.029-.072-.075-.072-.119v-.436l.059-.045h4.961l.041.045v.437c0 .119-.074.18-.209.18-.648.03-1.127.18-1.443.421-.314.255-.557.616-.736 1.067 0 0-4.043 9.258-5.426 12.339-.525 1.007-1.053.917-1.503-.031-.571-1.171-1.773-3.786-2.646-5.71l.053-.036z"
      />
    </IconBox>
  ),
  google: (
    <IconBox bg="#fff" pad={4} viewBox="0 0 24 24">
      <path fill="#4285F4" d="M23.5 12.27c0-.85-.08-1.67-.22-2.45H12v4.64h6.45a5.52 5.52 0 0 1-2.39 3.62v3h3.87c2.26-2.08 3.57-5.15 3.57-8.81Z" />
      <path fill="#34A853" d="M12 24c3.24 0 5.96-1.07 7.94-2.9l-3.87-3c-1.08.72-2.45 1.15-4.07 1.15-3.13 0-5.78-2.11-6.73-4.95H1.27v3.1A12 12 0 0 0 12 24Z" />
      <path fill="#FBBC05" d="M5.27 14.3a7.2 7.2 0 0 1 0-4.6V6.6h-4a12 12 0 0 0 0 10.8l4-3.1Z" />
      <path fill="#EA4335" d="M12 4.75c1.76 0 3.34.6 4.59 1.8l3.43-3.43A11.5 11.5 0 0 0 12 0 12 12 0 0 0 1.27 6.6l4 3.1C6.22 6.86 8.87 4.75 12 4.75Z" />
    </IconBox>
  ),
  airbnb: (
    <IconBox bg="#fff" pad={4} viewBox="0 0 1991.3 2143.2">
      <path
        fill="#e0565b"
        d="m1851.6 1735.6c-15 111.6-90.1 208.1-195.2 251-51.5 21.4-107.3 27.9-163.1 21.4-53.6-6.4-107.3-23.6-163-55.7-77.2-43-154.5-109.4-244.6-208.1 141.6-173.8 227.4-332.5 259.6-474.1 15-66.5 17.2-126.6 10.7-182.4-8.6-53.6-27.9-103-57.9-145.9-66.5-96.5-178.1-152.3-302.5-152.3s-236 57.9-302.5 152.3c-30 42.9-49.3 92.3-57.9 145.9-8.6 55.8-6.4 118 10.7 182.4 32.2 141.6 120.1 302.5 259.6 476.2-88 98.7-167.3 165.2-244.6 208.1-55.8 32.2-109.4 49.4-163 55.8-55.3 6.2-111.2-1.2-163-21.4-105.1-42.9-180.2-139.5-195.2-251-6.4-53.6-2.1-107.2 19.3-167.3 6.4-21.5 17.2-42.9 27.9-68.6 15-34.3 32.2-70.8 49.3-107.3l2.2-4.3c148-319.7 306.8-645.8 472-963.3l6.4-12.9c17.2-32.1 34.3-66.5 51.5-98.7 17.2-34.3 36.5-66.5 60.1-94.4 45.1-51.5 105.1-79.4 171.6-79.4s126.6 27.9 171.6 79.4c23.6 27.9 42.9 60.1 60.1 94.4 17.2 32.2 34.3 66.5 51.5 98.6l6.5 12.9c163 319.6 321.8 645.7 469.8 965.4v2.1c17.2 34.3 32.2 73 49.3 107.3 10.7 25.8 21.5 47.2 27.9 68.6 17.1 55.9 23.5 109.5 14.9 165.3z"
      />
    </IconBox>
  ),
  booking: (
    <IconBox bg="#fff" pad={0} viewBox="0 0 24 24">
      <path
        fill="#003A9A"
        d="M24 0H0v24h24ZM8.575 6.563h2.658c2.108 0 3.473 1.15 3.473 2.898 0 1.15-.575 1.82-.91 2.108l-.287.263.335.192c.815.479 1.318 1.389 1.318 2.395 0 1.988-1.51 3.257-3.857 3.257H7.449V7.713c0-.623.503-1.126 1.126-1.15zm1.7 1.868c-.479.024-.694.264-.694.79v1.893h1.676c.958 0 1.294-.743 1.294-1.365 0-.815-.503-1.318-1.318-1.318zm-.096 4.36c-.407.071-.598.31-.598.79v2.251h1.868c.934 0 1.509-.55 1.509-1.533 0-.934-.599-1.509-1.51-1.509zm7.737 2.394c.743 0 1.341.599 1.341 1.342a1.34 1.34 0 0 1-1.341 1.341 1.355 1.355 0 0 1-1.341-1.341c0-.743.598-1.342 1.34-1.342z"
      />
    </IconBox>
  ),
};

const ALL_SOURCES = [
  {
    name: "Notion",
    title: "Offsite plan – shortlist and budget",
    href: "https://www.notion.so",
    icon: ICONS.notion,
    snippet: "Shortlist: Alfama, Baixa, LX Factory. Budget €4,500 for three nights, 12 people.",
  },
  {
    name: "Slack",
    title: "#team-offsite – who can make which dates",
    href: "https://slack.com",
    icon: ICONS.slack,
    snippet: '14–16 May works for everyone. Jonas: "I can only fly in on the 15th."',
  },
  {
    name: "Wikipedia",
    title: "Alfama – the oldest district of Lisbon",
    href: "https://en.wikipedia.org/wiki/Alfama",
    icon: ICONS.wikipedia,
    snippet: "Alfama is the oldest district of Lisbon, spreading on the slope between the castle and river.",
  },
  {
    name: "Google Flights",
    title: "BER and MUC → LIS, Thursday 14 May",
    href: "https://www.google.com/travel/flights",
    icon: ICONS.google,
    snippet: "Direct flights from Berlin and Munich. Round trip from €184.",
  },
  {
    name: "Airbnb",
    title: "Two linked houses in Alfama, sleeps 14",
    href: "https://www.airbnb.com",
    icon: ICONS.airbnb,
    snippet: "€2,880 for 3 nights · 7 bedrooms · rooftop terrace with river view.",
  },
  {
    name: "Booking.com",
    title: "Hotels in Baixa for 12 guests",
    href: "https://www.booking.com",
    icon: ICONS.booking,
    snippet: "Best match: Hotel Baixa Lisboa, 12 rooms, €3,640 for 3 nights.",
  },
];

const PRESETS = {
  offsite: {
    question: "Where should we hold the team offsite in Lisbon?",
    sources: ALL_SOURCES,
    answer: `**Alfama** is the best fit for the 12-person offsite: walkable, quiet in the mornings and inside the budget you set [1][3].

- **Dates:** 14–16 May works for everyone, Jonas joins on day two [2].
- **Stay:** two linked houses in Alfama come to €2,880 for three nights, about 20% less than the hotel [5][6].
- **Flights:** direct flights from Berlin and Munich land before 10:30, so day one can start after lunch [4].

Book the houses this week – only one May weekend is still free [5].`,
    followUps: ["Compare the houses with the hotel", "Draft a three-day agenda"],
  },
  compact: {
    question: "Where should we hold the team offsite in Lisbon?",
    sources: ALL_SOURCES.slice(0, 3),
    answer: `**Alfama** is the best fit for the 12-person offsite: walkable, quiet in the mornings and inside the budget you set [1][3].

- **Dates:** 14–16 May works for everyone, Jonas joins on day two [2].`,
    followUps: [],
  },
};

export const freezeCss = `
  .ui-ans, .ui-ans *, .ui-ans *::before, .ui-ans *::after {
    transition: none !important;
  }
  .ui-ans__card {
    height: auto !important;
  }
  .ui-ans__source, .ui-ans__label-text, .ui-ans__w, .ui-ans__cite,
  .ui-ans__follow-label, .ui-ans__follow-item, .ui-ans__action,
  .ui-ans__status, .ui-ans__stop, .ui-ans__pop {
    animation: none !important;
  }
  .ui-ans__eyes, .ui-ans__eye, .ui-ans__caret, .ui-ans__shimmer::after {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
`;

function AiAnswerCell({ props }) {
  const hostRef = useRef(null);
  const preset = PRESETS[props.preset ?? "offsite"];

  useEffect(() => {
    if (!props.pin_feedback) return;
    const token = {};
    pendingFeedbackClicks.add(token);
    let active = true;
    const poll = () => {
      if (!active) return;
      const root = hostRef.current;
      const sel =
        props.pin_feedback === "down"
          ? '.ui-ans__action[aria-label="Bad answer"]'
          : '.ui-ans__action[aria-label="Good answer"]';
      const btn = root?.querySelector(sel);
      if (btn) {
        flushSync(() => btn.click());
        pendingFeedbackClicks.delete(token);
      } else {
        realRaf(poll);
      }
    };
    realRaf(poll);
    return () => {
      active = false;
      pendingFeedbackClicks.delete(token);
    };
  }, []);

  return (
    <div ref={hostRef} style={{ width: props.width ?? 580 }}>
      <AIAnswer
        question={preset.question}
        sources={preset.sources}
        answer={preset.answer}
        followUps={preset.followUps}
        framed={Boolean(props.framed)}
        streaming={Boolean(props.streaming)}
        animate={false}
      />
    </div>
  );
}

export default function cell(props) {
  return <AiAnswerCell props={props} />;
}
