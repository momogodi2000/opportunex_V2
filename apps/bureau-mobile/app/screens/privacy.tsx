"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Key, useApp } from "../ui";

type View = {
  counts: [string, number][];
  erasable: string[];
  log: { intact: boolean; entries: { seq: number; at: number; action: string; detail: string }[] };
};

/** Ce que l'application garde, ce qu'elle a fait sortir, et comment l'effacer. */
export default function Privacy() {
  const { t, run, busy, say, lang } = useApp();
  const [view, setView] = useState<View | null>(null);
  const [asking, setAsking] = useState<string | null>(null);
  const load = async () => setView(await invoke<View>("privacy_view"));

  return (
    <section className="setting">
      <h2>{t("privacyTitle")}</h2>
      <p className="muted">{t("privacyIntro")}</p>
      <details className="catalogue">
        <summary>{t("policyTitle")}</summary>
        {(["policy1", "policy2", "policy3", "policy4"] as const).map((k) => <p key={k}>{t(k)}</p>)}
        <p className="muted">{t("policyDraft")}</p>
      </details>

      <details className="catalogue" onToggle={(e) => e.currentTarget.open && void run(load)}>
        <summary>{t("inventoryTitle")}</summary>
        {view && (
          <>
            <ul className="plain">
              {view.counts.map(([name, n]) => (
                <li key={name}>
                  <span>{t(`inv_${name}` as Key)} : {n}</span>
                  {view.erasable.includes(name) && n > 0 && (asking === name ? (
                    <span className="row">
                      <button type="button" className="danger" disabled={busy} onClick={() => void run(async () => {
                        await invoke("privacy_erase", { category: name });
                        setAsking(null);
                        say("erased");
                        await load();
                      })}>{t("eraseForGood")}</button>
                      <button type="button" className="ghost" onClick={() => setAsking(null)}>{t("keepData")}</button>
                    </span>
                  ) : (
                    <button type="button" className="ghost" onClick={() => setAsking(name)}>{t("erase")}</button>
                  ))}
                </li>
              ))}
            </ul>
            <h3>{t("journalTitle")}</h3>
            <p className={view.log.intact ? "muted" : "error"}>{t(view.log.intact ? "journalOk" : "journalBroken")}</p>
            {view.log.entries.length === 0 ? <p className="muted">{t("journalEmpty")}</p> : (
              <ul className="plain">
                {view.log.entries.slice(0, 30).map((e) => (
                  <li key={e.seq}>
                    <span>{t(`jr_${e.action}` as Key)} : {e.detail}</span>
                    <span className="muted">{new Date(e.at * 1000).toLocaleString(lang)}</span>
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
      </details>

      <label htmlFor="importFile">{t("importTitle")}</label>
      <input id="importFile" type="file" accept=".json,application/json" disabled={busy} onChange={(e) => {
        const input = e.currentTarget;
        const file = input.files?.[0];
        if (!file) return;
        void run(async () => {
          try {
            if (file.size > 20 * 1024 * 1024) throw { code: "importfile" };
            const done = await invoke<{ notices: number; records: number; skipped: number }>("data_import", { text: await file.text() });
            say("jsonImported", done);
          } finally {
            input.value = "";
          }
        });
      }} />
      <p className="muted">{t("jsonImportHelp")}</p>
    </section>
  );
}
