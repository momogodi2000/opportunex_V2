"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import { Key, useApp } from "../ui";
import type { Rec } from "./records";

type Doc = { id: number; title: string; category: string; version: number };
type View = {
  info: { submitted: string; due: string; verdict: string; reason: string };
  events: { at: number; kind: string; detail: string }[];
  documents: Doc[];
  records: Rec[];
};
const ENTRIES = ["interview", "followup", "contact", "note"];

/** Ce que la personne garde pour cette annonce : avis, dates, pièces, suites et historique. */
export default function Dossier({ id, tracked }: { id: number; tracked: string | null }) {
  const { t, run, busy, say, lang } = useApp();
  const [view, setView] = useState<View | null>(null);
  const [docs, setDocs] = useState<Doc[]>([]);
  const [verdict, setVerdict] = useState("");
  const load = async () => {
    const next = await invoke<View>("dossier_view", { opportunity: id });
    setView(next);
    setVerdict(next.info.verdict);
    setDocs(await invoke<Doc[]>("doc_list", { query: "" }));
  };
  // Le changement d'étape, fait ailleurs sur la fiche, rafraîchit l'historique.
  useEffect(() => void run(load), [id, tracked]);
  if (!view) return null;
  const day = (value: string | number) =>
    new Date(typeof value === "number" ? value * 1000 : `${value}T12:00:00`).toLocaleDateString(lang);
  const event = (e: View["events"][number]) => {
    if (e.kind === "status") return t(`st_${e.detail}` as Key);
    if (e.kind === "verdict") return t(`vd_${e.detail || "none"}` as Key);
    return t("evAttached", { title: e.detail });
  };
  const free = docs.filter((d) => !view.documents.some((a) => a.id === d.id));

  return (
    <section className="dossier">
      <h3>{t("dossierTitle")}</h3>

      <form className="inline" onSubmit={(e) => {
        e.preventDefault();
        const form = e.currentTarget;
        void run(async () => {
          await invoke("dossier_verdict", { opportunity: id, verdict, reason: verdict ? field(form, "reason") : "" });
          say("saved");
          await load();
        });
      }}>
        <div>
          <label htmlFor="verdict">{t("myOpinion")}</label>
          <select id="verdict" value={verdict} onChange={(e) => setVerdict(e.target.value)}>
            {["", "interesting", "ineligible", "dismissed"].map((v) => <option key={v} value={v}>{t(`vd_${v || "none"}` as Key)}</option>)}
          </select>
        </div>
        {verdict && (
          <div>
            <label htmlFor="reason">{t("reason")}</label>
            <input id="reason" name="reason" maxLength={500} defaultValue={view.info.reason} />
          </div>
        )}
        <button type="submit" disabled={busy}>{t("save")}</button>
      </form>

      <form className="inline" key={`${view.info.submitted}|${view.info.due}`} onSubmit={(e) => {
        e.preventDefault();
        const form = e.currentTarget;
        void run(async () => {
          await invoke("dossier_dates", { opportunity: id, submitted: field(form, "submitted"), due: field(form, "due") });
          say("saved");
          await load();
        });
      }}>
        <div>
          <label htmlFor="due">{t("myDeadline")}</label>
          <input id="due" name="due" type="date" defaultValue={view.info.due} />
        </div>
        <div>
          <label htmlFor="submitted">{t("sentOn")}</label>
          <input id="submitted" name="submitted" type="date" defaultValue={view.info.submitted} />
        </div>
        <button type="submit" disabled={busy}>{t("save")}</button>
      </form>

      <h4>{t("attachedDocs")}</h4>
      <ul className="plain">
        {view.documents.map((d) => (
          <li key={d.id}>
            <span>{d.title} ({t("version", { n: d.version })})</span>
            <button type="button" className="ghost" disabled={busy} onClick={() => void run(async () => {
              await invoke("dossier_attach", { opportunity: id, document: d.id, attach: false });
              await load();
            })}>{t("detach")}</button>
          </li>
        ))}
      </ul>
      {free.length > 0 ? (
        <select aria-label={t("attachDoc")} value="" disabled={busy} onChange={(e) => {
          const document = Number(e.target.value);
          void run(async () => {
            await invoke("dossier_attach", { opportunity: id, document, attach: true });
            await load();
          });
        }}>
          <option value="">{t("attachDoc")}</option>
          {free.map((d) => <option key={d.id} value={d.id}>{`${d.title} (${t("version", { n: d.version })})`}</option>)}
        </select>
      ) : docs.length === 0 && <p className="muted">{t("noDocToAttach")}</p>}

      <h4>{t("followUps")}</h4>
      <ul className="plain">
        {view.records.map((r) => (
          <li key={r.id}>
            <span>
              <strong>{t(`k_${r.kind}` as Key)}</strong> {r.title}
              {(r.values.date || r.values.due) && `, ${day(r.values.date || r.values.due)}`} {r.values.time}
            </span>
          </li>
        ))}
      </ul>
      <form className="inline" onSubmit={(e) => {
        e.preventDefault();
        const form = e.currentTarget;
        const type = field(form, "entryType");
        const date = field(form, "entryDate");
        const kind = type === "contact" ? "contact" : type === "note" ? "note" : "event";
        void run(async () => {
          const values: Record<string, string> = kind === "event" ? { type, date: date || new Date().toLocaleDateString("sv-SE") } : {};
          await invoke("record_save", {
            record: { id: 0, kind, title: field(form, "entryTitle"), opportunity_id: id, values },
          });
          form.reset();
          say("saved");
          await load();
        });
      }}>
        <div>
          <label htmlFor="entryType">{t("f_type")}</label>
          <select id="entryType" name="entryType">
            {ENTRIES.map((v) => <option key={v} value={v}>{t(`en_${v}` as Key)}</option>)}
          </select>
        </div>
        <div>
          <label htmlFor="entryTitle">{t("f_title")}</label>
          <input id="entryTitle" name="entryTitle" maxLength={200} required />
        </div>
        <div>
          <label htmlFor="entryDate">{t("f_date")}</label>
          <input id="entryDate" name="entryDate" type="date" />
        </div>
        <button type="submit" disabled={busy}>{t("addEntry")}</button>
      </form>

      {view.events.length > 0 && (
        <>
          <h4>{t("fileHistory")}</h4>
          <ul className="plain">
            {view.events.map((e, i) => <li key={i}><span>{day(e.at)} : {event(e)}</span></li>)}
          </ul>
        </>
      )}
    </section>
  );
}
