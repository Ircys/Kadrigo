/** Drawn on a 24 by 24 grid, in the color of the text around them. */
const SHAPES = {
  trim: <><circle cx="6" cy="6" r="3" /><circle cx="6" cy="18" r="3" /><path d="M8.1 8.1 20 20M8.1 15.9 20 4M12 12l2 2" /></>,
  search: <><circle cx="11" cy="11" r="7" /><path d="m20 20-4-4" /></>,
  again: <path d="M20 11a8 8 0 1 0-2.3 6.3M20 4v7h-7" />,
  retouch: <path d="m13 6 5 5M4 20l1-5L15.5 4.5a2.1 2.1 0 0 1 3 0l1 1a2.1 2.1 0 0 1 0 3L9 19z" />,
  clean: <path d="M11 4H5a1 1 0 0 0-1 1v6l9 9 7-7zM8 8v.1M15 4l5 5M20 4l-5 5" />,
  undo: <path d="M4 9h10a5.5 5.5 0 0 1 0 11H9M8 5 4 9l4 4" />,
  more: <path d="M5 12v.1M12 12v.1M19 12v.1" strokeWidth="2.8" />,
  download: <path d="M12 4v11M8 11.5l4 4 4-4M4 14v5a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-5" />,
  minus: <path d="M5 12h14" />,
  plus: <path d="M5 12h14M12 5v14" />,
  copy: <><rect x="9" y="9" width="11" height="11" rx="2" /><path d="M5 15H4V4h11v1" /></>,
  play: <path d="M7 4.5v15l12-7.5z" fill="currentColor" />,
  pause: <path d="M8 5v14M16 5v14" strokeWidth="3.5" />,
  back: <path d="m14 6-6 6 6 6" />,
  forward: <path d="m10 6 6 6-6 6" />,
  home: <path d="M4 11 12 4l8 7v9h-5.5v-6h-5v6H4z" />,
  folder: <path d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2.5 3h8A1.5 1.5 0 0 1 21 9.5v8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z" />,
  history: <><circle cx="12" cy="12" r="8.5" /><path d="M12 7.5V12l3 2" /></>,
  agency: <path d="M12 15V4M8 7.5 12 3.5l4 4M4 14v5a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-5" />,
  key: <><circle cx="8" cy="15" r="4" /><path d="M11 12 20 3.5M16 7.5l3 3" /></>,
  guide: <><circle cx="12" cy="12" r="8.5" /><path d="M9.8 9.6a2.3 2.3 0 1 1 3.3 2.1c-.7.4-1.1.9-1.1 1.7M12 16.3v.1" /></>,
  settings: <><circle cx="12" cy="12" r="3" /><path d="M10.5 5.6L10.7 3.1L13.3 3.1L13.5 5.6L15.5 6.4L17.4 4.8L19.2 6.6L17.6 8.5L18.4 10.5L20.9 10.7L20.9 13.3L18.4 13.5L17.6 15.5L19.2 17.4L17.4 19.2L15.5 17.6L13.5 18.4L13.3 20.9L10.7 20.9L10.5 18.4L8.5 17.6L6.6 19.2L4.8 17.4L6.4 15.5L5.6 13.5L3.1 13.3L3.1 10.7L5.6 10.5L6.4 8.5L4.8 6.6L6.6 4.8L8.5 6.4z" /></>,
  heart: <path d="M12 20s-7.5-4.6-7.5-10A4.2 4.2 0 0 1 12 7.4 4.2 4.2 0 0 1 19.5 10c0 5.4-7.5 10-7.5 10z" />,
  talk: <path d="M4 5.5h16v11h-8.5L7 20v-3.5H4z" />,
  check: <path d="m5 12.5 4.5 4.5L19 7.5" />,
  alert: <path d="M12 7v6M12 16.5v.1" strokeWidth="2.6" />,
  leave: <><circle cx="12" cy="12" r="8.5" /><path d="M6 18 18 6" /></>,
  close: <path d="M6 6l12 12M18 6 6 18" />,
};

export type IconName = keyof typeof SHAPES;

export function Icon({ name }: { name: IconName }) {
  return (
    <svg className="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {SHAPES[name]}
    </svg>
  );
}

/** The same drawing as in assets/icon.svg, without its background. */
export function Logo() {
  return (
    <svg className="logo" viewBox="88 88 336 336" fill="none" strokeLinejoin="round" aria-hidden="true">
      <path stroke="currentColor" strokeWidth="28" strokeLinecap="round" d="M108 184v-76h76M328 108h76v76M404 328v76h-76M184 404h-76v-76" />
      <path stroke="var(--accent)" strokeWidth="50" d="M206 158v196M332 158 206 272M242 240l96 114" />
    </svg>
  );
}
