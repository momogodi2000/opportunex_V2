"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { field } from "../auth";
import { useApp } from "../ui";
import { Risk } from "./detail";
import Records from "./records";

type Price = { work: number; expenses: number; tax: number; total: number };
type Offer = { unpaid: boolean; risk: React.ComponentProps<typeof Risk>["report"] };

export default function Freelance() {
  const { t, run, busy, lang } = useApp();
  const [price, setPrice] = useState<Price | null>(null);
  const [text, setText] = useState("");
  const [offer, setOffer] = useState<Offer | null>(null);
  const money = (n: number) => n.toLocaleString(lang, { maximumFractionDigits: 2 });

  return (
    <>
      <Records group="freelance" />

      <details className="catalogue" id="priceTool">
        <summary>{t("priceTitle")}</summary>
        <form className="setting" onSubmit={(e) => {
          e.preventDefault();
          const form = e.currentTarget;
          const n = (name: string) => Number(field(form, name));
          void run(async () => setPrice(await invoke<Price>("freelance_price", {
            hours: n("hours"), rate: n("rate"), expenses: n("expenses"), tax: n("tax"),
          })));
        }} onChange={() => setPrice(null)}>
          {(["hours", "rate", "expenses", "tax"] as const).map((name) => (
            <div key={name}>
              <label htmlFor={name}>{t(`price_${name}`)}</label>
              <input id={name} name={name} type="number" min={0} max={name === "tax" ? 100 : undefined} step="any" required defaultValue={name === "expenses" || name === "tax" ? 0 : ""} />
            </div>
          ))}
          <p className="muted">{t("priceNote")}</p>
          <button type="submit" disabled={busy}>{t("priceButton")}</button>
          {price && (
            <ul className="plain" aria-live="polite">
              {(["work", "expenses", "tax", "total"] as const).map((k) => (
                <li key={k}><span>{t(`price_out_${k}`)}</span><strong>{money(price[k])}</strong></li>
              ))}
            </ul>
          )}
        </form>
      </details>

      <details className="catalogue" id="offerTool">
        <summary>{t("offerTitle")}</summary>
        <form className="setting" onSubmit={(e) => {
          e.preventDefault();
          void run(async () => setOffer(await invoke<Offer>("freelance_check", { text })));
        }}>
          <label htmlFor="offer">{t("messageLabel")}</label>
          <textarea id="offer" rows={6} required maxLength={20000} value={text}
            onChange={(e) => { setText(e.target.value); setOffer(null); }} />
          <button type="submit" disabled={busy}>{t("analyse")}</button>
        </form>
        {offer && (
          <div aria-live="polite">
            {offer.unpaid && <p className="notice" role="alert">{t("offerUnpaid")}</p>}
            <Risk report={offer.risk} />
          </div>
        )}
      </details>
    </>
  );
}
