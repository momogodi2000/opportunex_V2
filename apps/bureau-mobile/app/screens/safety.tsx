"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { Key, useApp } from "../ui";
import { Risk } from "./detail";

type Report = React.ComponentProps<typeof Risk>["report"];

const LESSONS = ["password", "phishing", "momo", "data"] as const;
const EXERCISES = [1, 2, 3, 4, 5, 6] as const;

/** Leçons et exercices, entièrement hors ligne. Le corrigé vient du même bouclier que les annonces. */
export default function Safety() {
  const { t, run, busy } = useApp();
  const [at, setAt] = useState(0);
  const [answer, setAnswer] = useState<{ said: boolean; report: Report } | null>(null);
  const [right, setRight] = useState(0);
  const [done, setDone] = useState(0);
  const text = t(`ex${EXERCISES[at]}` as Key);

  const reply = (said: boolean) => void run(async () => {
    const report = await invoke<Report>("scam_check", { text, url: "" });
    setAnswer({ said, report });
    setDone((n) => n + 1);
    if (said === (report.level !== "AucunSignal")) setRight((n) => n + 1);
  });

  return (
    <>
      <h1>{t("navSafety")}</h1>
      <p className="muted">{t("safetyIntro")}</p>
      {LESSONS.map((l) => (
        <details className="catalogue lesson" key={l}>
          <summary>{t(`lesson_${l}`)}</summary>
          {([1, 2, 3] as const).map((n) => <p key={n}>{t(`lesson_${l}${n}` as Key)}</p>)}
        </details>
      ))}

      <section className="panel quiz" aria-live="polite">
        <h2>{t("quizTitle")}</h2>
        <p className="muted">{t("quizFake", { n: at + 1, total: EXERCISES.length })}</p>
        <blockquote>{text}</blockquote>
        {!answer ? (
          <div className="row">
            <button type="button" className="danger" disabled={busy} onClick={() => reply(true)}>{t("quizWarn")}</button>
            <button type="button" disabled={busy} onClick={() => reply(false)}>{t("quizNone")}</button>
          </div>
        ) : (
          <>
            <p><strong>{t(answer.said === (answer.report.level !== "AucunSignal") ? "quizRight" : "quizWrong")}</strong></p>
            <Risk report={answer.report} />
            <button type="button" className="primary" onClick={() => {
              setAnswer(null);
              setAt((at + 1) % EXERCISES.length);
            }}>{t("quizNext")}</button>
          </>
        )}
        {done > 0 && <p className="muted">{t("quizScore", { right, done })}</p>}
      </section>
    </>
  );
}
