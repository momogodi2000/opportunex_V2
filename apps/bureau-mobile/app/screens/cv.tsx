"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import type { Page } from "../shell";
import { Key, useApp } from "../ui";
import CvImport from "./cvimport";

type View = { extra: { target: string; phone: string }; text: string; checks: string[] };

const CHECKS: Record<string, Key> = {
  "Écrire le nom et le prénom.": "cvName",
  "Corriger l'adresse électronique.": "cvMail",
  "Ajouter un numéro de téléphone complet.": "cvPhone",
  "Indiquer le poste ou le stage visé.": "cvTarget",
  "Citer au moins quatre compétences réelles.": "cvFewSkills",
  "Garder les vingt compétences les plus utiles.": "cvManySkills",
  "Ajouter un projet personnel, associatif ou scolaire.": "cvProject",
  "Ajouter la formation, même en cours.": "cvEducation",
  "Écrire les dates sous la forme MM/AAAA ou « en cours ».": "cvDates",
  "Décrire au moins un résultat par projet ou emploi.": "cvResults",
  "Raccourcir : viser une ou deux pages.": "cvLong",
  "Retirer les données personnelles inutiles.": "cvPrivate",
  "Remplacer les symboles par du texte.": "cvSymbols",
};

export default function CvScreen({ go }: { go: (page: Page) => void }) {
  const { t, run, busy, say } = useApp();
  const [view, setView] = useState<View | null>(null);
  const load = async () => setView(await invoke<View>("cv_view"));
  useEffect(() => void run(load), []);
  if (!view) return <><h1>{t("navCv")}</h1><p>{t("loading")}</p></>;

  return (
    <>
      <h1>{t("navCv")}</h1>
      <p className="muted">{t("cvHelp")}</p>
      <CvImport done={() => void run(load)} />
      <div className="split">
        <div>
          <form className="panel" onSubmit={(e) => {
            e.preventDefault();
            const form = e.currentTarget;
            void run(async () => {
              setView(await invoke<View>("cv_save", { extra: { target: field(form, "target"), phone: field(form, "phone") } }));
              say("saved");
            });
          }}>
            <label htmlFor="target">{t("cvTargetLabel")}</label>
            <input id="target" name="target" maxLength={120} defaultValue={view.extra.target} />
            <label htmlFor="phone">{t("cvPhoneLabel")}</label>
            <input id="phone" name="phone" type="tel" maxLength={30} defaultValue={view.extra.phone} />
            <div className="row">
              <button type="submit" disabled={busy}>{t("save")}</button>
              <button type="button" onClick={() => go("profile")}>{t("editProfile")}</button>
            </div>
          </form>
          {view.checks.length > 0 && (
            <>
              <h2>{t("cvToFix")}</h2>
              <ul className="todo">{view.checks.map((c) => <li key={c}>{CHECKS[c] ? t(CHECKS[c]) : c}</li>)}</ul>
            </>
          )}
        </div>
        <div>
          <pre className="sheet">{view.text}</pre>
          <button type="button" className="primary wide" disabled={busy} onClick={() => void run(async () => {
            say("cvSaved", { path: await invoke<string>("cv_export") });
          })}>{t("cvExport")}</button>
        </div>
      </div>
    </>
  );
}
