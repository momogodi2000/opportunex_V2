"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { field, NewPassword } from "../auth";
import type { Status } from "../shell";
import { Lang, useApp } from "../ui";

export default function Settings({ status, leave, changeLang }: {
  status: Status;
  leave: () => Promise<void>;
  changeLang: (lang: Lang) => void;
}) {
  const { t, run, busy, say, lang } = useApp();
  const [confirmed, setConfirmed] = useState(false);
  const [round, setRound] = useState(0);

  return (
    <>
      <h1>{t("navSettings")}</h1>
      <p className="muted">{status.name}{status.email && `, ${status.email}`}</p>

      <section className="setting">
        <h2>{t("language")}</h2>
        <label htmlFor="lang" className="sr">{t("language")}</label>
        <select id="lang" value={lang} onChange={(e) => changeLang(e.target.value as Lang)}>
          <option value="fr">Français</option>
          <option value="en">English</option>
        </select>
      </section>

      <form className="setting" onSubmit={(e) => {
        e.preventDefault();
        const minutes = Number(field(e.currentTarget, "minutes"));
        void run(async () => {
          await invoke("set_lock_minutes", { minutes });
          status.lock_minutes = minutes;
          say("saved");
        });
      }}>
        <h2>{t("lockTitle")}</h2>
        <label htmlFor="minutes">{t("lockAfter")}</label>
        <input id="minutes" name="minutes" type="number" min={1} max={240} defaultValue={status.lock_minutes} required />
        <button type="submit" disabled={busy}>{t("save")}</button>
      </form>

      <form className="setting" key={round} onSubmit={(e) => {
        e.preventDefault();
        const form = e.currentTarget;
        void run(async () => {
          if (field(form, "password") !== field(form, "confirm")) throw { code: "mismatch" };
          await invoke("vault_change_password", { old: field(form, "old"), new: field(form, "password") });
          setRound(round + 1);
          say("saved");
        });
      }}>
        <h2>{t("changeTitle")}</h2>
        <label htmlFor="old">{t("oldPassword")}</label>
        <input id="old" name="old" type="password" autoComplete="current-password" required />
        <NewPassword label="newPassword" />
        <button type="submit" disabled={busy}>{t("change")}</button>
      </form>

      <form className="setting danger-zone" onSubmit={(e) => {
        e.preventDefault();
        const password = field(e.currentTarget, "current");
        void run(async () => {
          await invoke("vault_delete", { password });
          await leave();
        });
      }}>
        <h2>{t("deleteTitle")}</h2>
        <p>{t("deleteWarning")}</p>
        <label htmlFor="current">{t("oldPassword")}</label>
        <input id="current" name="current" type="password" autoComplete="current-password" required />
        <label className="check">
          <input type="checkbox" checked={confirmed} onChange={(e) => setConfirmed(e.target.checked)} />
          {t("deleteAsk")}
        </label>
        <button className="danger" type="submit" disabled={busy || !confirmed}>{t("delete")}</button>
      </form>
    </>
  );
}
