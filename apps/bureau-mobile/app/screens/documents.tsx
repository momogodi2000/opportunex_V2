"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import { Drawer, Empty, Icon, Key, transition, useApp } from "../ui";

type Doc = { id: number; title: string; category: string; file_name: string; size: number; version: number; added_at: number; expires: string | null };

const CATEGORIES = ["cv", "letter", "transcript", "diploma", "identity", "reference", "portfolio", "research", "plan", "other"];

export default function Documents() {
  const { t, run, busy, say, lang } = useApp();
  const [docs, setDocs] = useState<Doc[] | null>(null);
  const [query, setQuery] = useState("");
  const [adding, setAdding] = useState(false);
  const load = async (q: string) => {
    const next = await invoke<Doc[]>("doc_list", { query: q });
    transition(() => setDocs(next));
  };
  useEffect(() => void run(() => load("")), []);
  const date = (value: string | number) =>
    new Date(typeof value === "number" ? value * 1000 : `${value}T12:00:00`).toLocaleDateString(lang);

  return (
    <>
      <h1>{t("navDocuments")}</h1>
      <p className="muted">{t("documentsHelp")}</p>
      <div className="bar">
        <input type="search" aria-label={t("searchDocuments")} placeholder={t("searchDocuments")} value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            void run(() => load(e.target.value));
          }} />
        <button type="button" className="primary" onClick={() => setAdding(true)}><Icon name="plus" />{t("addDocument")}</button>
      </div>
      {docs?.length === 0 && <Empty title={t("noDocumentTitle")} text={t("noDocumentText")} />}
      <ul className="sources">
        {docs?.map((d) => (
          <li key={d.id}>
            <div>
              <strong>{d.title}</strong>
              <span className="muted">
                {[t(`c_${d.category}` as Key), t("version", { n: d.version }), d.file_name, `${Math.ceil(d.size / 1024)} Ko`].join(", ")}
              </span>
              <small className="muted">
                {t("addedOn", { date: date(d.added_at) })}
                {d.expires && ` ${t("expiresOn", { date: date(d.expires) })}`}
              </small>
            </div>
            <button type="button" disabled={busy} onClick={() => void run(async () => {
              say("exported", { path: await invoke<string>("doc_copy", { document: d.id }) });
            })}>{t("saveCopy")}</button>
            <button type="button" className="ghost" disabled={busy} onClick={() => void run(async () => {
              await invoke("doc_remove", { document: d.id });
              await load(query);
            })}>{t("remove")}</button>
          </li>
        ))}
      </ul>
      {adding && (
        <Drawer title={t("addDocument")} close={() => setAdding(false)}>
          <form onSubmit={(e) => {
            e.preventDefault();
            const form = e.currentTarget;
            void run(async () => {
              const file = (form.elements.namedItem("docfile") as HTMLInputElement).files?.[0];
              if (!file) return;
              if (file.size > 10 * 1024 * 1024) throw { code: "cvsize" };
              await invoke("doc_add", {
                title: field(form, "doctitle"), category: field(form, "doccategory"), fileName: file.name,
                expires: field(form, "docexpires") || null,
                file: Array.from(new Uint8Array(await file.arrayBuffer())),
              });
              setAdding(false);
              say("saved");
              await load(query);
            });
          }}>
            <h2>{t("addDocument")}</h2>
            <label htmlFor="doctitle">{t("f_title")}</label>
            <input id="doctitle" name="doctitle" maxLength={200} required />
            <label htmlFor="doccategory">{t("docCategory")}</label>
            <select id="doccategory" name="doccategory">
              {CATEGORIES.map((c) => <option key={c} value={c}>{t(`c_${c}` as Key)}</option>)}
            </select>
            <label htmlFor="docexpires">{t("docExpires")}</label>
            <input id="docexpires" name="docexpires" type="date" />
            <label htmlFor="docfile">{t("docFile")}</label>
            <input id="docfile" name="docfile" type="file" required />
            <p className="muted">{t("versionHelp")}</p>
            <button type="submit" className="primary wide" disabled={busy}>{t("save")}</button>
          </form>
        </Drawer>
      )}
    </>
  );
}
