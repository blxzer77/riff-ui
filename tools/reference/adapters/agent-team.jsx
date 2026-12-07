import { AgentTeam } from "@riff/component";

// Force prefers-reduced-motion so AgentTeam mounts directly into its complete
// finished "team" scene (full prompt, halo, dashed curves, 3 agents, role+tool pills).
if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
  const origMatchMedia = window.matchMedia.bind(window);
  window.matchMedia = (query) => {
    if (typeof query === "string" && query.includes("prefers-reduced-motion")) {
      return {
        matches: true,
        media: query,
        onchange: null,
        addListener() {},
        removeListener() {},
        addEventListener() {},
        removeEventListener() {},
        dispatchEvent() {
          return false;
        },
      };
    }
    return origMatchMedia(query);
  };
}

const SAMPLE_PHOTO =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAFAAAABQCAYAAACOEfKtAAACc0lEQVR42u2b2U7bQBSGj1OeplelQCmoZW8RQlEU0jghZithp4HEIMQjINRCxb4EiAOkIaxCXFVAgcfgYUgvIsRtiO1Z7P+XfOeRZz6d499zzlh5O/OY99ATeSgv5PVG0Hm9zA0ypTJSAAEAARAAXSuYCCIQAAEQACEAhAsjAgEQAkAAhIkgAiEABEAALE1zU1+Lvnfx1zkAPuun3vLqMYkpPxERLS+cutuFF/RmU+NjeoAzQIWI1/Vbb7JkEeP6N25r4AZwKdFoaSSMJoLuAbgSb7AlnYbjqvMBrk3W2/pOGpwMMV2PM78DFZYmwlAbsTomz4nGwtiJyBKFAAiAACg1QBRUEYFIYQAEQAAEQFe48EjygclzdpJZuLA8xQTG5ayx3XtbF7S9e+T8guqPvTtb4G3u5dxT0p9I/bMU3nrq2F09EVKI4satJfBWjROOTSXO0o0bU+OXDb59YSFceDp9TR7K03zPl6LHLKbPC7+dcp6/UJ8xs/t/i/9fWJB5i3G0o6ul9BQ+cGkKL2nWNNZjXS9HOzYPcxwAMtaaZl9feFhTC1u5Qwdu5bYin5ktKqoV2ppGJuOMrVwy8onLa6I3EpH7ZEIqXMvdoLo7NSIi+pPdlysC0+EaoQo0neFuebZyB6GPQla5QqEe8bdyGbVa6FJhUO0VN4Wz6gcp6q0BtU+8FM4Fq0gm+YPfcT7QtBRBUvgkUCklP1+gn38Kn3VUSB2E3o6o3AVV2WUqAi/87x0Bod0/ABPhZSglR+Clr9xR/Np8g4hAHlEIE+FhIlfed46E0eodQgqzTmMABEAAlBogXNikEIFIYQAEQACESgb4H8ajwV1bpLGQAAAAAElFTkSuQmCC";

export const freezeCss = `
  .ui-at *,
  .ui-at *::before,
  .ui-at *::after {
    animation-play-state: paused !important;
    animation-delay: -@@FREEZE_MS@@ms !important;
  }
`;

export default function cell(props) {
  const members = (props.members ?? []).map((m) => ({
    role: m.role,
    avatar: SAMPLE_PHOTO,
    tools: m.tools ?? [],
  }));
  return (
    <div style={{ width: props.width ?? 480 }}>
      <AgentTeam
        prompt={props.prompt}
        members={members.length === 3 ? members : undefined}
        label={props.label}
      />
    </div>
  );
}
