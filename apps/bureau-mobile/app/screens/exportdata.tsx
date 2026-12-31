"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import { useApp } from "../ui";

type View = { folder: string; default_folder: string };

export default function ExportData() {
  const { t, run, busy, say } = useApp();
  const [view, setView] = useState<View | null>(null);
  const [agreed, setAgreed] = useState(false);
  const [done, setDone] = useState("");
  useEffect(() => void run(async () => setView(await invoke<View>("export_view"))), []);
  if (!view) return null;

  return (
    <form className="setting" id="export" onSubmit={(e) => {
      e.preventDefault();
      const folderPath = field(e.currentTarget, "exportFolder");
      void run(async () => {
        setDone(await invoke<string>("export_all", { folderPath }));
        say("exportDone");
      });
    }}>
      <h2>{t("exportTitle")}</h2>
      <p className="muted">{t("exportHelp")}</p>
      <label htmlFor="exportFolder">{t("backupFolder")}</label>
      <input id="exportFolder" name="exportFolder" defaultValue={view.folder} placeholder={view.default_folder} />
      <label className="check">
        <input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} />
        {t("exportClear")}
      </label>
      <button type="submit" disabled={busy || !agreed}>{t("exportAll")}</button>
      {done && <p className="muted path">{done}</p>}
    </form>
  );
}
