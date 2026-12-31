"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Key, useApp } from "../ui";

type Stats = {
  notices: number; open_notices: number; closing_30_days: number;
  by_category: [string, number][]; by_organisation: [string, number][];
  by_month: [string, number][]; by_status: [string, number][];
  sent: number; interviews: number; success_percent: number | null; expenses: [string, number][];
};

export default function Statistics() {
  const { t, run, lang } = useApp();
  const [stats, setStats] = useState<Stats | null>(null);
  useEffect(() => void run(async () => setStats(await invoke<Stats>("insight_stats"))), []);

  const tally = (title: Key, rows: [string, number][], name: (key: string) => string) => {
    if (rows.length === 0) return null;
    const top = Math.max(...rows.map(([, n]) => n), 1);
    return (
      <section>
        <h2>{t(title)}</h2>
        <ul className="tally">
          {rows.map(([key, n]) => (
            <li key={key}>
              <span>{name(key)}</span>
              <span>{n}</span>
              <i style={{ width: `${(n / top) * 100}%` }} />
            </li>
          ))}
        </ul>
      </section>
    );
  };

  return (
    <>
      <h1>{t("navStats")}</h1>
      <p className="muted">{t("statsHelp")}</p>
      {!stats ? <p>{t("loading")}</p> : (
        <>
          <dl className="figures">
            {([
              ["stat_notices", stats.notices], ["stat_open", stats.open_notices], ["stat_closing", stats.closing_30_days],
              ["stat_sent", stats.sent], ["stat_interviews", stats.interviews],
              ["stat_success", stats.success_percent === null ? "–" : `${stats.success_percent} %`],
            ] as [Key, number | string][]).map(([label, value]) => (
              <div key={label}><dt>{t(label)}</dt><dd>{value}</dd></div>
            ))}
          </dl>
          {tally("by_status", stats.by_status, (k) => t(`st_${k}` as Key))}
          {tally("by_category", stats.by_category, (k) => (k ? t(`cat_${k}` as Key) : t("unclassified")))}
          {tally("by_organisation", stats.by_organisation, (k) => k)}
          {tally("by_month", stats.by_month, (k) => new Date(`${k}-15T12:00:00`).toLocaleDateString(lang, { month: "long", year: "numeric" }))}
          {stats.expenses.length > 0 && (
            <section>
              <h2>{t("by_expenses")}</h2>
              <p>{stats.expenses.map(([c, n]) => `${n.toLocaleString(lang)} ${c}`).join(", ")}</p>
            </section>
          )}
        </>
      )}
    </>
  );
}
