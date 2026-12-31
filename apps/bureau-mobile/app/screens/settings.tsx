"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { field, NewPassword } from "../auth";
import type { Status } from "../shell";
import { Lang, useApp } from "../ui";
import Backup from "./backup";
import ExportData from "./exportdata";
import Legal from "./legal";
import About from "./about";
import { Accessibility, DataSaver } from "./access";
import AiSettings from "./ai";
import Privacy from "./privacy";
import Security from "./security";
import Weights from "./weights";

export default function Settings({ status, leave, changeLang, simple }: {
  status: Status;
  leave: () => Promise<void>;
  changeLang: (lang: Lang) => void;
  simple: () => void;
}) {
  const { t, run, busy, say, lang } = useApp();
  const [confirmed, setConfirmed] = useState(false);
  const [round, setRound] = useState(0);

  return (
    <>
      <h1>{t("navSettings")}</h1>
      <p className="muted">{status.name}{status.email && `, ${status.email}`}</p>

      <Security minutes={status.lock_minutes} />

      <section className="setting">
        <h2>{t("simpleMode")}</h2>
        <p className="muted">{t("simpleHelp")}</p>
        <button type="button" onClick={simple}>{t("simpleStart")}</button>
      </section>

      <section className="setting">
        <h2>{t("language")}</h2>
        <label htmlFor="lang" className="sr">{t("language")}</label>
        <select id="lang" value={lang} onChange={(e) => changeLang(e.target.value as Lang)}>
          <option value="fr">Français</option>
          <option value="en">English</option>
        </select>
      </section>

      <section className="setting">
        <h2>{t("themeTitle")}</h2>
        <label htmlFor="theme" className="sr">{t("themeTitle")}</label>
        <select id="theme" defaultValue={window.localStorage.getItem("theme") ?? ""} onChange={(e) => {
          const theme = e.target.value;
          if (theme) document.documentElement.dataset.theme = theme;
          else delete document.documentElement.dataset.theme;
          window.localStorage.setItem("theme", theme);
        }}>
          <option value="">{t("theme_system")}</option>
          <option value="light">{t("theme_light")}</option>
          <option value="dark">{t("theme_dark")}</option>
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

      <Backup />

      <ExportData />
      <AiSettings />
      <Accessibility />
      <DataSaver />
      <Weights />
      <Privacy />
      <Legal />
      <About />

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
