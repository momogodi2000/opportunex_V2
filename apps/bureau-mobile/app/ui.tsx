"use client";

import { createContext, CSSProperties, ReactNode, useContext, useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import type fr from "../lib/fr.json";

export type Key = keyof typeof fr;
export type Lang = "fr" | "en";

export type Item = {
  id: number; url: string; title: string; organisation: string; body: string;
  deadline: string | null; days_left: number | null; expired: boolean; checked_at: number;
  category: string | null; tracked: string | null;
};

type Api = {
  lang: Lang;
  t: (key: Key, values?: Record<string, string | number>) => string;
  /** Exécute une commande du moteur et affiche son échec réel. */
  run: (work: () => Promise<void>) => Promise<void>;
  busy: boolean;
  say: (key: Key, values?: Record<string, string | number>) => void;
};
export const Context = createContext<Api | null>(null);
export const useApp = () => useContext(Context)!;

/** Fondu entre deux états ; sans effet là où l'API manque ou si le mouvement est réduit. */
export function transition(change: () => void) {
  const doc = document as Document & { startViewTransition?: (cb: () => void) => { ready: Promise<void> } };
  if (!doc.startViewTransition || window.matchMedia("(prefers-reduced-motion: reduce)").matches || document.documentElement.hasAttribute("data-still")) change();
  else {
    // Une fenêtre qui n'est pas dessinée (réduite, couverte) peut ne jamais lancer le fondu :
    // le changement ne doit pas en dépendre.
    let done = false;
    const once = () => {
      if (!done) {
        done = true;
        change();
      }
    };
    window.setTimeout(once, 300);
    // Un fondu remplacé par le suivant refuse sa promesse : le changement, lui, est appliqué.
    doc.startViewTransition(() => flushSync(once)).ready.catch(() => {});
  }
}

const PATHS = {
  freelance: "M4 8h16v11H4zM9 8V5h6v3M4 13h16",
  safety: "M12 3l8 3v5c0 5-3.5 8-8 10-4.5-2-8-5-8-10V6zM8.5 12l2.5 2.5 4.5-5",
  support: "M12 20s-7-4.5-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.5-7 10-7 10z",
  watch: "M6 16V11a6 6 0 0 1 12 0v5l2 2H4zM10 21h4",
  letters: "M4 6h16v12H4zM4 7l8 6 8-6",
  interview: "M9 4h6v9H9zM6 11a6 6 0 0 0 12 0M12 17v3",
  stats: "M12 3a9 9 0 1 0 9 9h-9zM15 3v6h6",
  agenda: "M5 6h14v14H5zM5 10h14M9 3v5M15 3v5",
  documents: "M4 6h6l2 2h8v11H4zM4 11h16",
  desk: "M6 4h12v16H6zM9 8h6M9 12h6M9 16h3",
  growth: "M5 19h14M7 19v-5M12 19V9M17 19V5",
  projects: "M4 8h16v11H4zM9 8V5h6v3M4 13h16",
  home: "M4 11.5 12 5l8 6.500V20h-5v-5H9v5H4z",
  explore: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zm5 12 4.500 4.500",
  tracking: "M5 4v16M12 4v10M19 4v13",
  verify: "M12 3 5 6v6c0 4.500 3 7.500 7 9 4-1.500 7-4.500 7-9V6zm-3.500 9 2.500 2.500 4.500-5",
  career: "M4 20 10 9l4 6 6-11M15 4h5v5",
  cv: "M7 3h7l5 5v13H7zM14 3v5h5M10 13h6M10 17h6",
  sources: "M5 19h.01M4 11a9 9 0 0 1 9 9M4 4a16 16 0 0 1 16 16",
  profile: "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21c1-4.500 4-6 8-6s7 1.500 8 6",
  settings: "M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4",
  lock: "M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3",
  close: "M6 6l12 12M18 6 6 18",
  plus: "M12 5v14M5 12h14",
  out: "M14 5h5v5M19 5l-8 8M17 14v5H5V7h5",
  refresh: "M20 11a8 8 0 1 0-2 6M20 4v7h-7",
} as const;
export type IconName = keyof typeof PATHS;

export function Icon({ name }: { name: IconName }) {
  return (
    <svg className="icon" viewBox="0 0 24 24" aria-hidden="true">
      <path d={PATHS[name]} />
    </svg>
  );
}

/** Les barres montantes du logo : le seul instrument de mesure de l'application. */
export function Bars({ value, label, tone = "rise", big }: { value: number; label: string; tone?: "rise" | "danger"; big?: boolean }) {
  return (
    <span className={`bars ${tone}${big ? " big" : ""}`} role="meter" aria-label={label}
      aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(value)}>
      {[0, 1, 2, 3, 4].map((i) => (
        <i key={i} className={value > i * 20 ? "on" : ""} style={{ "--i": i } as CSSProperties} />
      ))}
    </span>
  );
}

export function Deadline({ item }: { item: Item }) {
  const { t, lang } = useApp();
  if (!item.deadline) return <span className="pill">{t("noDeadline")}</span>;
  const days = item.days_left ?? 0;
  const day = new Date(`${item.deadline}T12:00:00`).toLocaleDateString(lang === "fr" ? "fr-FR" : "en-GB", {
    day: "numeric", month: "short", year: "numeric",
  });
  if (item.expired || days < 0) return <span className="pill past">{t("expiredOn", { date: day })}</span>;
  return (
    <span className={`pill ${days <= 14 ? "soon" : "open"}`} title={day}>
      {days === 0 ? t("closesToday") : t("daysLeft", { days, date: day })}
    </span>
  );
}

export function Empty({ title, text, children }: { title: string; text: string; children?: ReactNode }) {
  return (
    <div className="empty">
      <svg viewBox="0 0 120 90" aria-hidden="true">
        <circle cx="50" cy="42" r="30" />
        <path d="M20 42h60M50 12c-16 16-16 44 0 60M50 12c16 16 16 44 0 60M72 64l18 18" />
      </svg>
      <h2>{title}</h2>
      <p>{text}</p>
      {children}
    </div>
  );
}

export type Mark = { id: number; score: number; eligibility: "Compatible" | "AVerifier" | "CritereNonRempli" };

export function Rows({ items, open, picked, marks }: {
  items: Item[]; open: (item: Item) => void; picked?: number[]; marks?: Map<number, Mark>;
}) {
  const { t } = useApp();
  return (
    <ul className="rows">
      {items.map((item, i) => (
        <li key={item.id} style={{ "--i": Math.min(i, 8) } as CSSProperties}>
          <button type="button" aria-pressed={picked?.includes(item.id)} onClick={() => open(item)}>
            <span className="row-title">{item.title}</span>
            <span className="row-meta">{item.organisation || new URL(item.url).hostname}</span>
            <Deadline item={item} />
            {marks?.get(item.id) && (
              <span className="pill">{t("markScore", { score: marks.get(item.id)!.score })} · {t(`fit_${marks.get(item.id)!.eligibility}` as Key)}</span>
            )}
          </button>
        </li>
      ))}
    </ul>
  );
}

/** Panneau latéral modal : Échap ferme, le focus revient d'où il venait. */
export function Drawer({ title, close, children }: { title: string; close: () => void; children: ReactNode }) {
  const { t } = useApp();
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog ref={ref} className="drawer" aria-label={title} onClose={close}
      onClick={(e) => e.target === ref.current && close()}>
      <div className="drawer-body">
        <button type="button" className="ghost icon-only" onClick={close} aria-label={t("closeButton")}>
          <Icon name="close" />
        </button>
        {children}
      </div>
    </dialog>
  );
}
