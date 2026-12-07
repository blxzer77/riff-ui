// Maps a stories/profile-menu.json cell to riff-uiux's <ProfileMenu>.

import {
  AppsIcon,
  DocsIcon,
  LanguageIcon,
  LogoutIcon,
  ProfileMenu,
  SettingsIcon,
} from "@riff/component";
import { Icon } from "@riff/gallery";

const SAMPLE_PHOTO =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAFAAAABQCAYAAACOEfKtAAACc0lEQVR42u2b2U7bQBSGj1OeplelQCmoZW8RQlEU0jghZithp4HEIMQjINRCxb4EiAOkIaxCXFVAgcfgYUgvIsRtiO1Z7P+XfOeRZz6d499zzlh5O/OY99ATeSgv5PVG0Hm9zA0ypTJSAAEAARAAXSuYCCIQAAEQACEAhAsjAgEQAkAAhIkgAiEABEAALE1zU1+Lvnfx1zkAPuun3vLqMYkpPxERLS+cutuFF/RmU+NjeoAzQIWI1/Vbb7JkEeP6N25r4AZwKdFoaSSMJoLuAbgSb7AlnYbjqvMBrk3W2/pOGpwMMV2PM78DFZYmwlAbsTomz4nGwtiJyBKFAAiAACg1QBRUEYFIYQAEQAAEQFe48EjygclzdpJZuLA8xQTG5ayx3XtbF7S9e+T8guqPvTtb4G3u5dxT0p9I/bMU3nrq2F09EVKI4satJfBWjROOTSXO0o0bU+OXDb59YSFceDp9TR7K03zPl6LHLKbPC7+dcp6/UJ8xs/t/i/9fWJB5i3G0o6ul9BQ+cGkKL2nWNNZjXS9HOzYPcxwAMtaaZl9feFhTC1u5Qwdu5bYin5ktKqoV2ppGJuOMrVwy8onLa6I3EpH7ZEIqXMvdoLo7NSIi+pPdlysC0+EaoQo0neFuebZyB6GPQla5QqEe8bdyGbVa6FJhUO0VN4Wz6gcp6q0BtU+8FM4Fq0gm+YPfcT7QtBRBUvgkUCklP1+gn38Kn3VUSB2E3o6o3AVV2WUqAi/87x0Bod0/ABPhZSglR+Clr9xR/Np8g4hAHlEIE+FhIlfed46E0eodQgqzTmMABEAAlBogXNikEIFIYQAEQACESgb4H8ajwV1bpLGQAAAAAElFTkSuQmCC";

export const freezeCss = `
  .ui-pm__fill { scale: 1 1 !important; transition: none !important; }
  .ui-pm__item, .ui-pm__icon, .ui-pm__next, .ui-pm__next svg { transition: none !important; }
`;

const BUILTINS = {
  settings: SettingsIcon,
  language: LanguageIcon,
  docs: DocsIcon,
  apps: AppsIcon,
  logout: LogoutIcon,
};

function renderIcon(name) {
  if (!name) return undefined;
  const Builtin = BUILTINS[name];
  if (Builtin) return <Builtin />;
  return <Icon name={name} size={20} />;
}

export default function cell({ width, name, email, photo, items, setup }) {
  const mappedItems = items
    ? items.map((item) => ({
        id: item.id,
        label: item.label,
        icon: renderIcon(item.icon),
        badge: item.badge,
      }))
    : undefined;

  const avatar = photo ? <img src={SAMPLE_PHOTO} alt={name} /> : undefined;

  const el = (
    <ProfileMenu
      name={name}
      email={email}
      avatar={avatar}
      items={mappedItems}
      setup={setup}
    />
  );

  return width ? <div style={{ width }}>{el}</div> : el;
}
