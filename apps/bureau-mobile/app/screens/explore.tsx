"use client";

import { invoke } from "@tauri-apps/api/core";
import { FormEvent, useEffect, useState } from "react";
import { field } from "../auth";
import type { Page } from "../shell";
import { Drawer, Empty, Icon, Item, Key, Mark, Rows, transition, useApp } from "../ui";
import Compare from "./compare";
import Detail from "./detail";
import SavedSearches, { Filters, NONE, RunResult } from "./saved";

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
  // En mode comparaison, un clic coche l'annonce au lieu de l'ouvrir.
  const [picked, setPicked] = useState<number[] | null>(null);
  const [comparing, setComparing] = useState(false);
  const [order, setOrder] = useState("deadline");
  const [shown, setShown] = useState(30);
  const [changes, setChanges] = useState<RunResult | null>(null);
  const [marks, setMarks] = useState<Map<number, Mark>>(new Map());
  useEffect(() => {
    if (!items?.length) return;
    void run(async () => {
      const found = await invoke<Mark[]>("search_marks", { ids: items.map((i) => i.id) });
      setMarks(new Map(found.map((m) => [m.id, m])));
    });
  }, [items]);
  const names = new Intl.DisplayNames([lang], { type: "region" });

  const search = (next: Filters) => run(async () => {
    const found = await invoke<Item[]>("search_run", { filters: next });
    transition(() => {
      setChanges(null);
      setShown(30);
      setFilters(next);
      setItems(found);
    });
  });
  const interpret = (value: string) => run(async () => {
    await search(await invoke<Filters>("search_interpret", { text: value }));
  });
  useEffect(() => void interpret(initial), [initial]);

  // Le moteur trie par échéance ; les autres ordres se font sur la liste reçue.
  const kind = (i: Item) => (i.category ? t(`cat_${i.category}` as Key) : "\uffff");
  const by: Record<string, (a: Item, b: Item) => number> = {
    relevance: (a, b) => (marks.get(b.id)?.score ?? 0) - (marks.get(a.id)?.score ?? 0),
    recent: (a, b) => b.checked_at - a.checked_at,
    title: (a, b) => a.title.localeCompare(b.title, lang),
    category: (a, b) => kind(a).localeCompare(kind(b), lang),
  };
  const sorted = items && by[order] ? [...items].sort(by[order]) : items;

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
        {!!items?.length && ["csv", "xlsx", "json"].map((format) => (
          <button type="button" key={format} disabled={busy} onClick={() => void run(async () => {
            const path = await invoke<string>("export_selection", { ids: items.map((i) => i.id), format });
            say("exported", { path });
          })}>{t(format === "csv" ? "exportCsv" : format === "xlsx" ? "exportXlsx" : "exportJson")}</button>
        ))}
        {(items?.length ?? 0) > 1 && (
          <select aria-label={t("sortBy")} value={order} onChange={(e) => setOrder(e.target.value)}>
            {["deadline", "relevance", "recent", "title", "category"].map((v) => <option key={v} value={v}>{t(`sort_${v}` as Key)}</option>)}
          </select>
        )}
        {(items?.length ?? 0) > 1 && (
          <button type="button" aria-pressed={picked !== null} onClick={() => setPicked(picked ? null : [])}>{t("compareButton")}</button>
        )}
        <button type="button" onClick={() => setAdding(true)}><Icon name="plus" />{t("addNotice")}</button>
        <label className="chip" htmlFor="shared">
          <span>{t("shareOpen")}</span>
          <input id="shared" type="file" accept=".json,application/json" disabled={busy} onChange={(e) => {
            const input = e.currentTarget;
            const file = input.files?.[0];
            if (!file) return;
            void run(async () => {
              if (file.size > 100_000) throw { code: "input" };
              const id = await invoke<number>("share_import", { text: await file.text() });
              input.value = "";
              say("noticeAdded");
              await search(filters);
              setOpen(id);
            });
          }} />
        </label>
      </div>

      {picked && (
        <div className="bar notice">
          <p>{t("comparePick", { n: picked.length })}</p>
          <button type="button" className="primary" disabled={picked.length < 2} onClick={() => setComparing(true)}>{t("compareOpen")}</button>
        </div>
      )}
      <SavedSearches current={filters} apply={(f) => void search(f)} ran={(result, f) => transition(() => {
        setFilters(f);
        setItems(result.items);
        setChanges(result);
        setShown(30);
      })} />
      {changes && (
        <div className="notice" role="status">
          <p>{changes.first ? t("firstRun") : t("runChanges", { new: changes.new.length, changed: changes.changed.length, gone: changes.gone.length })}</p>
          {(["new", "changed"] as const).map((k) => changes[k].length > 0 && (
            <p key={k}>{t(`rc_${k}` as Key)} {changes.items.filter((i) => changes[k].includes(i.id)).map((i) => i.title).join(" ; ")}</p>
          ))}
          {changes.gone.length > 0 && <p>{t("rc_gone")} {changes.gone.join(" ; ")}</p>}
        </div>
      )}
      {sorted?.length ? (
        <Rows items={sorted.slice(0, shown)} marks={marks} picked={picked ?? undefined} open={(i) => {
          if (!picked) setOpen(i.id);
          else if (picked.includes(i.id)) setPicked(picked.filter((x) => x !== i.id));
          else if (picked.length < 5) setPicked([...picked, i.id]);
        }} />
      ) : items && (
        <Empty title={t(filtered ? "noMatchTitle" : "emptyTitle")} text={t(filtered ? "noMatchText" : "emptyText")}>
          {!filtered && <button type="button" className="primary" onClick={() => go("sources")}>{t("addFirstSource")}</button>}
        </Empty>
      )}

      {(sorted?.length ?? 0) > shown && (
        <button type="button" className="wide" onClick={() => setShown(shown + 30)}>{t("showMore", { n: sorted!.length - shown })}</button>
      )}
      {comparing && picked && <Compare ids={picked} close={() => setComparing(false)} />}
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
