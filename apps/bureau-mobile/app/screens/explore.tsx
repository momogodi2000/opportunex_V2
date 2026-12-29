"use client";

import { invoke } from "@tauri-apps/api/core";
import { FormEvent, useEffect, useState } from "react";
import { field } from "../auth";
import type { Page } from "../shell";
import { Drawer, Empty, Icon, Item, Key, Rows, transition, useApp } from "../ui";
import Detail from "./detail";

type Filters = {
  category: string | null; level: string | null; funding: string | null; audience: string | null;
  remote: boolean; countries: string[]; keywords: string[];
};
const NONE: Filters = { category: null, level: null, funding: null, audience: null, remote: false, countries: [], keywords: [] };
const CATEGORIES = ["emploi", "stage", "bourse", "concours", "subvention", "formation", "marche_public", "aide_sociale"];
const LEVELS = ["sans_diplome", "secondaire", "licence", "master", "doctorat"];
const COUNTRIES = ["CM", "FR", "CA", "GA", "TD", "CI", "SN", "DE", "BE"];

export default function Explore({ initial, go }: { initial: string; go: (page: Page) => void }) {
  const { t, run, busy, say, lang } = useApp();
  const [text, setText] = useState(initial);
  const [filters, setFilters] = useState<Filters>(NONE);
  const [items, setItems] = useState<Item[] | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [adding, setAdding] = useState(false);
  const names = new Intl.DisplayNames([lang], { type: "region" });

  const search = (next: Filters) => run(async () => {
    const found = await invoke<Item[]>("search_run", { filters: next });
    transition(() => {
      setFilters(next);
      setItems(found);
    });
  });
  const interpret = (value: string) => run(async () => {
    await search(await invoke<Filters>("search_interpret", { text: value }));
  });
  useEffect(() => void interpret(initial), [initial]);

  const change = (c: Partial<Filters>) => void search({ ...filters, ...c });
  const select = (id: string, label: Key, value: string | null, options: [string, string][], pick: (v: string | null) => void) => (
    <label className={`chip${value ? " on" : ""}`} htmlFor={id}>
      <span>{t(label)}</span>
      <select id={id} value={value ?? ""} onChange={(e) => pick(e.target.value || null)}>
        <option value="">{t("any")}</option>
        {options.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
      </select>
    </label>
  );
  const filtered = JSON.stringify(filters) !== JSON.stringify(NONE);

  return (
    <>
      <h1>{t("navExplore")}</h1>
      <form className="searchbar" role="search" onSubmit={(e: FormEvent) => {
        e.preventDefault();
        void interpret(text);
      }}>
        <Icon name="explore" />
        <label htmlFor="ask" className="sr">{t("askLabel")}</label>
        <input id="ask" value={text} onChange={(e) => setText(e.target.value)} placeholder={t("askExample")} />
        <button type="submit" className="primary" disabled={busy}>{t("searchButton")}</button>
      </form>

      <div className="chips" aria-label={t("understood")}>
        {select("category", "filterCategory", filters.category, CATEGORIES.map((c) => [c, t(`cat_${c}` as Key)]), (category) => change({ category }))}
        {select("level", "level", filters.level, LEVELS.map((c) => [c, t(`lvl_${c}` as Key)]), (level) => change({ level }))}
        {select("country", "country", filters.countries[0] ?? null, COUNTRIES.map((c) => [c, names.of(c) ?? c]), (c) => change({ countries: c ? [c] : [] }))}
        <label className={`chip${filters.remote ? " on" : ""}`}>
          <input type="checkbox" checked={filters.remote} onChange={(e) => change({ remote: e.target.checked })} />
          <span>{t("remote")}</span>
        </label>
        <label className={`chip${filters.funding ? " on" : ""}`}>
          <input type="checkbox" checked={!!filters.funding} onChange={(e) => change({ funding: e.target.checked ? "integral" : null })} />
          <span>{t("funded")}</span>
        </label>
        {filters.keywords.map((k) => (
          <button type="button" className="chip on" key={k} aria-label={t("removeWord", { word: k })}
            onClick={() => change({ keywords: filters.keywords.filter((x) => x !== k) })}>
            {k} <Icon name="close" />
          </button>
        ))}
        {filtered && <button type="button" className="ghost" onClick={() => { setText(""); void search(NONE); }}>{t("clearAll")}</button>}
      </div>

      <div className="bar">
        <p role="note" className="muted">{items ? t("results", { n: items.length }) : t("loading")}</p>
        <button type="button" onClick={() => setAdding(true)}><Icon name="plus" />{t("addNotice")}</button>
      </div>

      {items?.length ? <Rows items={items} open={(i) => setOpen(i.id)} /> : items && (
        <Empty title={t(filtered ? "noMatchTitle" : "emptyTitle")} text={t(filtered ? "noMatchText" : "emptyText")}>
          {!filtered && <button type="button" className="primary" onClick={() => go("sources")}>{t("addFirstSource")}</button>}
        </Empty>
      )}

      {open !== null && <Detail id={open} close={() => { setOpen(null); void search(filters); }} />}
      {adding && (
        <Drawer title={t("addNotice")} close={() => setAdding(false)}>
          <form onSubmit={(e) => {
            e.preventDefault();
            const form = e.currentTarget;
            void run(async () => {
              const id = await invoke<number>("opportunity_add", {
                url: field(form, "url"), title: field(form, "title"),
                organisation: field(form, "organisation"), body: field(form, "body"),
              });
              setAdding(false);
              say("noticeAdded");
              await search(filters);
              setOpen(id);
            });
          }}>
            <h2>{t("addNotice")}</h2>
            <p className="muted">{t("addNoticeHelp")}</p>
            <label htmlFor="url">{t("noticeUrl")}</label>
            <input id="url" name="url" type="url" required />
            <label htmlFor="title">{t("noticeTitle")}</label>
            <input id="title" name="title" maxLength={200} required />
            <label htmlFor="organisation">{t("noticeOrg")}</label>
            <input id="organisation" name="organisation" maxLength={120} />
            <label htmlFor="body">{t("noticeBody")}</label>
            <textarea id="body" name="body" rows={8} maxLength={8000} />
            <button type="submit" className="primary wide" disabled={busy}>{t("save")}</button>
          </form>
        </Drawer>
      )}
    </>
  );
}
