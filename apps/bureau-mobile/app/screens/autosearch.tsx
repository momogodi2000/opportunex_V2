"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { Page } from "../shell";
import { Item, transition, useApp } from "../ui";
import Detail from "./detail";

type View = {
  enabled: boolean; every_hours: number; min_score: number; next_run: number; last_run: number;
  last_read: number; last_failed: number; last_found: number; feeds: number; goals: number;
  matches: (Item & { score: number | null })[];
};

/** Recherche automatique : un réglage, puis les annonces qui répondent aux objectifs du profil. */
export default function AutoSearch({ go }: { go: (page: Page) => void }) {
  const { t, run, busy, say, lang } = useApp();
  const [view, setView] = useState<View | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [shown, setShown] = useState(8);
  const when = (at: number) => new Date(at * 1000).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" });
  const load = async () => {
    const next = await invoke<View>("autopilot_view");
    transition(() => setView(next));
  };
  useEffect(() => void run(load), []);
  if (!view) return null;

  const save = (changes: Partial<View>) => void run(async () => {
    const next = { ...view, ...changes };
    await invoke("autopilot_save", { enabled: next.enabled, everyHours: next.every_hours, minScore: next.min_score });
    await load();
  });

  return (
    <section className="panel auto" id="autoSearch">
      <h2>{t("autoTitle")}</h2>
      <p className="muted">{t("autoHelp", { n: view.feeds })}</p>
      {view.goals === 0 && (
        <p className="notice">
          {t("autoNoGoals")}{" "}
          <button type="button" className="ghost" onClick={() => go("profile")}>{t("autoSetGoals")}</button>
        </p>
      )}
      <label className="check">
        <input type="checkbox" id="autoEnabled" checked={view.enabled} disabled={busy}
          onChange={(e) => save({ enabled: e.target.checked })} />
        {t("autoEnable")}
      </label>
      <div className="bar">
        <select aria-label={t("autoEvery")} value={view.every_hours} onChange={(e) => save({ every_hours: Number(e.target.value) })}>
          {[6, 12, 24, 168].map((h) => (
            <option key={h} value={h}>{h === 24 ? t("daily") : h === 168 ? t("weekly") : t("everyHours", { n: h })}</option>
          ))}
        </select>
        <select aria-label={t("autoScore")} value={view.min_score} onChange={(e) => save({ min_score: Number(e.target.value) })}>
          {[0, 25, 50, 75].map((n) => <option key={n} value={n}>{t("autoMin", { n })}</option>)}
        </select>
        <button type="button" disabled={busy} onClick={() => void run(async () => {
          say("watchDone", { n: await invoke<number>("autopilot_run") });
          await load();
        })}>{t(busy ? "reading" : "autoNow")}</button>
      </div>
      {view.last_run > 0 && (
        <p className="muted" aria-live="polite">
          {t("autoLast", { date: when(view.last_run), read: view.last_read, failed: view.last_failed })}
          {view.enabled && ` ${t("nextRun", { date: when(view.next_run) })}`}
        </p>
      )}
      {view.matches.length > 0 && (
        <>
          <h3>{t("autoForYou")}</h3>
          <ul className="alerts">
            {view.matches.slice(0, shown).map((m) => (
              <li key={m.id}>
                <button type="button" onClick={() => setOpen(m.id)}>
                  <span className="kind">{m.score === null ? t("autoToCheck") : `${m.score} %`}</span>
                  <span className="row-title">{m.title}</span>
                  <small className="muted">{m.organisation}</small>
                </button>
              </li>
            ))}
          </ul>
          {view.matches.length > shown && (
            <button type="button" className="wide" onClick={() => setShown(shown + 20)}>{t("showMore", { n: view.matches.length - shown })}</button>
          )}
        </>
      )}
      {open !== null && <Detail id={open} close={() => { setOpen(null); void run(load); }} />}
    </section>
  );
}
