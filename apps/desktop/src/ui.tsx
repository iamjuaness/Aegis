// Shared pieces of the interface. A state is always an icon and a word, never a color alone.
import type { ReactNode } from "react";
import { fmtBytes, fmtNum } from "./i18n";
import type { Category, Safety } from "./ipc";
import { useStore, useT } from "./store";

// Windows canonical paths start with \\?\. Do not show this prefix to the user.
export const plain = (p: string) => p.replace(/^\\\\\?\\/, "");

/** SQLite stores UTC as "YYYY-MM-DD HH:MM:SS": show it in local time. */
export const when = (s: string, lang: string) => new Date(`${s.replace(" ", "T")}Z`).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" });

export const useFormat = () => {
  const { lang } = useT();
  return { b: (n: number) => fmtBytes(n, lang), n: (x: number) => fmtNum(x, lang) };
};

/** The color of a file category. The same category has the same color in each view. */
export const catColor = (c: Category) => `var(--c-${c})`;
export const catInk = (c: Category) => (c === "documents" || c === "system" ? "light-dark(#fff, #111)" : "#111");
/** Order of the colors that stays readable with color blindness when two of them touch. */
export const CAT_ORDER: Category[] = ["images", "executables", "code", "archives", "audio", "documents", "system", "video", "other"];

export type Tone = "ok" | "warn" | "bad" | "info" | "off";
const ICON: Record<Tone, string> = {
  ok: "M5 12.5l4.5 4.5L19 7.5",
  warn: "M12 8v5M12 16.5v.01M12 3.5l9 16H3z",
  bad: "M7 7l10 10M17 7L7 17",
  info: "M12 11v5.5M12 7.5v.01M12 21a9 9 0 100-18 9 9 0 000 18z",
  off: "M7 11V8a5 5 0 0110 0v3M5 11h14v9H5z",
};

export function Badge({ tone, children, title }: { tone: Tone; children: ReactNode; title?: string }) {
  return (
    <span className={`badge ${tone}`} title={title}>
      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
        <path d={ICON[tone]} />
      </svg>
      {children}
    </span>
  );
}

export const SAFETY_TONE: Record<Safety, Tone> = { Safe: "ok", Conditional: "info", Review: "warn", Protected: "off", Forbidden: "bad" };

export function Stat({ label, value, hint, tone }: { label: string; value: string; hint?: string; tone?: "accent" }) {
  return (
    <div className={`stat ${tone ?? ""}`}>
      <span>{label}</span>
      <strong>{value}</strong>
      {hint && <small>{hint}</small>}
    </div>
  );
}

/** What a view shows when there is no data: why, and what the user can do. */
export function Empty({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="empty">
      <strong>{title}</strong>
      {children}
    </div>
  );
}

export function Head({ title, hint, children }: { title: string; hint?: string; children?: ReactNode }) {
  return (
    <header className="head">
      <div>
        <h2>{title}</h2>
        {hint && <p className="muted">{hint}</p>}
      </div>
      {children && <div className="actions">{children}</div>}
    </header>
  );
}

/** Progress and result of the deletion of quarantines. It can run while the user is elsewhere. */
export function PurgeStatus() {
  const { t } = useT();
  const { b, n } = useFormat();
  const h = t.quarantine;
  const { purging: p, purged } = useStore();
  if (p)
    return (
      <div className="card" role="status">
        <strong>{h.purging(p.index + 1, p.count)}</strong>
        <progress max={p.totalBytes || 1} value={p.bytes} aria-label={h.purging(p.index + 1, p.count)} />
        <div>{h.purgeCount(b(p.bytes), b(p.totalBytes), n(p.files), n(p.totalFiles))}</div>
        <div className="muted cut">{plain(p.target)}</div>
        <div className="muted">{h.purgeHint}</div>
      </div>
    );
  if (!purged) return null;
  return (
    <div className="card" role="status">
      <strong>{h.purgeDone(b(purged.bytes), n(purged.files))}</strong>
      {purged.failed > 0 && <div className="warn">{h.purgeFailed(n(purged.failed))}</div>}
      {purged.error && <div className="warn">{purged.error}</div>}
    </div>
  );
}
