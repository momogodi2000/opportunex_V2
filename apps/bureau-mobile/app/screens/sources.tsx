"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import { Icon, transition, useApp } from "../ui";

type Source = { id: number; name: string; url: string; checked_at: number | null; error: string | null };
type Suggestion = { name: string; url: string; category: string; zone: string; note: string };

export default function Sources() {
  const { t, run, busy, say, lang } = useApp();
  const [list, setList] = useState<Source[] | null>(null);
  const [catalogue, setCatalogue] = useState<Suggestion[]>([]);
  const [working, setWorking] = useState<string | number | null>(null);
  const load = async () => {
    const next = await invoke<Source[]>("sources_list");
    transition(() => setList(next));
  };
  useEffect(() => void run(async () => {
    setCatalogue(await invoke<Suggestion[]>("catalogue"));
    await load();
  }), []);

  /** Lecture réseau : l'élément concerné montre qu'il travaille. */
  const reading = (key: string | number, work: () => Promise<number>) => run(async () => {
    setWorking(key);
    try {
      const n = await work();
      say("sourceRead", { n });
    } finally {
      setWorking(null);
      await load();
    }
  });

  return (
    <>
      <h1>{t("navSources")}</h1>
      <p className="muted">{t("sourcesHelp")}</p>
      <form className="panel inline" onSubmit={(e) => {
        e.preventDefault();
        const form = e.currentTarget;
        void reading("new", async () => {
          const n = await invoke<number>("source_add", { name: field(form, "sourceName"), address: field(form, "address") });
          form.reset();
          return n;
        });
      }}>
        <div>
          <label htmlFor="sourceName">{t("sourceName")}</label>
          <input id="sourceName" name="sourceName" maxLength={100} required />
        </div>
        <div>
          <label htmlFor="address">{t("sourceAddress")}</label>
          <input id="address" name="address" type="url" placeholder="https://" required />
        </div>
        <button type="submit" className="primary" disabled={busy}>{t(working === "new" ? "reading" : "addSource")}</button>
      </form>

      {list && list.length > 0 && (
        <>
          <div className="bar">
            <h2>{t("mySources")}</h2>
            <button type="button" disabled={busy} onClick={() => void reading("all", async () => {
              let n = 0;
              let failed: unknown;
              for (const s of list) {
                setWorking(s.id);
                try {
                  n += await invoke<number>("source_refresh", { source: s.id });
                } catch (e) {
                  failed = e;
                }
              }
              if (failed) throw failed;
              return n;
            })}><Icon name="refresh" />{t("refreshAll")}</button>
          </div>
          <ul className="sources">
            {list.map((s) => (
              <li key={s.id} className={working === s.id ? "reading" : ""}>
                <div>
                  <strong>{s.name}</strong>
                  <span className="address">{s.url}</span>
                  <small className={s.error ? "error" : "muted"}>
                    {s.error ? t("sourceFailed") : s.checked_at ? t("readOn", { date: new Date(s.checked_at * 1000).toLocaleString(lang) }) : ""}
                  </small>
                </div>
                <button type="button" className="icon-only" disabled={busy} aria-label={t("refreshOne", { name: s.name })}
                  onClick={() => void reading(s.id, () => invoke<number>("source_refresh", { source: s.id }))}>
                  <Icon name="refresh" />
                </button>
                <button type="button" className="ghost" disabled={busy} onClick={() => void run(async () => {
                  await invoke("source_remove", { source: s.id });
                  await load();
                })}>{t("remove")}</button>
              </li>
            ))}
          </ul>
        </>
      )}

      <details className="catalogue">
        <summary>{t("catalogueTitle", { n: catalogue.length })}</summary>
        <p className="muted">{t("catalogueHelp")}</p>
        <ul className="sources">
          {catalogue.map((c) => (
            <li key={c.url} className={working === c.url ? "reading" : ""}>
              <div>
                <strong>{c.name}</strong>
                <span className="address">{c.url}</span>
                <small className="muted">{c.zone} · {c.note}</small>
              </div>
              <button type="button" disabled={busy} onClick={() => void reading(c.url, () =>
                invoke<number>("source_add", { name: c.name, address: c.url }))}>
                {t(working === c.url ? "reading" : "tryRead")}
              </button>
            </li>
          ))}
        </ul>
      </details>
    </>
  );
}
