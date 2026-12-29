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
  const load = () => run(async () => {
    const next = await invoke<Tracked[]>("tracked");
    transition(() => setList(next));
  });
  useEffect(() => void load(), []);

  return (
    <>
      <h1>{t("navTracking")}</h1>
      <p className="muted">{t("trackingHelp")}</p>
      {list?.length === 0 && (
        <Empty title={t("noTrackedTitle")} text={t("noTrackedText")}>
          <button type="button" className="primary" onClick={() => go("explore")}>{t("navExplore")}</button>
        </Empty>
      )}
      <div className="board">
        {ORDER.filter((s) => list?.some((i) => i.tracked === s)).map((status) => (
          <section key={status}>
            <h2>{t(`st_${status}` as Key)}</h2>
            {list!.filter((i) => i.tracked === status).map((i) => (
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
      {open !== null && <Detail id={open} close={() => { setOpen(null); void load(); }} />}
    </>
  );
}
