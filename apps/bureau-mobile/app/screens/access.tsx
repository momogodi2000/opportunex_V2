"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import { applyDisplay, DISPLAY, readDisplay } from "../display";
import { useApp } from "../ui";

/** Affichage de cet appareil : appliqué aussi avant l'ouverture d'un profil. */
export function Accessibility() {
  const { t } = useApp();
  const [display, setDisplay] = useState(readDisplay);
  const change = (next: typeof display) => {
    setDisplay(next);
    applyDisplay(next);
  };
  return (
    <section className="setting" id="accessibility">
      <h2>{t("accessTitle")}</h2>
      <label htmlFor="textSize">{t("textSize")}</label>
      <select id="textSize" value={display.text} onChange={(e) => change({ ...display, text: e.target.value })}>
        {DISPLAY.text.map((v) => <option key={v} value={v}>{v} %</option>)}
      </select>
      {(["contrast", "motion", "underline"] as const).map((key) => (
        <label className="check" key={key}>
          <input type="checkbox" id={`access_${key}`} checked={display[key]} onChange={(e) => change({ ...display, [key]: e.target.checked })} />
          {t(`access_${key}`)}
        </label>
      ))}
    </section>
  );
}

type Usage = { month: string; bytes: number; saver: boolean; cap_mb: number };

export function DataSaver() {
  const { t, run, busy, say, lang } = useApp();
  const [usage, setUsage] = useState<Usage | null>(null);
  const load = async () => setUsage(await invoke<Usage>("data_view"));
  useEffect(() => void run(load), []);
  if (!usage) return null;
  const save = (saver: boolean, capMb: number) => void run(async () => {
    await invoke("data_save", { saver, capMb });
    await load();
    say("saved");
  });
  return (
    <section className="setting" id="dataSaver">
      <h2>{t("dataTitle")}</h2>
      <p>{t("dataUsed", { mb: (usage.bytes / 1_000_000).toLocaleString(lang, { maximumFractionDigits: 2 }) })}</p>
      <label className="check">
        <input type="checkbox" id="saver" checked={usage.saver} disabled={busy} onChange={(e) => save(e.target.checked, usage.cap_mb)} />
        {t("dataSaver")}
      </label>
      <p className="muted">{t("dataSaverHelp")}</p>
      <form onSubmit={(e) => {
        e.preventDefault();
        save(usage.saver, Math.trunc(Number(field(e.currentTarget, "cap"))));
      }}>
        <label htmlFor="cap">{t("dataCap")}</label>
        <input id="cap" name="cap" type="number" min={0} max={100000} step={1} defaultValue={usage.cap_mb} required />
        <button type="submit" disabled={busy}>{t("save")}</button>
      </form>
    </section>
  );
}
