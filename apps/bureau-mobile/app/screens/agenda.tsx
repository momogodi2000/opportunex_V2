"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Icon, Key, transition, useApp } from "../ui";
import Detail from "./detail";

type Entry = { date: string; time: string; kind: string; title: string; record_id: number | null; opportunity_id: number | null };

const iso = (y: number, m: number, d: number) => {
  const date = new Date(Date.UTC(y, m, d));
  return date.toISOString().slice(0, 10);
};

export default function Agenda() {
  const { t, run, busy, say, lang } = useApp();
  const now = new Date();
  const today = iso(now.getFullYear(), now.getMonth(), now.getDate());
  const [month, setMonth] = useState({ y: now.getFullYear(), m: now.getMonth() });
  const [entries, setEntries] = useState<Entry[]>([]);
  const [picked, setPicked] = useState<string | null>(null);
  const [open, setOpen] = useState<number | null>(null);

  // La grille commence le lundi et couvre six semaines.
  const lead = (new Date(Date.UTC(month.y, month.m, 1)).getUTCDay() + 6) % 7;
  const days = Array.from({ length: 42 }, (_, i) => iso(month.y, month.m, 1 - lead + i));
  const load = () => run(async () => {
    const next = await invoke<Entry[]>("agenda_view", { from: days[0], to: days[41] });
    transition(() => setEntries(next));
  });
  useEffect(() => void load(), [month.y, month.m]);

  const step = (n: number) => {
    const d = new Date(Date.UTC(month.y, month.m + n, 1));
    setPicked(null);
    setMonth({ y: d.getUTCFullYear(), m: d.getUTCMonth() });
  };
  const label = (date: string, options: Intl.DateTimeFormatOptions) =>
    new Date(`${date}T12:00:00`).toLocaleDateString(lang, options);
  const listed = entries.filter((e) => (picked ? e.date === picked : e.date.slice(0, 7) === days[15].slice(0, 7)));

  return (
    <>
      <h1>{t("navAgenda")}</h1>
      <div className="bar">
        <div className="row">
          <button type="button" className="icon-only" aria-label={t("previousMonth")} onClick={() => step(-1)}>‹</button>
          <strong className="month">{label(days[15], { month: "long", year: "numeric" })}</strong>
          <button type="button" className="icon-only" aria-label={t("nextMonth")} onClick={() => step(1)}>›</button>
        </div>
        <button type="button" disabled={busy} onClick={() => void run(async () => {
          say("exported", { path: await invoke<string>("agenda_export") });
        })}><Icon name="agenda" />{t("exportIcs")}</button>
      </div>
      <div className="calendar">
        {days.slice(0, 7).map((d) => <span key={d} className="muted">{label(d, { weekday: "short" })}</span>)}
        {days.map((d) => {
          const here = entries.filter((e) => e.date === d);
          return (
            <button type="button" key={d} aria-pressed={picked === d}
              aria-label={`${label(d, { dateStyle: "full" })}, ${here.length}`}
              className={`${d.slice(0, 7) === days[15].slice(0, 7) ? "" : "outside"}${d === today ? " today" : ""}`}
              onClick={() => setPicked(picked === d ? null : d)}>
              <span>{Number(d.slice(8))}</span>
              {here.slice(0, 3).map((e, i) => <small key={i} className={e.kind}>{e.title}</small>)}
              {here.length > 3 && <small>+{here.length - 3}</small>}
            </button>
          );
        })}
      </div>
      <p className="muted">{t("agendaHelp")}</p>
      {listed.length === 0 ? <p className="muted">{t("nothingPlanned")}</p> : (
        <ul className="alerts">
          {listed.map((e, i) => (
            <li key={i}>
              <button type="button" disabled={e.opportunity_id === null} onClick={() => setOpen(e.opportunity_id)}>
                <span className="kind">{label(e.date, { dateStyle: "medium" })} {e.time}</span>
                <span className="row-title">{e.title}</span>
                <small className="muted">{t(`a_${e.kind}` as Key)}</small>
              </button>
            </li>
          ))}
        </ul>
      )}
      {open !== null && <Detail id={open} close={() => { setOpen(null); void load(); }} />}
    </>
  );
}
