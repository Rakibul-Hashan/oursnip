import { ICONS } from "./icons";

/** Branding — rename here, in src-tauri/tauri.conf.json and src-tauri/src/lib.rs. */
export const APP_NAME = "OurSnip";
export const AUTHOR = "Rakibul Hashan Rabbi";

/** Solid letter marks for the social links. */
const letter = (d: string): string => `<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path fill="currentColor" d="${d}"/></svg>`;

export const SUPPORT_LINKS = [
  {
    label: "Buy me a coffee",
    url: "https://www.buymeacoffee.com/rakibulhashanrabbi",
    icon: ICONS.coffee,
    primary: true,
  },
  {
    label: "Website",
    url: "https://rakibulhashanrabbi.com/",
    icon: ICONS.globe,
    primary: false,
  },
  {
    label: "LinkedIn",
    url: "https://www.linkedin.com/in/rakibulhashanrabbi/",
    icon: letter("M4.5 9.500h3.400V20H4.500zM6.2 4a2 2 0 110 4 2 2 0 010-4zM10 9.500h3.200v1.500c.6-1 1.8-1.8 3.5-1.8 3 0 4 1.9 4 4.800v6h-3.400v-5.400c0-1.5-.4-2.5-1.8-2.5-1.5 0-2.1 1.1-2.1 2.600V20H10z"),
    primary: false,
  },
  {
    label: "Facebook",
    url: "https://www.facebook.com/rakibulhashanrabbi/",
    icon: letter("M13.8 21v-8h2.800l.4-3.200h-3.200v-2c0-1 .3-1.6 1.7-1.600H17V3.300C16.7 3.2 15.7 3 14.6 3c-2.5 0-4.2 1.5-4.2 4.300v2.500H7.600V13h2.800v8z"),
    primary: false,
  },
] as const;
