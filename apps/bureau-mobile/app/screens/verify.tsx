"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { transition, useApp } from "../ui";
import { Risk } from "./detail";

export default function Verify() {
  const { t, run, busy } = useApp();
  const [text, setText] = useState("");
  const [url, setUrl] = useState("");
  const [report, setReport] = useState<React.ComponentProps<typeof Risk>["report"] | null>(null);

  return (
    <>
      <h1>{t("navVerify")}</h1>
      <p className="muted">{t("verifyHelp")}</p>
      <div className="split">
        <form className="panel" onSubmit={(e) => {
          e.preventDefault();
          void run(async () => {
            const next = await invoke<NonNullable<typeof report>>("scam_check", { text, url });
            transition(() => setReport(next));
          });
        }}>
          <label htmlFor="message">{t("messageLabel")}</label>
          <textarea id="message" rows={10} required maxLength={20000} value={text}
            onChange={(e) => { setText(e.target.value); setReport(null); }} />
          <label htmlFor="link">{t("linkLabel")}</label>
          <input id="link" value={url} onChange={(e) => { setUrl(e.target.value); setReport(null); }} />
          <button type="submit" className="primary wide" disabled={busy}>{t("analyse")}</button>
        </form>
        <div aria-live="polite">{report && <Risk report={report} />}</div>
      </div>
    </>
  );
}
