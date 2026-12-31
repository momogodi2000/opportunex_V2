"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import { Key, useApp } from "../ui";

const CRITERIA: Key[] = ["critSkills", "critEducation", "critExperience", "critPlace", "critLanguages", "critGoals"];
const DEFAULT = [30, 20, 15, 15, 10, 10];

export default function Weights() {
  const { t, run, busy, say } = useApp();
  const [weights, setWeights] = useState<number[] | null>(null);
  const [round, setRound] = useState(0);
  const load = async () => {
    setWeights(await invoke<number[]>("weights_view"));
    setRound((r) => r + 1);
  };
  useEffect(() => void run(load), []);
  if (!weights) return null;
  const save = (next: number[]) => void run(async () => {
    await invoke("weights_save", { weights: next });
    await load();
    say("saved");
  });
  return (
    <form className="setting" id="weights" key={round} onSubmit={(e) => {
      e.preventDefault();
      const form = e.currentTarget;
      save(CRITERIA.map((_, i) => Math.trunc(Number(field(form, `w${i}`)))));
    }}>
      <h2>{t("weightsTitle")}</h2>
      <p className="muted">{t("weightsHelp")}</p>
      {CRITERIA.map((key, i) => (
        <div key={key}>
          <label htmlFor={`w${i}`}>{t(key)}</label>
          <input id={`w${i}`} name={`w${i}`} type="number" min={0} max={100} step={1} defaultValue={weights[i]} required />
        </div>
      ))}
      <div className="row">
        <button type="submit" disabled={busy}>{t("weightsSave")}</button>
        <button type="button" className="ghost" disabled={busy} onClick={() => save(DEFAULT)}>{t("weightsReset")}</button>
      </div>
    </form>
  );
}
