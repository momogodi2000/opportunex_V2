"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { Page } from "../shell";
import { Deadline, Empty, Item, Key, transition, useApp } from "../ui";
import Detail from "./detail";

type Tracked = Item & { note: string; next: string[] };
const ORDER = ["AExaminer", "EnPreparation", "Prete", "Soumise", "Entretien", "Acceptee", "Refusee", "Retiree", "Expiree", "Archivee"];

export default function Tracking({ go }: { go: (page: Page) => void }) {
  const { t, run, busy, say } = useApp();
  const [list, setList] = useState<Tracked[] | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [query, setQuery] = useState("");
  const [days, setDays] = useState(0);
  const [hidden, setHidden] = useState<Item[]>([]);
  const load = () => run(async () => {
    const next = await invoke<Tracked[]>("tracked");
    setHidden(await invoke<Item[]>("dossier_hidden"));
    setDays(await invoke<number>("archive_days"));
    transition(() => setList(next));
  });
  useEffect(() => void load(), []);
  const wanted = query.trim().toLocaleLowerCase();
  const visible = list?.filter((i) => `${i.title} ${i.organisation} ${i.note}`.toLocaleLowerCase().includes(wanted));

  return (
    <>
      <h1>{t("navTracking")}</h1>
      <p className="muted">{t("trackingHelp")}</p>
      {list?.length === 0 && (
        <Empty title={t("noTrackedTitle")} text={t("noTrackedText")}>
          <button type="button" className="primary" onClick={() => go("explore")}>{t("navExplore")}</button>
        </Empty>
      )}
      {!!list?.length && (
        <div className="bar">
          <input type="search" aria-label={t("searchDossiers")} placeholder={t("searchDossiers")} value={query}
            onChange={(e) => setQuery(e.target.value)} />
          <label className="chip">
            <span>{t("autoArchive")}</span>
            <select value={days} onChange={(e) => {
              const next = Number(e.target.value);
              void run(async () => {
                await invoke("set_archive_days", { days: next });
                await load();
              });
            }}>
              {[0, 30, 90, 180].map((n) => <option key={n} value={n}>{n ? t("afterDays", { n }) : t("never")}</option>)}
            </select>
          </label>
        </div>
      )}
      <div className="board">
        {ORDER.filter((s) => visible?.some((i) => i.tracked === s)).map((status) => (
          <section key={status}>
            <h2>{t(`st_${status}` as Key)}</h2>
            {visible!.filter((i) => i.tracked === status).map((i) => (
              <article key={i.id} style={{ viewTransitionName: `card-${i.id}` }}>
                <button type="button" className="link" onClick={() => setOpen(i.id)}>{i.title}</button>
                <Deadline item={i} />
                <label htmlFor={`note-${i.id}`} className="sr">{t("noteLabel")}</label>
                <textarea id={`note-${i.id}`} rows={2} defaultValue={i.note} placeholder={t("noteLabel")}
                  onBlur={(e) => {
                    const text = e.target.value;
                    if (text !== i.note) void run(async () => {
                      await invoke("save_note", { opportunity: i.id, text });
                      say("saved");
                      await load();
                    });
                  }} />
                <div className="moves">
                  {i.next.map((to) => (
                    <button type="button" key={to} disabled={busy} onClick={() => void run(async () => {
                      await invoke("advance", { opportunity: i.id, to });
                      await load();
                    })}>{t(`mv_${to}` as Key)}</button>
                  ))}
                </div>
              </article>
            ))}
          </section>
        ))}
      </div>
      {hidden.length > 0 && (
        <details className="catalogue">
          <summary>{t("hiddenTitle", { n: hidden.length })}</summary>
          <ul className="plain">
            {hidden.map((i) => <li key={i.id}><button type="button" className="link" onClick={() => setOpen(i.id)}>{i.title}</button></li>)}
          </ul>
        </details>
      )}
      {open !== null && <Detail id={open} close={() => { setOpen(null); void load(); }} />}
    </>
  );
}
