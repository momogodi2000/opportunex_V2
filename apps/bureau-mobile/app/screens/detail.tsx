"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { AiHelp } from "./ai";
import Dossier from "./dossier";
import { Bars, Deadline, Drawer, Icon, Item, Key, useApp } from "../ui";

type Report = { score: number; level: string; signals: { code: string; points: number }[] };
type Fit = {
  score: number; eligibility: string; missing: string[];
  lines: { criterion: string; weight: number; percent: number | null }[];
};
type Data = { item: Item; fit: Fit; risk: Report; summary: string[] };
type Analysis = {
  analysis: { deadline: string | null; eligibility: string[]; benefits: string[]; procedure: string[]; contacts: string[]; missing: string[] };
  checklist: { category: string; source: string; held: boolean }[];
};
type Coverage = { percent: number | null; found: string[]; missing: string[] };

const CRITERIA: Record<string, Key> = {
  "Compétences": "critSkills", "Formation": "critEducation", "Expérience": "critExperience",
  "Lieu": "critPlace", "Langues": "critLanguages", "Objectifs": "critGoals",
};

export function Risk({ report }: { report: Report }) {
  const { t } = useApp();
  return (
    <div className={`risk ${report.level}`}>
      <div className="risk-head">
        <Bars value={report.score} tone="danger" label={t("riskLabel")} big />
        <p>
          <strong>{t(`risk_${report.level}` as Key)}</strong>
          <span>{t("riskScore", { score: report.score })}</span>
        </p>
      </div>
      <ul>{report.signals.map((s) => <li key={s.code}>{t(`scam_${s.code}` as Key)}</li>)}</ul>
      {report.signals.length > 0 && (
        <>
          <p><strong>{t("whatToDo")}</strong></p>
          <ol>{(["step1", "step2", "step3", "step4"] as const).map((k) => <li key={k}>{t(k)}</li>)}</ol>
        </>
      )}
      <p className="muted">{t("riskNote")}</p>
    </div>
  );
}

/** Texte court à transmettre à un proche : ni nom, ni profil. */
function WarnCard({ title, host, report }: { title: string; host: string; report: Report }) {
  const { t, say } = useApp();
  const [open, setOpen] = useState(false);
  const text = [t("warnIntro"), `« ${title} » (${host})`, ...report.signals.map((s) => `- ${t(`scam_${s.code}` as Key)}`), t("warnAdvice")].join("\n");
  if (!open) return <button type="button" onClick={() => setOpen(true)}>{t("warnShare")}</button>;
  return (
    <div id="warnCard">
      <label htmlFor="warnText">{t("warnShare")}</label>
      <textarea id="warnText" readOnly rows={8} value={text} onFocus={(e) => e.currentTarget.select()} />
      <button type="button" onClick={() => void navigator.clipboard.writeText(text).then(() => say("copied"), () => say("copyByHand"))}>{t("copyText")}</button>
    </div>
  );
}

export default function Detail({ id, close }: { id: number; close: () => void }) {
  const { t, run, busy, say, lang } = useApp();
  const [data, setData] = useState<Data | null>(null);
  const [coverage, setCoverage] = useState<Coverage | null>(null);
  const [analysis, setAnalysis] = useState<Analysis | null>(null);
  // Un lien à risque élevé ne s'ouvre qu'après un second geste.
  const [warned, setWarned] = useState(false);
  const load = () => run(async () => setData(await invoke<Data>("opportunity_detail", { opportunity: id })));
  useEffect(() => void load(), [id]);
  // Voix installées sur l'appareil seulement : aucun texte ne part en ligne pour être lu.
  const [speaking, setSpeaking] = useState(false);
  useEffect(() => () => window.speechSynthesis?.cancel(), [id]);
  const readAloud = () => {
    if (speaking) {
      window.speechSynthesis.cancel();
      return setSpeaking(false);
    }
    const voices = window.speechSynthesis.getVoices().filter((v) => v.localService);
    const voice = voices.find((v) => v.lang.startsWith(lang)) ?? voices[0];
    if (!voice || !data) return say("noVoice");
    const words = new SpeechSynthesisUtterance(`${data.item.title}. ${data.item.organisation}. ${data.item.body}`);
    words.voice = voice;
    words.lang = voice.lang;
    words.onend = words.onerror = () => setSpeaking(false);
    window.speechSynthesis.cancel();
    window.speechSynthesis.speak(words);
    setSpeaking(true);
  };

  return (
    <Drawer title={data?.item.title ?? t("loading")} close={close}>
      {!data ? <p>{t("loading")}</p> : (
        <>
          <h2>{data.item.title}</h2>
          <p className="muted">
            {data.item.organisation || new URL(data.item.url).hostname}
            <br />
            {t("readOn", { date: new Date(data.item.checked_at * 1000).toLocaleDateString(lang) })}
          </p>
          <Deadline item={data.item} />
          <div className="row">
            <button type="button" className="primary" disabled={busy} onClick={() => void run(async () => {
              await invoke(data.item.tracked ? "unfollow" : "follow", { opportunity: id });
              say(data.item.tracked ? "unfollowed" : "followed");
              await load();
            })}>{t(data.item.tracked ? "stopFollowing" : "followButton")}</button>
            <button type="button" className={warned ? "danger" : ""} onClick={() => {
              if (data.risk.level === "RisqueEleve" && !warned) return setWarned(true);
              setWarned(false);
              void run(async () => { await invoke("opportunity_open", { opportunity: id }); });
            }}>
              <Icon name="out" />{t(warned ? "openAnyway" : "openSource")}
            </button>
            <button type="button" disabled={busy} onClick={() => void run(async () => {
              // La fiche imprimée porte aussi la liste des pièces demandées.
              if (!analysis) setAnalysis(await invoke<Analysis>("insight_analyze", { opportunity: id }));
              requestAnimationFrame(() => requestAnimationFrame(() => window.print()));
            })}>{t("printSheet")}</button>
            <button type="button" disabled={busy} onClick={() => void run(async () => {
              say("exported", { path: await invoke<string>("share_export", { opportunity: id }) });
            })}>{t("shareFile")}</button>
            <button type="button" aria-pressed={speaking} onClick={readAloud}>{t(speaking ? "stopReading" : "readAloud")}</button>
          </div>
          {warned && <p className="notice" role="alert">{t("riskyLink")}</p>}
          <p className="address">{data.item.url}</p>
          {data.summary.length > 0 && (
            <section id="summary">
              <h3>{t("summaryTitle")}</h3>
              <p className="muted">{t("summaryNote")}</p>
              <ul>{data.summary.map((line) => <li key={line}>{line}</li>)}</ul>
            </section>
          )}
          {data.item.body && <p className="body">{data.item.body}</p>}

          <Dossier id={id} tracked={data.item.tracked} />

          <h3>{t("analysisTitle")}</h3>
          {!analysis ? (
            <button type="button" disabled={busy} onClick={() => void run(async () => setAnalysis(await invoke<Analysis>("insight_analyze", { opportunity: id })))}>
              {t("analyzeButton")}
            </button>
          ) : (
            <div className="analysis">
              <p className="muted">{t("analysisNote")}</p>
              {(["eligibility", "benefits", "procedure", "contacts"] as const).map((part) => analysis.analysis[part].length > 0 && (
                <section key={part}>
                  <h4>{t(`an_${part}` as Key)}</h4>
                  <ul>{analysis.analysis[part].map((line) => <li key={line}>{line}</li>)}</ul>
                </section>
              ))}
              {analysis.checklist.length > 0 && (
                <section>
                  <h4>{t("an_documents")}</h4>
                  <ul className="checklist">
                    {analysis.checklist.map((p) => (
                      <li key={p.category} className={p.held ? "held" : ""}>
                        <strong>{t(`c_${p.category}` as Key)}</strong> <span className="pill">{t(p.held ? "docHeld" : "docMissing")}</span>
                        <small className="muted">{p.source}</small>
                      </li>
                    ))}
                  </ul>
                  <button type="button" disabled={busy} onClick={() => void run(async () => {
                    const made = await invoke<number>("insight_plan", {
                      opportunity: id,
                      titles: analysis.checklist.map((p) => t("prepareDoc", { doc: t(`c_${p.category}` as Key) })),
                    });
                    say("tasksMade", { n: made });
                  })}>{t("planDocs")}</button>
                </section>
              )}
              {analysis.analysis.missing.length > 0 && (
                <p>{t("notStated", { list: analysis.analysis.missing.map((m) => t(`an_${m}` as Key)).join(", ") })}</p>
              )}
            </div>
          )}

          <AiHelp task="notice" text={`${data.item.title}\n${data.item.organisation}\n\n${data.item.body}`} />

          <h3>{t("fitTitle")}</h3>
          <div className="risk-head">
            <Bars value={data.fit.score} label={t("fitTitle")} big />
            <p>
              <strong>{data.fit.score}/100</strong>
              <span>{t(`fit_${data.fit.eligibility}` as Key)}</span>
            </p>
          </div>
          <dl className="criteria">
            {data.fit.lines.map((l) => (
              <div key={l.criterion}>
                <dt>{t(CRITERIA[l.criterion])}</dt>
                <dd>{l.percent === null ? t("notPublished") : `${l.percent} %`}</dd>
              </div>
            ))}
          </dl>
          {data.fit.missing.length > 0 && <p>{t("missingSkills", { list: data.fit.missing.join(", ") })}</p>}

          <h3>{t("cvFit")}</h3>
          {coverage ? (
            <p>
              {coverage.percent === null ? t("cvNoSkills") : t("cvCovers", { percent: coverage.percent })}
              {coverage.missing.length > 0 && ` ${t("cvAdvice", { list: coverage.missing.join(", ") })}`}
            </p>
          ) : (
            <button type="button" onClick={() => void run(async () => setCoverage(await invoke<Coverage>("cv_coverage", { opportunity: id })))}>
              {t("cvCompare")}
            </button>
          )}

          <h3>{t("riskTitle")}</h3>
          <Risk report={data.risk} />
          {data.risk.signals.length > 0 && <WarnCard title={data.item.title} host={new URL(data.item.url).hostname} report={data.risk} />}
        </>
      )}
    </Drawer>
  );
}
