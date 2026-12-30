"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import type { Page } from "../shell";
import { Drawer, Empty, Icon, Key, transition, useApp } from "../ui";
import AutoSearch from "./autosearch";
import Detail from "./detail";

type Watch = {
  id: number; name: string; category: string | null; country: string | null; keywords: string[];
  min_score: number; every_hours: number; active: boolean; sources: number[]; next_run: number;
};
type Alert = {
  id: number; kind: string; opportunity_id: number | null; title: string; detail: string; created_at: number; seen: boolean;
};
type Run = { name: string; at: number; sources_read: number; sources_failed: number; found: number };
type Settings = { reminders: number[]; notifications: boolean; lang: string };
type View = {
  alerts: Alert[]; watches: Watch[]; history: Run[]; settings: Settings; sources: { id: number; name: string }[];
};
type Options = { background: boolean; autostart: boolean };

const CATEGORIES = ["emploi", "stage", "bourse", "concours", "subvention", "formation", "marche_public", "aide_sociale"];
const COUNTRIES = ["CM", "FR", "CA", "GA", "TD", "CI", "SN", "DE", "BE"];
const STEPS = [14, 7, 3, 1];
const BLANK: Watch = {
  id: 0, name: "", category: null, country: null, keywords: [], min_score: 0, every_hours: 24,
  active: true, sources: [], next_run: 0,
};

export default function WatchScreen({ go, seen }: { go: (page: Page) => void; seen: () => void }) {
  const { t, run, busy, say, lang } = useApp();
  const [view, setView] = useState<View | null>(null);
  const [options, setOptions] = useState<Options | null>(null);
  const [edit, setEdit] = useState<Watch | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const names = new Intl.DisplayNames([lang], { type: "region" });
  const when = (at: number) => new Date(at * 1000).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" });

  const load = async () => {
    const next = await invoke<View>("watch_view");
    transition(() => setView(next));
  };
  useEffect(() => void run(async () => {
    setOptions(await invoke<Options>("options_load"));
    await load();
    // Les nouveautés restent marquées à l'écran ; le compteur, lui, repart de zéro.
    await invoke("alerts_seen");
    seen();
  }), []);

  if (!view || !options) return <><h1>{t("navWatch")}</h1><p>{t("loading")}</p></>;

  const act = (command: string, args: Record<string, unknown>) => void run(async () => {
    await invoke(command, args);
    await load();
  });
  const saveOptions = (value: Options) => void run(async () => {
    await invoke("options_save", { value });
    setOptions(value);
    say("saved");
  });
  const saveSettings = (settings: Settings) => act("watch_settings", { settings });
  const frequency = (hours: number) =>
    hours === 24 ? t("daily") : hours === 168 ? t("weekly") : t("everyHours", { n: hours });

  return (
    <>
      <h1>{t("navWatch")}</h1>
      <p className="notice">{t("watchNeedsOpen")}</p>

      <AutoSearch go={go} />

      <div className="bar">
        <h2>{t("myWatches")}</h2>
        <button type="button" className="primary" onClick={() => setEdit(BLANK)}><Icon name="plus" />{t("newWatch")}</button>
      </div>
      {view.watches.length === 0 ? (
        <Empty title={t("noWatchTitle")} text={t("noWatchText")}>
          {view.sources.length === 0 && (
            <button type="button" onClick={() => go("sources")}>{t("addFirstSource")}</button>
          )}
        </Empty>
      ) : (
        <ul className="sources">
          {view.watches.map((w) => (
            <li key={w.id} className={w.active ? "" : "paused"}>
              <div>
                <strong>{w.name}</strong>
                <span className="muted">
                  {[
                    w.category && t(`cat_${w.category}` as Key),
                    w.country && (names.of(w.country) ?? w.country),
                    w.keywords.join(", "),
                    frequency(w.every_hours),
                  ].filter(Boolean).join(", ")}
                </span>
                <small className="muted">{w.active ? t("nextRun", { date: when(w.next_run) }) : t("paused")}</small>
              </div>
              <button type="button" disabled={busy} onClick={() => void run(async () => {
                const n = await invoke<number>("watch_run", { watch: w.id });
                say("watchDone", { n });
                await load();
              })}><Icon name="refresh" />{t("runNow")}</button>
              <button type="button" disabled={busy} onClick={() => act("watch_toggle", { watch: w.id, active: !w.active })}>
                {t(w.active ? "pause" : "resume")}
              </button>
              <button type="button" className="ghost" onClick={() => setEdit(w)}>{t("editButton")}</button>
              <button type="button" className="ghost" disabled={busy} onClick={() => act("watch_remove", { watch: w.id })}>{t("remove")}</button>
            </li>
          ))}
        </ul>
      )}

      <h2>{t("alerts")}</h2>
      {view.alerts.length === 0 ? <p className="muted">{t("noAlerts")}</p> : (
        <ul className="alerts">
          {view.alerts.map((a) => (
            <li key={a.id} className={`${a.kind}${a.seen ? "" : " unseen"}`}>
              <button type="button" disabled={a.opportunity_id === null} onClick={() => setOpen(a.opportunity_id)}>
                <span className="kind">{t(`alert_${a.kind}` as Key)}</span>
                <span className="row-title">{a.title}</span>
                <small className="muted">
                  {a.kind === "due" ? t("closesOn", { date: new Date(`${a.detail}T12:00:00`).toLocaleDateString(lang) }) : a.detail}
                  {" "}{when(a.created_at)}
                </small>
              </button>
            </li>
          ))}
        </ul>
      )}

      <div className="split">
        <section className="panel">
          <h2>{t("remindersTitle")}</h2>
          <p className="muted">{t("remindersHelp")}</p>
          <div className="chips">
            {STEPS.map((d) => (
              <label key={d} className={`chip${view.settings.reminders.includes(d) ? " on" : ""}`}>
                <input type="checkbox" checked={view.settings.reminders.includes(d)} onChange={(e) => saveSettings({
                  ...view.settings,
                  reminders: e.target.checked ? [...view.settings.reminders, d] : view.settings.reminders.filter((x) => x !== d),
                })} />
                <span>{t("daysBefore", { n: d })}</span>
              </label>
            ))}
          </div>
          <label className="check">
            <input type="checkbox" checked={view.settings.notifications}
              onChange={(e) => saveSettings({ ...view.settings, notifications: e.target.checked })} />
            {t("systemNotifications")}
          </label>
        </section>
        <section className="panel">
          <h2>{t("backgroundTitle")}</h2>
          <label className="check">
            <input type="checkbox" checked={options.background}
              onChange={(e) => saveOptions({ ...options, background: e.target.checked })} />
            {t("keepRunning")}
          </label>
          <label className="check">
            <input type="checkbox" checked={options.autostart}
              onChange={(e) => saveOptions({ ...options, autostart: e.target.checked })} />
            {t("startWithSystem")}
          </label>
          <p className="muted">{t("lockStops")}</p>
        </section>
      </div>

      <details className="catalogue">
        <summary>{t("historyTitle")}</summary>
        {view.history.length === 0 ? <p className="muted">{t("noHistory")}</p> : (
          <ul className="sources">
            {view.history.map((r, i) => (
              <li key={i}>
                <div>
                  <strong>{r.name}</strong>
                  <small className="muted">{when(r.at)}</small>
                </div>
                <span>{t("runLine", { read: r.sources_read, failed: r.sources_failed, found: r.found })}</span>
              </li>
            ))}
          </ul>
        )}
      </details>

      {open !== null && <Detail id={open} close={() => { setOpen(null); void run(load); }} />}
      {edit && (
        <Drawer title={t(edit.id ? "editWatch" : "newWatch")} close={() => setEdit(null)}>
          <form onSubmit={(e) => {
            e.preventDefault();
            const form = e.currentTarget;
            void run(async () => {
              await invoke("watch_save", {
                rule: {
                  ...edit,
                  name: field(form, "watchName"),
                  category: field(form, "watchCategory") || null,
                  country: field(form, "watchCountry") || null,
                  keywords: field(form, "watchWords").split(","),
                  min_score: Number(field(form, "watchScore")),
                  every_hours: Number(field(form, "watchHours")),
                  sources: view.sources
                    .filter((s) => (form.elements.namedItem(`src${s.id}`) as HTMLInputElement).checked)
                    .map((s) => s.id),
                },
              });
              setEdit(null);
              say("saved");
              await load();
            });
          }}>
            <h2>{t(edit.id ? "editWatch" : "newWatch")}</h2>
            <label htmlFor="watchName">{t("watchName")}</label>
            <input id="watchName" name="watchName" maxLength={80} required defaultValue={edit.name} />
            <label htmlFor="watchCategory">{t("filterCategory")}</label>
            <select id="watchCategory" name="watchCategory" defaultValue={edit.category ?? ""}>
              <option value="">{t("any")}</option>
              {CATEGORIES.map((c) => <option key={c} value={c}>{t(`cat_${c}` as Key)}</option>)}
            </select>
            <label htmlFor="watchCountry">{t("country")}</label>
            <select id="watchCountry" name="watchCountry" defaultValue={edit.country ?? ""}>
              <option value="">{t("any")}</option>
              {COUNTRIES.map((c) => <option key={c} value={c}>{names.of(c)}</option>)}
            </select>
            <label htmlFor="watchWords">{t("watchWords")}</label>
            <input id="watchWords" name="watchWords" defaultValue={edit.keywords.join(", ")} />
            <label htmlFor="watchScore">{t("watchScore")}</label>
            <input id="watchScore" name="watchScore" type="number" min={0} max={100} defaultValue={edit.min_score} />
            <label htmlFor="watchHours">{t("watchFrequency")}</label>
            <input id="watchHours" name="watchHours" type="number" min={1} max={720} required defaultValue={edit.every_hours} />
            <p className="muted">{t("frequencyHelp")}</p>
            {view.sources.length > 0 && (
              <fieldset>
                <legend>{t("watchSources")}</legend>
                {view.sources.map((s) => (
                  <label key={s.id} className="check">
                    <input type="checkbox" name={`src${s.id}`} defaultChecked={edit.sources.includes(s.id)} />
                    {s.name}
                  </label>
                ))}
              </fieldset>
            )}
            <button type="submit" className="primary wide" disabled={busy}>{t("save")}</button>
          </form>
        </Drawer>
      )}
    </>
  );
}
