"use client";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { useApp } from "../ui";

type Suggested = { skill: string; source: string };

/** Compétences proposées d'après les liens publics ; seules les cases cochées sont ajoutées. */
export default function PublicLinks({ added }: { added: () => void }) {
  const { t, run, busy, say } = useApp();
  const [found, setFound] = useState<Suggested[] | null>(null);
  const [chosen, setChosen] = useState<string[]>([]);
  return (
    <section className="panel" id="publicLinks">
      <h2>{t("publicLinks")}</h2>
      <p className="muted">{t("publicLinksHelp")}</p>
      <button type="button" disabled={busy} onClick={() => void run(async () => {
        setFound(await invoke<Suggested[]>("links_read"));
        setChosen([]);
      })}>{t("readLinks")}</button>
      {found && found.length === 0 && <p className="notice">{t("nothingFound")}</p>}
      {found && found.length > 0 && (
        <>
          <div className="chips">
            {found.map((s) => (
              <label key={s.skill} className={`chip${chosen.includes(s.skill) ? " on" : ""}`} title={s.source}>
                <input type="checkbox" checked={chosen.includes(s.skill)} onChange={(e) =>
                  setChosen(e.target.checked ? [...chosen, s.skill] : chosen.filter((x) => x !== s.skill))} />
                <span>{s.skill}</span>
              </label>
            ))}
          </div>
          <button type="button" className="primary" disabled={busy || chosen.length === 0} onClick={() => void run(async () => {
            await invoke("skills_add", { names: chosen });
            say("imported");
            setFound(null);
            added();
          })}>{t("addSelected", { n: chosen.length })}</button>
        </>
      )}
    </section>
  );
}
