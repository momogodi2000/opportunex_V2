"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import CvScreen from "./screens/cv";
import Agenda from "./screens/agenda";
import Documents from "./screens/documents";
import Records from "./screens/records";
import { Interview, Letters } from "./screens/studio";
import Stats from "./screens/stats";
import Career from "./screens/career";
import Explore from "./screens/explore";
import Home from "./screens/home";
import Settings from "./screens/settings";
import Sources from "./screens/sources";
import Support from "./screens/support";
import { OfficialPortal } from "./official-portal";
import Safety from "./screens/safety";
import Palette from "./palette";
import Freelance from "./screens/freelance";
import Simple from "./screens/simple";
import Tracking from "./screens/tracking";
import Verify from "./screens/verify";
import WatchScreen from "./screens/watch";
import ProfileEditor from "./profile";
import { Icon, IconName, Key, Lang, transition, useApp } from "./ui";

export type Status = { id: string; name: string; email: string; lock_minutes: number };
export type Page = "home" | "explore" | "watch" | "agenda" | "documents" | "desk" | "growth" | "projects" | "tracking" | "stats" | "letters" | "interview" | "verify" | "career" | "cv" | "sources" | "profile" | "support" | "safety" | "freelance" | "settings";

const NAV: [Page & IconName, Key][] = [
  ["home", "navHome"], ["explore", "navExplore"], ["watch", "navWatch"], ["tracking", "navTracking"], ["stats", "navStats"], ["verify", "navVerify"], ["safety", "navSafety"],
  ["agenda", "navAgenda"], ["documents", "navDocuments"], ["desk", "group_desk"], ["growth", "group_career"],
  ["projects", "group_projects"], ["freelance", "group_freelance"],
  ["career", "navCareer"], ["cv", "navCv"], ["letters", "navLetters"], ["interview", "navInterview"], ["sources", "navSources"], ["profile", "myProfile"],
  ["support", "navSupport"], ["settings", "navSettings"],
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
  // Le mode simple est un choix de cet appareil, repris à chaque ouverture.
  const [simple, setSimple] = useState(() => window.localStorage.getItem("simple") === "1");
  const chooseSimple = (on: boolean) => {
    window.localStorage.setItem("simple", on ? "1" : "");
    transition(() => setSimple(on));
  };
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
      case "stats": return <Stats />;
      case "letters": return <Letters />;
      case "interview": return <Interview />;
      case "support": return <Support />;
      case "safety": return <Safety />;
      case "freelance": return <Freelance />;
      case "agenda": return <Agenda />;
      case "documents": return <Documents />;
      case "desk": return <Records key="desk" group="desk" />;
      case "growth": return <Records key="growth" group="career" />;
      case "projects": return <Records key="projects" group="projects" />;
      case "tracking": return <Tracking go={open} />;
      case "verify": return <Verify />;
      case "career": return <Career go={open} />;
      case "cv": return <CvScreen go={open} />;
      case "sources": return <Sources />;
      case "profile":
        return <ProfileEditor lang={lang} t={t} heading={heading} run={run} busy={busy} close={() => open("home")} />;
      case "settings": return <Settings status={status} leave={leave} changeLang={changeLang} simple={() => chooseSimple(true)} />;
    }
  };

  const lock = () => void run(async () => {
    await invoke("vault_lock");
    await leave();
  });

  if (simple) return <Simple full={() => chooseSimple(false)} lock={lock} />;

  return (
    <div className="shell">
      <a className="skip" href="#content" onClick={(e) => { e.preventDefault(); main.current?.focus(); }}>{t("skip")}</a>
      <Palette commands={[
        ...NAV.map(([id, label]) => ({ id, icon: id, label: t(label), act: () => open(id) })),
        { id: "simple", icon: "home" as const, label: t("simpleMode"), act: () => chooseSimple(true) },
        { id: "lock", icon: "lock" as const, label: t("lock"), act: lock },
      ]} />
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
        <small className="hint">{t("paletteHint")}</small>
        <button type="button" className="lock" onClick={lock}>
          <Icon name="lock" />
          <span>{t("lock")}</span>
        </button>
      </nav>
      <main className="page" id="content" ref={main} tabIndex={-1}>
        <OfficialPortal en={lang === "en"} />
        <div className="page-inner" key={page}>{content()}</div>
      </main>
    </div>
  );
}
