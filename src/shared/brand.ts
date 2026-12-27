/** Branding — rename here, in src-tauri/tauri.conf.json and src-tauri/src/lib.rs. */
export const APP_NAME = "OurSnip";
export const AUTHOR = "Rakibul Hashan Rabbi";

const icon = (body: string): string =>
  `<svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;

export const SUPPORT_LINKS = [
  {
    label: "Buy me a coffee",
    url: "https://www.buymeacoffee.com/rakibulhashanrabbi",
    icon: icon('<path d="M4 9h13v6a5 5 0 01-5 5H9a5 5 0 01-5-5z"/><path d="M17 10h1.5a2.5 2.5 0 010 5H17"/><path d="M8 3v2.5M12.5 3v2.5"/>'),
    primary: true,
  },
  {
    label: "Website",
    url: "https://rakibulhashanrabbi.com/",
    icon: icon('<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>'),
    primary: false,
  },
  {
    label: "LinkedIn",
    url: "https://www.linkedin.com/in/rakibulhashanrabbi/",
    icon: icon('<path d="M6 10v8M6 6v.01M11 18v-8M11 13.5a3.5 3.5 0 017 0V18"/>'),
    primary: false,
  },
  {
    label: "Facebook",
    url: "https://www.facebook.com/rakibulhashanrabbi/",
    icon: icon('<path d="M16 4h-1.5A3.5 3.5 0 0011 7.5V20M7.5 12H15"/>'),
    primary: false,
  },
] as const;
