"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Key, useApp } from "../ui";

export type AiStatus = { off: boolean; providers: string[]; path: string; exposed: boolean; sealed: boolean };

/** Demande d'aide : le destinataire est nommé et l'envoi confirmé à chaque fois. */
export function AiHelp({ task, text, apply }: { task: "letter" | "answer" | "notice"; text: string; apply?: (value: string) => void }) {
  const { t, run, busy, lang } = useApp();
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [asking, setAsking] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [reply, setReply] = useState<{ text: string; by: string } | null>(null);
  useEffect(() => void run(async () => setStatus(await invoke<AiStatus>("ai_status"))), []);

  if (!status || status.providers.length === 0) return null;
  return (
    <div className="ai">
      {!asking && <button type="button" disabled={busy || !text.trim()} onClick={() => setAsking(true)}>{t(`ai_${task}` as Key)}</button>}
      {asking && (
        <div className="notice">
          <p>{t("aiConsent", { provider: status.providers.join(", puis "), n: text.length })}</p>
          <div className="row">
            <button type="button" className="primary" disabled={busy} onClick={() => {
              setWaiting(true);
              void run(async () => {
                try {
                  setReply(await invoke<{ text: string; by: string }>("ai_assist", { task, lang, text }));
                  setAsking(false);
                } finally {
                  setWaiting(false);
                }
              });
            }}>{t(waiting ? "aiWaiting" : "aiSend")}</button>
            <button type="button" className="ghost" disabled={waiting} onClick={() => setAsking(false)}>{t("aiCancel")}</button>
          </div>
        </div>
      )}
      {reply && (
        <div className="ai-reply">
          <p className="muted">{t("aiBy", { provider: reply.by })}</p>
          <p className="body">{reply.text}</p>
          <div className="row">
            {apply && <button type="button" onClick={() => { apply(reply.text); setReply(null); }}>{t("aiUse")}</button>}
            <button type="button" className="ghost" onClick={() => setReply(null)}>{t("aiDiscard")}</button>
          </div>
        </div>
      )}
    </div>
  );
}

/** Dans les réglages : ce qui est configuré et où placer le fichier .env. */
export default function AiSettings() {
  const { t, run } = useApp();
  const [status, setStatus] = useState<AiStatus | null>(null);
  useEffect(() => void run(async () => setStatus(await invoke<AiStatus>("ai_status"))), []);
  const [tests, setTests] = useState<{ name: string; error: string }[] | null>(null);
  return (
    <section className="panel">
      <h2>{t("aiTitle")}</h2>
      <p className="muted">{t("aiHelp")}</p>
      {status && (
        <>
          <label className="check">
            <input type="checkbox" checked={status.off} onChange={(e) => {
              const off = e.target.checked;
              void run(async () => {
                await invoke("ai_switch", { off });
                setStatus(await invoke<AiStatus>("ai_status"));
              });
            }} />
            {t("aiCut")}
          </label>
          <p>{status.off ? t("aiCutDone") : status.providers.length ? t("aiReady", { list: status.providers.join(", ") }) : t("aiOff")}</p>
          <p className="address">{status.path}</p>
          {!status.off && status.providers.length > 0 && (
            <button type="button" onClick={() => void run(async () => setTests(await invoke("ai_test")))}>{t("aiTest")}</button>
          )}
          {tests && !status.off && (
            <ul aria-live="polite">
              {tests.map((p) => <li key={p.name}>{p.name} : {t(p.error ? `aiTest_${p.error}` as Key : "aiTestOk")}</li>)}
            </ul>
          )}
          {status.exposed && (
            <p className="notice">
              {t("keyExposed")}{" "}
              <button type="button" onClick={() => void run(async () => {
                await invoke("ai_key_protect");
                setStatus(await invoke<AiStatus>("ai_status"));
              })}>{t("keyProtect")}</button>
            </p>
          )}
          {status.sealed && (
            <p>
              {t("keySealed")}{" "}
              <button type="button" className="ghost" onClick={() => void run(async () => {
                await invoke("ai_key_forget");
                setStatus(await invoke<AiStatus>("ai_status"));
              })}>{t("keyForget")}</button>
            </p>
          )}
        </>
      )}
    </section>
  );
}
