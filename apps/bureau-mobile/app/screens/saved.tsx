"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { field } from "../auth";
import { Key, useApp } from "../ui";

export type Filters = {
  category: string | null; level: string | null; funding: string | null; audience: string | null;
  remote: boolean; countries: string[]; keywords: string[];
};
export const NONE: Filters = { category: null, level: null, funding: null, audience: null, remote: false, countries: [], keywords: [] };

type Saved = { id: number; name: string; note: string; filters: Filters; archived: boolean; last_run: number | null };
type Past = { at: number; filters: Filters; found: number };
export type RunResult = { items: import("../ui").Item[]; new: number[]; changed: number[]; gone: string[]; first: boolean };

/** Points de départ courants ; ce sont des filtres, pas des résultats. */
const MODELS: [Key, Partial<Filters>][] = [
  ["md_job", { category: "emploi" }],
  ["md_master", { category: "bourse", level: "master" }],
  ["md_grant", { category: "subvention" }],
  ["md_tender", { category: "marche_public" }],
  ["md_it", { keywords: ["informatique"] }],
];

/** Recherches gardées, modèles et historique, relancés d'un clic. */
export default function SavedSearches({ current, apply, ran }: {
  current: Filters;
  apply: (filters: Filters) => void;
  ran: (result: RunResult, filters: Filters) => void;
}) {
  const { t, run, busy, say, lang } = useApp();
  const [saved, setSaved] = useState<Saved[]>([]);
  const [past, setPast] = useState<Past[]>([]);
  const names = new Intl.DisplayNames([lang], { type: "region" });
  const load = async () => {
    setSaved(await invoke<Saved[]>("saved_list"));
    setPast(await invoke<Past[]>("history_list"));
  };
  const describe = (f: Filters) => [
    f.category && t(`cat_${f.category}` as Key), f.level && t(`lvl_${f.level}` as Key),
    f.countries.map((c) => names.of(c)).join(" "), f.remote && t("remote"), f.funding && t("funded"), f.keywords.join(" "),
  ].filter(Boolean).join(", ") || t("any");

  return (
    <details className="catalogue" onToggle={(e) => e.currentTarget.open && void run(load)}>
      <summary>{t("savedTitle")}</summary>

      <div className="chips">
        {MODELS.map(([label, part]) => (
          <button type="button" className="chip" key={label} onClick={() => apply({ ...NONE, ...part })}>{t(label)}</button>
        ))}
      </div>

      <form className="inline" onSubmit={(e) => {
        e.preventDefault();
        const form = e.currentTarget;
        void run(async () => {
          await invoke("saved_save", { search: 0, name: field(form, "searchName"), note: field(form, "searchNote"), filters: current });
          form.reset();
          say("saved");
          await load();
        });
      }}>
        <div>
          <label htmlFor="searchName">{t("searchName")}</label>
          <input id="searchName" name="searchName" maxLength={100} required />
        </div>
        <div>
          <label htmlFor="searchNote">{t("noteLabel")}</label>
          <input id="searchNote" name="searchNote" maxLength={2000} />
        </div>
        <button type="submit" disabled={busy}>{t("saveSearch")}</button>
      </form>

      <ul className="sources">
        {saved.map((s) => (
          <li key={s.id} className={s.archived ? "archived" : ""}>
            <div>
              <strong>{s.name}</strong>
              <span className="muted">{describe(s.filters)}</span>
              {s.note && <span className="muted">{s.note}</span>}
              {s.last_run && <small className="muted">{t("lastRun", { date: new Date(s.last_run * 1000).toLocaleString(lang) })}</small>}
            </div>
            <button type="button" disabled={busy} onClick={() => void run(async () => {
              ran(await invoke<RunResult>("saved_run", { search: s.id }), s.filters);
              await load();
            })}>{t("runSearch")}</button>
            <button type="button" className="ghost" disabled={busy} onClick={() => void run(async () => {
              await invoke("saved_archive", { search: s.id, archived: !s.archived });
              await load();
            })}>{t(s.archived ? "unarchive" : "archive")}</button>
            <button type="button" className="ghost" disabled={busy} onClick={() => void run(async () => {
              await invoke("saved_remove", { search: s.id });
              await load();
            })}>{t("remove")}</button>
          </li>
        ))}
      </ul>

      {past.length > 0 && (
        <>
          <div className="bar">
            <h3>{t("pastSearches")}</h3>
            <button type="button" className="ghost" disabled={busy} onClick={() => void run(async () => {
              await invoke("history_clear");
              await load();
            })}>{t("clearHistory")}</button>
          </div>
          <ul className="plain">
            {past.slice(0, 15).map((p, i) => (
              <li key={i}>
                <button type="button" className="link" onClick={() => apply(p.filters)}>{describe(p.filters)}</button>
                <span className="muted">{new Date(p.at * 1000).toLocaleDateString(lang)}, {t("results", { n: p.found })}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </details>
  );
}
