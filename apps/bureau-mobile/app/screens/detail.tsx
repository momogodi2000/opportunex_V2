"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Bars, Deadline, Drawer, Icon, Item, Key, useApp } from "../ui";

type Report = { score: number; level: string; signals: { code: string; points: number }[] };
type Fit = {
  score: number; eligibility: string; missing: string[];
  lines: { criterion: string; weight: number; percent: number | null }[];
};
type Data = { item: Item; fit: Fit; risk: Report };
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
      <p className="muted">{t("riskNote")}</p>
    </div>
  );
}

export default function Detail({ id, close }: { id: number; close: () => void }) {
  const { t, run, busy, say, lang } = useApp();
  const [data, setData] = useState<Data | null>(null);
  const [coverage, setCoverage] = useState<Coverage | null>(null);
  const load = () => run(async () => setData(await invoke<Data>("opportunity_detail", { opportunity: id })));
  useEffect(() => void load(), [id]);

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
            <button type="button" onClick={() => void run(async () => { await invoke("opportunity_open", { opportunity: id }); })}>
              <Icon name="out" />{t("openSource")}
            </button>
          </div>
          <p className="address">{data.item.url}</p>
          {data.item.body && <p className="body">{data.item.body}</p>}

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
        </>
      )}
    </Drawer>
  );
}
