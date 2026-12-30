"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { Page } from "../shell";
import { Bars, Empty, Icon, Item, Rows, useApp } from "../ui";
import Detail from "./detail";
import Guide from "./guide";

type Overview = {
  opportunities: number; sources: number; tracked: number; profile_percent: number;
  closing: Item[]; recent: Item[];
};

export default function Home({ name, go }: { name: string; go: (page: Page, search?: string) => void }) {
  const { t, run } = useApp();
  const [data, setData] = useState<Overview | null>(null);
  const [text, setText] = useState("");
  const [open, setOpen] = useState<number | null>(null);
  const [picks, setPicks] = useState<Item[]>([]);
  const [past, setPast] = useState<{ filters: { keywords: string[] } }[]>([]);
  const month = new Date().toISOString().slice(0, 7);
  const [gift, setGift] = useState(() => window.localStorage.getItem("giftReminder"));
  const load = () => void run(async () => {
    setData(await invoke<Overview>("overview"));
    setPicks(await invoke<Item[]>("picks"));
    setPast(await invoke<{ filters: { keywords: string[] } }[]>("history_list"));
  });
  const recent = [...new Set(past.map((p) => p.filters.keywords.join(" ")).filter(Boolean))].slice(0, 5);
  useEffect(load, []);

  return (
    <>
      <header className="hero">
        <h1>{t("hello", { name })}</h1>
        <form className="searchbar" role="search" onSubmit={(e) => {
          e.preventDefault();
          go("explore", text);
        }}>
          <Icon name="explore" />
          <label htmlFor="ask" className="sr">{t("askLabel")}</label>
          <input id="ask" value={text} onChange={(e) => setText(e.target.value)} placeholder={t("askExample")} />
          <button type="submit" className="primary">{t("searchButton")}</button>
        </form>
        <p className="local">{t("localMode")}</p>
      </header>

      {data && (
        <>
          <ul className="facts">
            <li>
              <button type="button" onClick={() => go("profile")}>
                <Bars value={data.profile_percent} label={t("myProfile")} />
                <span>{t("completeness", { percent: data.profile_percent })}</span>
              </button>
            </li>
            <li><button type="button" onClick={() => go("sources")}>{t("countSources", { n: data.sources })}</button></li>
            <li><button type="button" onClick={() => go("explore")}>{t("countNotices", { n: data.opportunities })}</button></li>
            <li><button type="button" onClick={() => go("tracking")}>{t("countTracked", { n: data.tracked })}</button></li>
          </ul>

          {gift !== null && gift !== month && (
            <div className="notice" id="giftReminder">
              <p>{t("giftReminder")}</p>
              <div className="row">
                <button type="button" onClick={() => go("support")}>{t("navSupport")}</button>
                <button type="button" className="ghost" onClick={() => { window.localStorage.setItem("giftReminder", month); setGift(month); }}>{t("giftLater")}</button>
              </div>
            </div>
          )}
          {recent.length > 0 && (
            <div className="chips" aria-label={t("recentSearches")}>
              {recent.map((words) => <button type="button" className="chip" key={words} onClick={() => go("explore", words)}>{words}</button>)}
            </div>
          )}
          {picks.length > 0 && (
            <section id="picks">
              <h2>{t("picksTitle")}</h2>
              <Rows items={picks} open={(i) => setOpen(i.id)} />
            </section>
          )}
          <Guide go={go} done={[data.profile_percent > 0, data.sources > 0, data.opportunities > 0, data.tracked > 0]} />

          {data.opportunities === 0 ? (
            <Empty title={t("emptyTitle")} text={t("emptyText")}>
              <button type="button" className="primary" onClick={() => go("sources")}>{t("addFirstSource")}</button>
            </Empty>
          ) : (
            <div className="two">
              <section>
                <h2>{t("closingSoon")}</h2>
                {data.closing.length ? <Rows items={data.closing} open={(i) => setOpen(i.id)} /> : <p className="muted">{t("nothingClosing")}</p>}
              </section>
              <section>
                <h2>{t("lastRead")}</h2>
                <Rows items={data.recent} open={(i) => setOpen(i.id)} />
              </section>
            </div>
          )}
        </>
      )}
      {open !== null && <Detail id={open} close={() => { setOpen(null); load(); }} />}
    </>
  );
}
