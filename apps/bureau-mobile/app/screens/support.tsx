"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import { Key, useApp } from "../ui";

type Gift = { id: string; amount: number; country: string; state: string; created_at: number; receipt: { currency: string; beneficiary: string; paid_at: number } | null };
type View = { open: boolean; countries: [string, string][]; gifts: Gift[] };
const DONE = ["recu", "rembourse", "echoue", "annule", "expire"];

/** Don volontaire par GeniusPay. Il ne débloque aucune fonction. */
export default function Support() {
  const { t, run, busy, lang } = useApp();
  const [view, setView] = useState<View | null>(null);
  const [country, setCountry] = useState("CM");
  const names = new Intl.DisplayNames([lang], { type: "region" });
  const load = async () => setView(await invoke<View>("gift_view"));
  useEffect(() => void run(load), []);
  if (!view) return <><h1>{t("navSupport")}</h1><p>{t("loading")}</p></>;
  const currency = (code: string) => view.countries.find(([c]) => c === code)?.[1] ?? "";

  return (
    <>
      <h1>{t("navSupport")}</h1>
      <p className="muted">{t("supportIntro")}</p>
      <button disabled={busy} onClick={() => void run(() => invoke("portal_open", { page: "donate" }))}>{lang === "fr" ? "Faire un don sur le portail officiel (GeniusPay)" : "Donate on the official portal (GeniusPay)"}</button>
      <label className="check">
        <input type="checkbox" id="remind" defaultChecked={window.localStorage.getItem("giftReminder") !== null} onChange={(e) => {
          if (e.target.checked) window.localStorage.setItem("giftReminder", "");
          else window.localStorage.removeItem("giftReminder");
        }} />
        {t("giftRemindMe")}
      </label>
      {view.open && (
        <form className="setting" onSubmit={(e) => {
          e.preventDefault();
          const amount = Number(field(e.currentTarget, "amount"));
          void run(async () => {
            try {
              await invoke("gift_pay", { gift: "", amount, country });
            } finally {
              await load();
            }
          });
        }}>
          <label htmlFor="country">{t("supportCountry")}</label>
          <select id="country" value={country} onChange={(e) => setCountry(e.target.value)}>
            {view.countries.map(([code]) => <option key={code} value={code}>{names.of(code)}</option>)}
          </select>
          <label htmlFor="amount">{t("supportAmount", { currency: currency(country) })}</label>
          <input id="amount" name="amount" type="number" min={currency(country) === "EUR" ? 1 : 200} max={currency(country) === "EUR" ? 750 : 500000} step={1} required />
          <button type="submit" disabled={busy}>{t("supportPay")}</button>
          <p className="muted">{t("supportHow")}</p>
        </form>
      )}
      {view.gifts.length > 0 && (
        <ul className="plain">
          {view.gifts.map((g) => (
            <li key={g.id}>
              <span>
                <strong>{g.amount.toLocaleString(lang)} {currency(g.country)}</strong> {t(`gs_${g.state}` as Key)}
                {g.receipt && `. ${t("receiptFor", { name: g.receipt.beneficiary, date: new Date(g.receipt.paid_at * 1000).toLocaleDateString(lang) })}`}
              </span>
              <span className="row">
                <button type="button" className="ghost" disabled={busy || !view.open} onClick={() => void run(async () => {
                  await invoke("gift_check", { gift: g.id });
                  await load();
                })}>{t("supportCheck")}</button>
                {!DONE.includes(g.state) && (
                  <button type="button" className="ghost" disabled={busy || !view.open} onClick={() => void run(async () => {
                    await invoke("gift_pay", { gift: g.id, amount: g.amount, country: g.country });
                    await load();
                  })}>{t("supportResume")}</button>
                )}
              </span>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
