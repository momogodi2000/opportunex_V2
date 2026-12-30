"use client";

import { applyDisplay, readDisplay } from "./display";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { useCallback, useEffect, useMemo, useState } from "react";
import en from "../lib/en.json";
import fr from "../lib/fr.json";
import Auth, { Screen } from "./auth";
import Shell, { Status } from "./shell";
import { Context, Key, Lang, transition } from "./ui";

const DICTIONARIES: Record<Lang, Record<string, string>> = { fr, en };

type Failure = { code: string; wait?: number | null; field?: string | null };
type Message = { key: Key; values?: Record<string, string | number>; ok?: boolean; field?: string };
type Where = Screen | { at: "in"; status: Status };

const ERRORS: Record<string, Key> = {
  name: "errorName", email: "errorEmail", weak: "errorWeak", denied: "errorDenied", wait: "errorWait",
  unknown: "errorUnknown", corrupt: "errorCorrupt", disk: "errorDisk", database: "errorDatabase",
  invalid: "errorInvalid", address: "errorAddress", unreachable: "errorUnreachable",
  forbidden: "errorForbidden", nofeed: "errorNoFeed", step: "errorStep", platform: "errorPlatform",
  words: "errorWords", mismatch: "errorMismatch",
  backup: "errorBackup", folder: "errorFolder", noexport: "errorNoExport", input: "errorEntry", compare: "errorCompare", importfile: "errorImport", giftclosed: "supportClosed", giftdown: "errorGiftDown", giftrefused: "errorGiftRefused", giftreceipt: "errorGiftReceipt", giftamount: "errorGiftAmount", ainone: "errorAiNone", aikey: "errorAiKey", aibusy: "errorAiBusy", airefused: "errorAiRefused", aidown: "errorAiDown", ailimit: "errorAiLimit",
  nolinks: "errorNolinks", cvsize: "errorCvSize", cvformat: "errorCvFormat", cvempty: "errorCvEmpty",
};

export default function Page() {
  const [lang, setLang] = useState<Lang>("fr");
  const [screen, setScreen] = useState<Where>({ at: "loading" });
  const [busy, setBusy] = useState(0);
  const [message, setMessage] = useState<Message | null>(null);

  const t = useCallback(
    (key: Key, values: Record<string, string | number> = {}) =>
      Object.entries(values).reduce((s, [k, v]) => s.replace(`{${k}}`, String(v)), DICTIONARIES[lang][key] ?? key),
    [lang],
  );

  const run = useCallback(async (work: () => Promise<void>) => {
    setBusy((n) => n + 1);
    setMessage((m) => (m?.ok ? m : null));
    try {
      await work();
    } catch (error) {
      const failure = error as Failure;
      setMessage({
        key: ERRORS[failure?.code] ?? "errorInternal",
        values: { seconds: failure?.wait ?? "" },
        field: failure?.field ?? undefined,
      });
    } finally {
      setBusy((n) => n - 1);
    }
  }, []);

  const api = useMemo(
    () => ({
      lang, t, run, busy: busy > 0,
      say: (key: Key, values?: Record<string, string | number>) => setMessage({ key, values, ok: true }),
    }),
    [lang, t, run, busy],
  );

  const go = useCallback((next: Where) => {
    transition(() => {
      setMessage((m) => (m?.ok ? m : null));
      setScreen(next);
    });
  }, []);

  const leave = useCallback(async () => {
    const list = await invoke<{ id: string; name: string }[]>("vault_list");
    go(list.length ? { at: "profiles", list } : { at: "create", list });
  }, [go]);

  useEffect(() => {
    const theme = window.localStorage.getItem("theme");
    if (theme) document.documentElement.dataset.theme = theme;
    applyDisplay(readDisplay());
    const saved = window.localStorage.getItem("lang");
    setLang(saved === "en" || saved === "fr" ? saved : navigator.language.startsWith("fr") ? "fr" : "en");
    if (!isTauri()) setScreen({ at: "outside" });
    else void run(leave);
  }, [run, leave]);

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  // Une confirmation s'efface seule ; une erreur reste tant qu'on n'a pas agi.
  useEffect(() => {
    if (!message?.ok) return;
    const timer = window.setTimeout(() => setMessage(null), 6000);
    return () => window.clearTimeout(timer);
  }, [message]);

  const changeLang = (next: Lang) => {
    setLang(next);
    window.localStorage.setItem("lang", next);
  };

  return (
    <Context.Provider value={api}>
      {screen.at === "in" ? (
        <Shell status={screen.status} leave={leave} changeLang={changeLang} />
      ) : (
        <Auth screen={screen} go={go} changeLang={changeLang} />
      )}
      {message && (
        <div className={`toast ${message.ok ? "good" : "bad"}`} role={message.ok ? "status" : "alert"} popover="manual"
          ref={(el) => {
            // Au premier plan, même au-dessus d'un panneau modal.
            if (el && !el.matches(":popover-open")) el.showPopover();
          }}>
          <span>
            {t(message.key, message.values).replace("{field}", message.field ? t(`field_${message.field}` as Key) : "")}
          </span>
          <button type="button" className="ghost" onClick={() => setMessage(null)} aria-label={t("closeButton")}>×</button>
        </div>
      )}
      {busy > 0 && <div className="progress" aria-hidden="true" />}
    </Context.Provider>
  );
}
