"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { Page } from "../shell";
import { Bars, Empty, Key, transition, useApp } from "../ui";

type Career = {
  id: string; name: string; name_en: string; family: string; score: number;
  have: string[]; missing: string[]; steps: { week: number; task: string }[];
};
type Orientation = { families: string[]; skills: string[]; paths: Career[] };

const TASKS: [string, Key][] = [
  ["Remplir le profil avec des faits vérifiables", "taskProfile"],
  ["Réaliser : ", "taskBuild"],
  ["Publier une preuve : ", "taskProof"],
  ["Générer et relire le CV", "taskCv"],
  ["Faire un entretien d'essai", "taskInterview"],
  ["Chercher des stages et préparer cinq candidatures ciblées", "taskApply"],
];

export default function CareerScreen({ go }: { go: (page: Page) => void }) {
  const { t, run, lang } = useApp();
  const [data, setData] = useState<Orientation | null>(null);
  const [families, setFamilies] = useState<string[]>([]);
  const [hours, setHours] = useState(8);

  useEffect(() => void run(async () => {
    const next = await invoke<Orientation>("orientation", { families, hours });
    transition(() => setData(next));
  }), [families, hours]);

  const task = (text: string) => {
    const hit = TASKS.find(([start]) => text.startsWith(start));
    return hit ? t(hit[1], { name: text.slice(hit[0].length) }) : text;
  };

  return (
    <>
      <h1>{t("navCareer")}</h1>
      <p className="muted">{t("careerHelp")}</p>
      {data && (
        <>
          <fieldset className="chips">
            <legend>{t("likedFields")}</legend>
            {data.families.map((f) => (
              <label key={f} className={`chip${families.includes(f) ? " on" : ""}`}>
                <input type="checkbox" checked={families.includes(f)}
                  onChange={(e) => setFamilies(e.target.checked ? [...families, f] : families.filter((x) => x !== f))} />
                <span>{f}</span>
              </label>
            ))}
          </fieldset>
          <label htmlFor="hours">{t("hoursPerWeek", { hours })}</label>
          <input id="hours" type="range" min={2} max={40} step={2} value={hours} onChange={(e) => setHours(Number(e.target.value))} />

          {data.paths.length === 0 ? (
            <Empty title={t("noPathTitle")} text={t("noPathText")}>
              <button type="button" className="primary" onClick={() => go("profile")}>{t("myProfile")}</button>
            </Empty>
          ) : (
            <ul className="paths">
              {data.paths.map((p) => (
                <li key={p.id}>
                  <details>
                    <summary>
                      <span>
                        <strong>{lang === "fr" ? p.name : p.name_en}</strong>
                        <small>{p.family}</small>
                      </span>
                      <Bars value={p.score} label={t("closeness", { score: p.score })} />
                    </summary>
                    {p.have.length > 0 && <p>{t("youHave", { list: p.have.join(", ") })}</p>}
                    {p.missing.length > 0 && <p>{t("toLearn", { list: p.missing.join(", ") })}</p>}
                    <ol className="timeline">
                      {p.steps.map((s, i) => (
                        <li key={i}><span>{t("week", { n: s.week })}</span>{task(s.task)}</li>
                      ))}
                    </ol>
                  </details>
                </li>
              ))}
            </ul>
          )}
        </>
      )}
    </>
  );
}
