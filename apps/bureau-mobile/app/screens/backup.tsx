"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import { useApp } from "../ui";

type View = {
  plan: { folder: string; every_days: number; keep: number; last_at: number; last_file: string };
  default_folder: string;
};

export default function Backup() {
  const { t, run, busy, say, lang } = useApp();
  const [view, setView] = useState<View | null>(null);
  const load = async () => setView(await invoke<View>("backup_view"));
  useEffect(() => void run(load), []);
  if (!view) return null;
  const { plan } = view;

  return (
    <section className="setting" id="backup">
      <h2>{t("backupTitle")}</h2>
      <p className="muted">{t("backupHelp")}</p>
      <p className={plan.last_at ? "" : "notice"}>
        {plan.last_at
          ? t("lastBackup", { date: new Date(plan.last_at * 1000).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" }) })
          : t("noBackup")}
      </p>
      {plan.last_file && <p className="muted path">{plan.last_file}</p>}
      <button id="backupNow" type="button" className="primary" disabled={busy} onClick={() => void run(async () => {
        await invoke("backup_now");
        say("backupDone");
        await load();
      })}>{busy ? t("working") : t("backupNow")}</button>

      <form onSubmit={(e) => {
        e.preventDefault();
        const form = e.currentTarget;
        void run(async () => {
          await invoke("backup_settings", {
            folder: field(form, "folder"),
            everyDays: Number(field(form, "every")),
            keep: Number(field(form, "keep")),
          });
          say("saved");
          await load();
        });
      }}>
        <label htmlFor="folder">{t("backupFolder")}</label>
        <input id="folder" name="folder" defaultValue={plan.folder} placeholder={view.default_folder} />
        <label htmlFor="every">{t("backupEvery")}</label>
        <select id="every" name="every" defaultValue={plan.every_days}>
          <option value={0}>{t("never")}</option>
          <option value={1}>{t("daily")}</option>
          <option value={7}>{t("weekly")}</option>
          <option value={30}>{t("monthly")}</option>
        </select>
        <label htmlFor="keep">{t("backupKeep")}</label>
        <input id="keep" name="keep" type="number" min={1} max={50} required defaultValue={plan.keep} />
        <button type="submit" disabled={busy}>{t("save")}</button>
      </form>
    </section>
  );
}
