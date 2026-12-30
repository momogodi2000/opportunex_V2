"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { useApp } from "../ui";

type Component = { name: string; version: string };

export default function About() {
  const { t, run, busy, say } = useApp();
  const [list, setList] = useState<Component[] | null>(null);
  return (
    <section className="setting" id="about">
      <h2>{t("aboutTitle")}</h2>
      <p className="muted">{t("reportHelp")}</p>
      <div className="row">
        <button type="button" disabled={busy} onClick={() => void run(async () => {
          say("exported", { path: await invoke<string>("diagnostic_export") });
        })}>{t("reportExport")}</button>
        <button type="button" aria-expanded={list !== null} disabled={busy} onClick={() => {
          if (list) return setList(null);
          void run(async () => setList(await invoke<Component[]>("components")));
        }}>{t("componentsShow")}</button>
      </div>
      {list && (
        <>
          <p role="status">{t("componentsNote", { n: list.length })}</p>
          <ul className="plain" tabIndex={0} aria-label={t("componentsShow")} style={{ maxHeight: "16rem", overflow: "auto" }}>
            {list.map((c) => <li key={`${c.name}@${c.version}`}>{c.name} <span className="muted">{c.version}</span></li>)}
          </ul>
        </>
      )}
    </section>
  );
}
