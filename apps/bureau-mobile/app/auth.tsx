"use client";

import { invoke } from "@tauri-apps/api/core";
import { FormEvent, useEffect, useRef, useState } from "react";
import type { Status } from "./shell";
import { Bars, Key, Lang, useApp } from "./ui";

export type Summary = { id: string; name: string };
export type Screen =
  | { at: "loading" }
  | { at: "outside" }
  | { at: "profiles"; list: Summary[] }
  | { at: "create"; list: Summary[] }
  | { at: "phrase"; words: string[]; status: Status }
  | { at: "verify"; words: string[]; status: Status; ask: number[] }
  | { at: "unlock"; profile: Summary; list: Summary[] }
  | { at: "recover"; profile: Summary; list: Summary[] }
  | { at: "restore"; list: Summary[] };

/** Indication seulement : la règle (12 caractères) est appliquée par le moteur. */
export function strength(password: string): number {
  if (password.length < 12) return password.length > 0 ? 1 : 0;
  const kinds = [/[a-z]/, /[A-Z]/, /\d/, /[^A-Za-z0-9]/].filter((r) => r.test(password)).length;
  if (new Set(password).size < 6) return 1;
  return Math.min(4, 2 + Number(password.length >= 16) + Number(kinds >= 3));
}

export const field = (form: HTMLFormElement, name: string) =>
  (form.elements.namedItem(name) as HTMLInputElement).value;

export function NewPassword({ label }: { label: Key }) {
  const { t } = useApp();
  const [value, setValue] = useState("");
  return (
    <>
      <label htmlFor="password">{t(label)}</label>
      <input id="password" name="password" type="password" autoComplete="new-password" minLength={12} required
        value={value} onChange={(e) => setValue(e.target.value)} />
      <div className="hint strength">
        <Bars value={strength(value) * 25} label={t("strength")} />
        <span>{t("strengthHint")}</span>
      </div>
      <label htmlFor="confirm">{t("confirm")}</label>
      <input id="confirm" name="confirm" type="password" autoComplete="new-password" required />
    </>
  );
}

/** La loupe du logo : méridiens qui se tracent, puis barres qui montent. */
function Lens() {
  return (
    <svg className="lens" viewBox="0 0 320 300" aria-hidden="true">
      <g className="draw">
        <circle cx="140" cy="135" r="100" pathLength="1" />
        <circle cx="140" cy="135" r="78" pathLength="1" />
        <ellipse cx="140" cy="135" rx="34" ry="78" pathLength="1" />
        <path d="M62 135h156M74 96h132M74 174h132" pathLength="1" />
        <path d="M69 206 28 260" pathLength="1" className="handle" />
      </g>
      <g className="rise-bars">
        <rect x="176" y="214" width="24" height="52" rx="6" />
        <rect x="208" y="186" width="24" height="80" rx="6" />
        <rect x="240" y="150" width="24" height="116" rx="6" />
      </g>
      <path className="arrow" d="M52 236C140 230 222 170 282 74m-30 6 31-8 3 32" pathLength="1" />
    </svg>
  );
}

export default function Auth({ screen, go, changeLang }: {
  screen: Screen;
  go: (next: Screen | { at: "in"; status: Status }) => void;
  changeLang: (lang: Lang) => void;
}) {
  const { t, run, busy, say, lang } = useApp();
  const heading = useRef<HTMLHeadingElement>(null);
  const [wrong, setWrong] = useState(false);
  const [withPhrase, setWithPhrase] = useState(false);

  useEffect(() => {
    setWrong(false);
    heading.current?.focus();
  }, [screen.at]);

  const submit = (work: (form: HTMLFormElement) => Promise<void>) => (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = event.currentTarget;
    setWrong(false);
    void run(() => work(form));
  };
  const matching = (form: HTMLFormElement) => {
    const same = field(form, "password") === field(form, "confirm");
    if (!same) setWrong(true);
    return same;
  };
  const title = (key: Key) => <h1 ref={heading} tabIndex={-1}>{t(key)}</h1>;
  const main = (label: Key) => (
    <button className="primary wide" type="submit" disabled={busy}>{busy ? t("working") : t(label)}</button>
  );

  const content = () => {
    switch (screen.at) {
      case "loading":
        return <p>{t("loading")}</p>;
      case "outside":
        return <p>{t("outside")}</p>;
      case "profiles":
        return (
          <>
            {title("choose")}
            <ul className="people">
              {screen.list.map((p) => (
                <li key={p.id}>
                  <button type="button" onClick={() => go({ at: "unlock", profile: p, list: screen.list })}>
                    <span className="avatar" aria-hidden="true">{p.name.slice(0, 1).toUpperCase()}</span>
                    {p.name}
                  </button>
                </li>
              ))}
            </ul>
            <button type="button" className="ghost" onClick={() => go({ at: "create", list: screen.list })}>{t("newProfile")}</button>
            <button type="button" className="ghost" onClick={() => go({ at: "restore", list: screen.list })}>{t("restoreOpen")}</button>
          </>
        );
      case "create":
        return (
          <form onSubmit={submit(async (form) => {
            if (!matching(form)) return;
            const created = await invoke<{ status: Status; phrase: string }>("vault_create", {
              name: field(form, "name"), email: field(form, "email"), password: field(form, "password"),
            });
            go({ at: "phrase", words: created.phrase.split(" "), status: created.status });
          })}>
            {title("createTitle")}
            {screen.list.length === 0 && <p className="lead">{t("welcomeText")}</p>}
            <label htmlFor="name">{t("name")}</label>
            <input id="name" name="name" maxLength={80} autoComplete="name" required />
            <label htmlFor="email">{t("email")}</label>
            <input id="email" name="email" type="email" autoComplete="email" />
            <NewPassword label="password" />
            {main("create")}
            {screen.list.length > 0 && (
              <button type="button" className="ghost" onClick={() => go({ at: "profiles", list: screen.list })}>{t("back")}</button>
            )}
            <button type="button" className="ghost" onClick={() => go({ at: "restore", list: screen.list })}>{t("restoreOpen")}</button>
          </form>
        );
      case "restore":
        return (
          <form onSubmit={submit(async (form) => {
            if (withPhrase && !matching(form)) return;
            const file = (form.elements.namedItem("file") as HTMLInputElement).files?.[0];
            if (!file) return;
            if (file.size > 256 * 1024 * 1024) throw { code: "corrupt" };
            const status = await invoke<Status>("vault_restore", {
              file: Array.from(new Uint8Array(await file.arrayBuffer())),
              phrase: withPhrase ? field(form, "phrase") : null,
              password: field(form, "password"),
            });
            say("restored");
            go({ at: "in", status });
          })}>
            {title("restoreTitle")}
            <p className="lead">{t("restoreText")}</p>
            <label htmlFor="file">{t("backupFile")}</label>
            <input id="file" name="file" type="file" accept=".opxbackup" required />
            <label className="check">
              <input type="checkbox" checked={withPhrase} onChange={(e) => setWithPhrase(e.target.checked)} />
              {t("restoreWithPhrase")}
            </label>
            {withPhrase ? (
              <>
                <label htmlFor="phrase">{t("phrase")}</label>
                <textarea id="phrase" name="phrase" rows={3} autoComplete="off" autoCapitalize="none" spellCheck={false} required />
                <NewPassword label="newPassword" />
              </>
            ) : (
              <>
                <label htmlFor="password">{t("backupPassword")}</label>
                <input id="password" name="password" type="password" autoComplete="current-password" required />
              </>
            )}
            {main("restore")}
            <button type="button" className="ghost" onClick={() => go(screen.list.length
              ? { at: "profiles", list: screen.list } : { at: "create", list: screen.list })}>{t("back")}</button>
          </form>
        );
      case "phrase":
        return (
          <>
            {title("phraseTitle")}
            <p className="lead">{t("phraseWarning")}</p>
            <ol className="words">{screen.words.map((w, i) => <li key={i}>{w}</li>)}</ol>
            <button type="button" className="primary wide" onClick={() => {
              const first = Math.floor(Math.random() * 6);
              go({ at: "verify", words: screen.words, status: screen.status, ask: [first, 6 + Math.floor(Math.random() * 6)] });
            }}>{t("phraseContinue")}</button>
          </>
        );
      case "verify":
        return (
          <form onSubmit={submit(async (form) => {
            const ok = screen.ask.every((i) => field(form, `w${i}`).trim().toLowerCase() === screen.words[i]);
            if (!ok) throw { code: "words" };
            say("welcomeDone");
            go({ at: "in", status: screen.status });
          })}>
            {title("verifyTitle")}
            {screen.ask.map((i) => (
              <div key={i}>
                <label htmlFor={`w${i}`}>{t("word")} {i + 1}</label>
                <input id={`w${i}`} name={`w${i}`} autoComplete="off" autoCapitalize="none" spellCheck={false} required />
              </div>
            ))}
            {main("verify")}
            <button type="button" className="ghost" onClick={() => go({ at: "phrase", words: screen.words, status: screen.status })}>{t("showAgain")}</button>
          </form>
        );
      case "unlock":
        return (
          <form onSubmit={submit(async (form) => {
            const status = await invoke<Status>("vault_unlock", { id: screen.profile.id, password: field(form, "password") });
            go({ at: "in", status });
          })}>
            {title("unlockTitle")}
            <p className="lead">{screen.profile.name}</p>
            <label htmlFor="password">{t("unlockPassword")}</label>
            <input id="password" name="password" type="password" autoComplete="current-password" required />
            {main("unlock")}
            <button type="button" className="ghost" onClick={() => go({ at: "recover", profile: screen.profile, list: screen.list })}>{t("forgot")}</button>
            <button type="button" className="ghost" onClick={() => go({ at: "profiles", list: screen.list })}>{t("back")}</button>
          </form>
        );
      case "recover":
        return (
          <form onSubmit={submit(async (form) => {
            if (!matching(form)) return;
            const status = await invoke<Status>("vault_recover", {
              id: screen.profile.id, phrase: field(form, "phrase"), password: field(form, "password"),
            });
            go({ at: "in", status });
          })}>
            {title("recoverTitle")}
            <p className="lead">{screen.profile.name}</p>
            <label htmlFor="phrase">{t("phrase")}</label>
            <textarea id="phrase" name="phrase" rows={3} autoComplete="off" autoCapitalize="none" spellCheck={false} required />
            <NewPassword label="newPassword" />
            {main("recover")}
            <button type="button" className="ghost" onClick={() => go({ at: "unlock", profile: screen.profile, list: screen.list })}>{t("back")}</button>
          </form>
        );
    }
  };

  return (
    <div className="auth">
      <aside className="auth-brand">
        <span className="brand"><img src="/logo.png" alt="" />Opportunex</span>
        <Lens />
        <p className="motto">{t("motto")}</p>
        <p>{t("mottoText")}</p>
      </aside>
      <main className="auth-main">
        <div className="auth-lang">
          <label htmlFor="lang" className="sr">{t("language")}</label>
          <select id="lang" value={lang} onChange={(e) => changeLang(e.target.value as Lang)}>
            <option value="fr">Français</option>
            <option value="en">English</option>
          </select>
        </div>
        <div className="auth-form" key={screen.at}>
          {wrong && <p className="error" role="alert">{t("mismatch")}</p>}
          {content()}
        </div>
      </main>
    </div>
  );
}
