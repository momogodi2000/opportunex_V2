"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import questions from "../../lib/questions.json";
import { Item, Key, useApp } from "../ui";
import { AiHelp } from "./ai";
import type { Rec } from "./records";
import Records from "./records";

const TYPES = ["job", "internship", "scholarship", "research", "eoi", "email", "recommendation"];

/** Lettres : un brouillon tiré du profil, à corriger puis à enregistrer. */
export function Letters() {
  const { t, run, busy, say, lang } = useApp();
  const [items, setItems] = useState<Item[]>([]);
  const [letters, setLetters] = useState<Rec[]>([]);
  const [current, setCurrent] = useState<{ id: number; type: string; title: string; body: string; url?: string } | null>(null);
  const load = async () => setLetters(await invoke<Rec[]>("record_list", { kind: "letter", query: "" }));
  useEffect(() => void run(async () => {
    const all = { category: null, level: null, funding: null, audience: null, remote: false, countries: [], keywords: [] };
    setItems(await invoke<Item[]>("search_run", { filters: all }));
    await load();
  }), []);

  const save = async () => {
    const id = await invoke<number>("record_save", {
      record: { id: current!.id, kind: "letter", title: current!.title, values: { type: current!.type, body: current!.body } },
    });
    setCurrent({ ...current!, id });
    await load();
    return id;
  };

  return (
    <>
      <h1>{t("navLetters")}</h1>
      <p className="muted">{t("lettersHelp")}</p>
      <form className="panel inline" onSubmit={(e) => {
        e.preventDefault();
        const form = e.currentTarget;
        const type = field(form, "letterType");
        const notice = items.find((i) => String(i.id) === field(form, "letterNotice"));
        void run(async () => {
          const body = await invoke<string>("letter_draft", { kind: type, lang, opportunity: notice?.id ?? null });
          const title = `${t(`lt_${type}` as Key)}${notice ? ` : ${notice.title}` : ""}`.slice(0, 200);
          setCurrent({ id: 0, type, title, body, url: notice?.url });
        });
      }}>
        <div>
          <label htmlFor="letterType">{t("f_type")}</label>
          <select id="letterType" name="letterType">
            {TYPES.map((v) => <option key={v} value={v}>{t(`lt_${v}` as Key)}</option>)}
          </select>
        </div>
        <div>
          <label htmlFor="letterNotice">{t("letterFor")}</label>
          <select id="letterNotice" name="letterNotice">
            <option value="">{t("noNotice")}</option>
            {items.map((i) => <option key={i.id} value={i.id}>{i.title.slice(0, 80)}</option>)}
          </select>
        </div>
        <button type="submit" className="primary" disabled={busy}>{t("newDraft")}</button>
      </form>

      {current && (
        <div className="editor">
          <label htmlFor="letterTitle">{t("f_title")}</label>
          <input id="letterTitle" maxLength={200} value={current.title} onChange={(e) => setCurrent({ ...current, title: e.target.value })} />
          <label htmlFor="letterBody">{t("f_body")}</label>
          <textarea id="letterBody" rows={18} maxLength={20000} value={current.body} onChange={(e) => setCurrent({ ...current, body: e.target.value })} />
          <AiHelp task="letter" text={current.body} apply={(body) => setCurrent({ ...current, body })} />
          {/\[[^\]]+\]/.test(current.body) && <p className="notice">{t("blanksLeft", { n: current.body.match(/\[[^\]]+\]/g)!.length })}</p>}
          <p className="muted" id="officialChannel">{t("officialChannel")}{current.url && <> <span className="address">{current.url}</span></>}</p>
          <div className="row">
            <button type="button" className="primary" disabled={busy || !current.title.trim()} onClick={() => void run(async () => {
              await save();
              say("saved");
            })}>{t("save")}</button>
            <button type="button" disabled={busy || !current.title.trim()} onClick={() => void run(async () => {
              const record = await save();
              say("exported", { path: await invoke<string>("letter_export", { record }) });
            })}>{t("exportDocx")}</button>
            {current.id !== 0 && (
              <button type="button" className="ghost" disabled={busy} onClick={() => void run(async () => {
                await invoke("record_remove", { record: current.id });
                setCurrent(null);
                await load();
              })}>{t("remove")}</button>
            )}
          </div>
        </div>
      )}

      <ul className="records">
        {letters.map((l) => (
          <li key={l.id}>
            <button type="button" onClick={() => setCurrent({ id: l.id, type: l.values.type ?? "job", title: l.title, body: l.values.body ?? "" })}>
              <strong>{l.title}</strong>
              <span className="muted">{new Date(l.updated_at * 1000).toLocaleDateString(lang)}</span>
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}

type Theme = keyof typeof questions;

/** Entraînement : une question tirée, un chronomètre, une réponse STAR et une auto-évaluation. */
export function Interview() {
  const { t, run, busy, say, lang } = useApp();
  const [theme, setTheme] = useState<Theme>("general");
  const [question, setQuestion] = useState("");
  const [seconds, setSeconds] = useState(0);
  const [running, setRunning] = useState(false);
  const [round, setRound] = useState(0);
  const [parts, setParts] = useState<string[]>([]);
  const [notes, setNotes] = useState<string[] | null>(null);
  const [items, setItems] = useState<Item[]>([]);
  const [prepared, setPrepared] = useState<{ question: string; hint: string }[]>([]);
  const [hint, setHint] = useState("");
  const draft = parts.some(Boolean) ? `${question}\n\n${parts.join("\n")}` : "";
  useEffect(() => void run(async () => {
    const all = { category: null, level: null, funding: null, audience: null, remote: false, countries: [], keywords: [] };
    setItems(await invoke<Item[]>("search_run", { filters: all }));
  }), []);
  const list = questions[theme][lang === "en" ? "en" : "fr"];

  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => setSeconds((s) => s + 1), 1000);
    return () => window.clearInterval(timer);
  }, [running]);

  const start = (next: string, advice: string) => {
    setQuestion(next);
    setHint(advice);
    setSeconds(0);
    setParts([]);
    setNotes(null);
    setRunning(true);
  };
  const draw = () => {
    const others = list.filter((q) => q !== question);
    start(others[Math.floor(Math.random() * others.length)], "");
  };

  return (
    <>
      <h1>{t("navInterview")}</h1>
      <p className="muted">{t("interviewHelp")}</p>
      <div className="bar">
        <div>
          <label htmlFor="theme">{t("theme")}</label>
          <select id="theme" value={theme} onChange={(e) => { setTheme(e.target.value as Theme); setQuestion(""); setRunning(false); }}>
            {(Object.keys(questions) as Theme[]).map((k) => <option key={k} value={k}>{t(`q_${k}` as Key)}</option>)}
          </select>
        </div>
        <button type="button" className="primary" onClick={draw}>{t("drawQuestion")}</button>
      </div>
      <div className="bar">
        <div>
          <label htmlFor="prepareFor">{t("prepareFor")}</label>
          <select id="prepareFor" defaultValue="" onChange={(e) => {
            const opportunity = Number(e.target.value);
            if (!opportunity) return setPrepared([]);
            void run(async () => setPrepared(await invoke("interview_prepare", { lang, opportunity })));
          }}>
            <option value="">{t("noNotice")}</option>
            {items.map((i) => <option key={i.id} value={i.id}>{i.title.slice(0, 80)}</option>)}
          </select>
        </div>
      </div>
      {prepared.length > 0 && (
        <ul className="records" id="prepared">
          {prepared.map((p) => (
            <li key={p.question}>
              <button type="button" onClick={() => start(p.question, p.hint)}>
                <strong>{p.question}</strong>
                <span className="muted">{p.hint}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {question && (
        <form className="editor" onInput={(e) => {
          const values = new FormData(e.currentTarget);
          setParts(["situation", "task", "action", "result"].map((n) => String(values.get(`q_${n}`) ?? "")));
          setNotes(null);
        }} onSubmit={(e) => {
          e.preventDefault();
          const form = e.currentTarget;
          void run(async () => {
            const values = Object.fromEntries(["situation", "task", "action", "result", "rating"].map((n) => [n, field(form, `q_${n}`)]));
            await invoke("record_save", {
              record: { id: 0, kind: "answer", title: question.slice(0, 200), values: { ...values, seconds: String(seconds) } },
            });
            setRunning(false);
            setQuestion("");
            setRound(round + 1);
            say("saved");
          });
        }}>
          <h2>{question}</h2>
          {hint && <p className="muted">{hint}</p>}
          <p className="timer" aria-live="off">
            {Math.floor(seconds / 60)}:{String(seconds % 60).padStart(2, "0")}
            <button type="button" className="ghost" onClick={() => setRunning(!running)}>{t(running ? "pauseTimer" : "resumeTimer")}</button>
          </p>
          {seconds > 120 && <p className="notice">{t("tooLong")}</p>}
          {(["situation", "task", "action", "result"] as const).map((n) => (
            <div key={n}>
              <label htmlFor={`q_${n}`}>{t(`f_${n}` as Key)}</label>
              <textarea id={`q_${n}`} name={`q_${n}`} rows={3} maxLength={20000} />
            </div>
          ))}
          <button type="button" disabled={busy || !draft} onClick={() => void run(async () => setNotes(await invoke<string[]>("interview_clarity", { parts, lang })))}>
            {t("checkClarity")}
          </button>
          {notes && (
            <ul id="clarity" aria-live="polite">
              {(notes.length ? notes : ["ok"]).map((n) => <li key={n}>{t(`clear_${n}` as Key)}</li>)}
            </ul>
          )}
          <AiHelp task="answer" text={draft} />
          <label htmlFor="q_rating">{t("selfRating")}</label>
          <select id="q_rating" name="q_rating" defaultValue="3">
            {[1, 2, 3, 4, 5].map((n) => <option key={n} value={n}>{n}/5</option>)}
          </select>
          <button type="submit" className="primary wide" disabled={busy}>{t("keepAnswer")}</button>
        </form>
      )}
      <Records key={round} group="career" only="answer" />
      <Records group="career" only="prep" />
      <Records group="career" only="offer" />
    </>
  );
}
