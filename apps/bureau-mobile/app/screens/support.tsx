"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Key, useApp } from "../ui";

type Gift = { id: string; amount: number; currency: string; state: string; created_at: number; receipt: { beneficiary: string; paid_at: number } | null };

const COUNTRIES = ["CM", "GA", "CG", "TD", "CF", "GQ", "CI", "SN", "BF", "ML", "BJ", "TG", "FR", "BE", "DE", "IT", "ES", "LU"];
const EUROS = ["FR", "BE", "DE", "IT", "ES", "LU"];
const CATEGORIES = ["general", "install", "update", "bug", "payment", "feature", "security", "info"];
const OPEN = ["en_attente_reseau", "a_payer", "en_cours", "a_verifier"];

/** Don volontaire et demande d’assistance. Rien ne part sans un clic. */
export default function Support() {
  const { t, lang, run } = useApp();
  const region = new Intl.DisplayNames([lang], { type: "region" });
  const [gifts, setGifts] = useState<Gift[]>([]);
  const [country, setCountry] = useState("CM");
  const [amount, setAmount] = useState("1000");
  const [giftEmail, setGiftEmail] = useState("");
  const [paying, setPaying] = useState(false);
  const [giftNote, setGiftNote] = useState("");

  const [ticket, setTicket] = useState({ category: "general", email: "", name: "", subject: "", message: "" });
  const [attach, setAttach] = useState(false);
  const [preview, setPreview] = useState("");
  // Le même identifiant sert tant que la demande n’est ni reçue ni modifiée.
  const [ticketId, setTicketId] = useState("");
  const [sending, setSending] = useState(false);
  const [files, setFiles] = useState<File[]>([]);
  const [ticketNote, setTicketNote] = useState("");

  const euro = EUROS.includes(country);
  const presets = euro ? [2, 5, 10, 20] : [500, 1000, 2500, 5000];
  const currency = euro ? "EUR" : ["CM", "GA", "CG", "TD", "CF", "GQ"].includes(country) ? "XAF" : "XOF";

  const refresh = async () => setGifts(await invoke<Gift[]>("gift_view"));
  useEffect(() => void run(refresh), []);
  useEffect(() => setTicketId(""), [lang]);

  function problem(error: unknown) {
    const code = (error as { code?: string }).code ?? "";
    return code.startsWith("portal") ? t(`pe_${code}` as Key) : t("pe_portaldown");
  }

  async function portal(command: "gift_pay" | "gift_check", args: Record<string, unknown>) {
    setPaying(true);
    setGiftNote("");
    try {
      const state = await invoke<string>(command, args);
      setGiftNote(t(command === "gift_pay" && OPEN.includes(state) ? "giftOpened" : (`gs_${state}` as Key)));
    } catch (error) {
      setGiftNote(problem(error));
    }
    setPaying(false);
    await run(refresh);
  }

  function edit(field: keyof typeof ticket, value: string) {
    setTicket({ ...ticket, [field]: value });
    setTicketId("");
    setTicketNote("");
  }

  async function toggle(on: boolean) {
    setAttach(on);
    setTicketId("");
    setPreview(on ? await invoke<string>("support_diagnostics", { locale: lang }) : "");
  }

  function pick(input: HTMLInputElement) {
    const next = [...files, ...Array.from(input.files ?? [])];
    input.value = "";
    setTicketId("");
    if (next.length > 2 || next.reduce((total, f) => total + f.size, 0) > 2 * 1024 * 1024) {
      setTicketNote(t(next.length > 2 ? "ticketTooMany" : "pe_portaltoolarge"));
      return;
    }
    setTicketNote("");
    setFiles(next);
  }

  async function send() {
    const id = ticketId || crypto.randomUUID();
    setTicketId(id);
    setSending(true);
    setTicketNote("");
    try {
      const attachments = await Promise.all(files.map(async (f) => ({ name: f.name, data: Array.from(new Uint8Array(await f.arrayBuffer())) })));
      const sent = await invoke<{ reference: string }>("support_send", { ticket: { ...ticket, id, locale: lang, attachments }, diagnostics: attach });
      setFiles([]);
      setTicketNote(t("ticketSent", { reference: sent.reference }));
      setTicket({ ...ticket, subject: "", message: "" });
      setTicketId("");
    } catch (error) {
      setTicketNote(problem(error));
      // Refus définitif (dont un identifiant déjà pris) : le prochain envoi en prend un neuf.
      if (["portalinput", "portalattachment", "portaltoolarge"].includes((error as { code?: string }).code ?? "")) setTicketId("");
    }
    setSending(false);
  }

  return (
    <>
      <h1>{t("navSupport")}</h1>
      <p className="muted">{t("supportIntro")}</p>

      <form className="setting" onSubmit={(e) => { e.preventDefault(); void portal("gift_pay", { amount: Number(amount), country, email: giftEmail, locale: lang }); }}>
        <h2>{t("giftTitle")}</h2>
        <label htmlFor="giftCountry">{t("supportCountry")}</label>
        <select id="giftCountry" value={country} onChange={(e) => {
          const next = e.target.value;
          if (EUROS.includes(next) !== euro) setAmount(EUROS.includes(next) ? "5" : "1000");
          setCountry(next);
        }}>
          {COUNTRIES.map((c) => <option key={c} value={c}>{region.of(c)}</option>)}
        </select>
        <label htmlFor="amount">{t("supportAmount", { currency })}</label>
        <div className="row">
          {presets.map((p) => (
            <button key={p} type="button" className={amount === String(p) ? undefined : "ghost"} aria-pressed={amount === String(p)} onClick={() => setAmount(String(p))}>{p.toLocaleString(lang)}</button>
          ))}
        </div>
        <input id="amount" type="number" inputMode="numeric" required min={euro ? 1 : 200} max={euro ? 750 : 500000} step={1} value={amount} onChange={(e) => setAmount(e.target.value)} />
        <label htmlFor="giftEmail">{t("giftEmail")}</label>
        <input id="giftEmail" type="email" maxLength={254} value={giftEmail} onChange={(e) => setGiftEmail(e.target.value)} />
        <p className="muted">{t("supportHow")}</p>
        <button type="submit" disabled={paying}>{t("supportPay")}</button>{" "}
        <button type="button" className="ghost" onClick={() => void run(() => invoke("portal_open", { page: "donate" }))}>{t("supportDonate")}</button>
        <p role="status">{giftNote}</p>
        <label className="check">
          <input type="checkbox" id="remind" defaultChecked={window.localStorage.getItem("giftReminder") !== null} onChange={(e) => {
            if (e.target.checked) window.localStorage.setItem("giftReminder", "");
            else window.localStorage.removeItem("giftReminder");
          }} />
          {t("giftRemindMe")}
        </label>
      </form>

      {gifts.length > 0 && (
        <>
          <h2>{t("supportHistory")}</h2>
          <ul className="plain">
            {gifts.map((g) => (
              <li key={g.id}>
                <span>
                  <strong>{g.amount.toLocaleString(lang)} {g.currency}</strong> {t(`gs_${g.state}` as Key)}
                  {g.receipt && `. ${t("receiptFor", { name: g.receipt.beneficiary, date: new Date(g.receipt.paid_at * 1000).toLocaleDateString(lang) })}`}
                </span>{" "}
                <button type="button" className="ghost" disabled={paying} onClick={() => void portal("gift_check", { id: g.id })}>{t("supportCheck")}</button>
              </li>
            ))}
          </ul>
        </>
      )}

      <form className="setting" onSubmit={(e) => { e.preventDefault(); void send(); }}>
        <h2>{t("ticketTitle")}</h2>
        <p className="muted">{t("ticketIntro")}</p>
        <label htmlFor="ticketCategory">{t("ticketCategory")}</label>
        <select id="ticketCategory" value={ticket.category} onChange={(e) => edit("category", e.target.value)}>
          {CATEGORIES.map((c) => <option key={c} value={c}>{t(`tc_${c}` as Key)}</option>)}
        </select>
        <label htmlFor="ticketEmail">{t("ticketEmail")}</label>
        <input id="ticketEmail" type="email" required maxLength={254} value={ticket.email} onChange={(e) => edit("email", e.target.value)} />
        <label htmlFor="ticketName">{t("ticketName")}</label>
        <input id="ticketName" maxLength={80} value={ticket.name} onChange={(e) => edit("name", e.target.value)} />
        <label htmlFor="ticketSubject">{t("ticketSubject")}</label>
        <input id="ticketSubject" required minLength={3} maxLength={150} value={ticket.subject} onChange={(e) => edit("subject", e.target.value)} />
        <label htmlFor="ticketMessage">{t("ticketMessage")}</label>
        <textarea id="ticketMessage" required minLength={10} maxLength={5000} rows={6} value={ticket.message} onChange={(e) => edit("message", e.target.value)} />
        <label className="check">
          <input type="checkbox" checked={attach} onChange={(e) => void run(() => toggle(e.target.checked))} />
          {t("ticketDiagnostics")}
        </label>
        {attach && preview && <pre aria-label={t("ticketDiagnostics")}>{preview}</pre>}
        <label htmlFor="ticketFiles">{t("ticketFiles")}</label>
        <p className="muted">{t("ticketFilesWarning")}</p>
        <input id="ticketFiles" type="file" multiple accept=".png,.jpg,.jpeg,.pdf,.txt,.log" disabled={sending || files.length >= 2} onChange={(e) => pick(e.target)} />
        {files.length > 0 && (
          <ul className="plain">
            {files.map((f, i) => (
              <li key={`${f.name}-${i}`}>
                <span>{f.name} ({Math.ceil(f.size / 1024).toLocaleString(lang)} {t("kilobytes")})</span>{" "}
                <button type="button" className="ghost" disabled={sending} onClick={() => { setFiles(files.filter((_, n) => n !== i)); setTicketId(""); }}>{t("ticketRemove")}</button>
              </li>
            ))}
          </ul>
        )}
        <button type="submit" disabled={sending}>{t("ticketSend")}</button>
        <p role="status">{ticketNote}</p>
      </form>
    </>
  );
}
