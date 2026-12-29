"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import CvScreen from "./screens/cv";
import Career from "./screens/career";
import Explore from "./screens/explore";
import Home from "./screens/home";
import Settings from "./screens/settings";
import Sources from "./screens/sources";
import Tracking from "./screens/tracking";
import Verify from "./screens/verify";
import WatchScreen from "./screens/watch";
import ProfileEditor from "./profile";
import { Icon, IconName, Key, Lang, transition, useApp } from "./ui";

export type Status = { id: string; name: string; email: string; lock_minutes: number };
export type Page = "home" | "explore" | "watch" | "tracking" | "verify" | "career" | "cv" | "sources" | "profile" | "settings";

const NAV: [Page & IconName, Key][] = [
  ["home", "navHome"], ["explore", "navExplore"], ["watch", "navWatch"], ["tracking", "navTracking"], ["verify", "navVerify"],
  ["career", "navCareer"], ["cv", "navCv"], ["sources", "navSources"], ["profile", "myProfile"],
  ["settings", "navSettings"],
];

export default function Shell({ status, leave, changeLang }: {
  status: Status;
  leave: () => Promise<void>;
  changeLang: (lang: Lang) => void;
}) {
  const { t, run, busy, lang } = useApp();
  const [page, setPage] = useState<Page>("home");
  const [query, setQuery] = useState("");
  const [unseen, setUnseen] = useState(0);
  const main = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);

  const open = (next: Page, search = "") => {
    transition(() => {
      setQuery(search);
      setPage(next);
    });
    main.current?.scrollTo(0, 0);
    main.current?.focus({ preventScroll: true });
  };

  // L'activité repousse le verrouillage ; le moteur décide et l'écran suit.
  useEffect(() => {
    let last = 0;
    const touch = () => {
      if (Date.now() - last < 10_000) return;
      last = Date.now();
      void invoke("session_touch");
    };
    const events = ["keydown", "pointerdown", "pointermove"] as const;
    events.forEach((e) => window.addEventListener(e, touch));
    const poll = window.setInterval(async () => {
      if (!(await invoke("session_status"))) await leave();
      else setUnseen(await invoke<number>("alerts_unseen").catch(() => 0));
    }, 5_000);
    return () => {
      events.forEach((e) => window.removeEventListener(e, touch));
      window.clearInterval(poll);
    };
  }, [leave]);

  // Les notifications suivent la langue affichée.
  useEffect(() => void invoke("watch_language", { lang }).catch(() => {}), [lang]);

  const content = () => {
    switch (page) {
      case "home": return <Home name={status.name} go={open} />;
      case "explore": return <Explore initial={query} go={open} />;
      case "watch": return <WatchScreen go={open} seen={() => setUnseen(0)} />;
      case "tracking": return <Tracking go={open} />;
      case "verify": return <Verify />;
      case "career": return <Career go={open} />;
      case "cv": return <CvScreen go={open} />;
      case "sources": return <Sources />;
      case "profile":
        return <ProfileEditor lang={lang} t={t} heading={heading} run={run} busy={busy} close={() => open("home")} />;
      case "settings": return <Settings status={status} leave={leave} changeLang={changeLang} />;
    }
  };

  return (
    <div className="shell">
      <nav className="rail" aria-label={t("navigation")}>
        <span className="brand"><img src="/logo.png" alt="" /><span>Opportunex</span></span>
        <ul>
          {NAV.map(([id, label]) => (
            <li key={id}>
              <button type="button" aria-current={page === id ? "page" : undefined} onClick={() => open(id)}>
                <Icon name={id} />
                <span>{t(label)}</span>
                {id === "watch" && unseen > 0 && (
                  <b className="badge" aria-hidden="true">{unseen > 99 ? "99+" : unseen}</b>
                )}
              </button>
            </li>
          ))}
        </ul>
        <button type="button" className="lock" onClick={() => void run(async () => {
          await invoke("vault_lock");
          await leave();
        })}>
          <Icon name="lock" />
          <span>{t("lock")}</span>
        </button>
      </nav>
      <main className="page" ref={main} tabIndex={-1}>
        <div className="page-inner" key={page}>{content()}</div>
      </main>
    </div>
  );
}
