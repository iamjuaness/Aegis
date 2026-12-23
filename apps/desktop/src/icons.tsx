import type { View } from "./store";

const P: Record<string, string> = {
  dashboard: "M3 3h7v9H3zM14 3h7v5h-7zM14 12h7v9h-7zM3 16h7v5H3z",
  scan: "M4 14h16v6H4zM4 14l3-10h10l3 10M16.5 17v.01",
  apps: "M3 5h18v14H3zM3 9.5h18M6 7.2v.01M8.8 7.2v.01M7 13h4v3H7z",
  cleanup: "M20 4l-6.5 6.5M9.5 9l5.5 5.5M9.5 9C7 9 5 11 3 16l5 5c5-2 7-4 7-6.5M6 13.5l1.5 1.5M10 17.5l-1 1",
  quarantine: "M3 8h18v12H3zM3 8l2.5-4h13L21 8M9.5 12.5h5",
  tools: "M14.7 6.3a4 4 0 00-5 5L3 18v3h3l6.7-6.7a4 4 0 005-5l-2.4 2.4-2.6-.6-.6-2.6z",
  insights: "M3 20h18M6 16v-5M11 16V6M16 16v-8M21 16v-3",
  history: "M3 12a9 9 0 109-9 9 9 0 00-6.4 2.6L3 8M3 3v5h5M12 7v5l3 2",
  settings: "M12 15a3 3 0 100-6 3 3 0 000 6zM19.4 15a1.7 1.7 0 00.3 1.8l.1.1a2 2 0 11-2.8 2.8l-.1-.1a1.7 1.7 0 00-1.8-.3 1.7 1.7 0 00-1 1.5V21a2 2 0 11-4 0v-.1a1.7 1.7 0 00-1.1-1.5 1.7 1.7 0 00-1.8.3l-.1.1a2 2 0 11-2.8-2.8l.1-.1a1.7 1.7 0 00.3-1.8 1.7 1.7 0 00-1.5-1H3a2 2 0 110-4h.1a1.7 1.7 0 001.5-1.1 1.7 1.7 0 00-.3-1.8l-.1-.1a2 2 0 112.8-2.8l.1.1a1.7 1.7 0 001.8.3H9a1.7 1.7 0 001-1.5V3a2 2 0 114 0v.1a1.7 1.7 0 001 1.5 1.7 1.7 0 001.8-.3l.1-.1a2 2 0 112.8 2.8l-.1.1a1.7 1.7 0 00-.3 1.8V9a1.7 1.7 0 001.5 1H21a2 2 0 110 4h-.1a1.7 1.7 0 00-1.5 1z",
};

export function NavIcon({ view }: { view: View }) {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d={P[view]} />
    </svg>
  );
}

export function Logo() {
  return (
    <svg width="26" height="26" viewBox="0 0 24 24" fill="currentColor" aria-hidden>
      <path d="M12 2l8 3v6c0 5-3.4 9.2-8 11-4.6-1.8-8-6-8-11V5z" opacity="0.18" />
      <path d="M12 2l8 3v6c0 5-3.4 9.2-8 11-4.6-1.8-8-6-8-11V5zm0 2.1L6 6.4V11c0 3.9 2.5 7.2 6 8.8 3.5-1.6 6-4.9 6-8.8V6.4z" />
      <path d="M9 11.5l2.2 2.2L15.5 9.4" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
