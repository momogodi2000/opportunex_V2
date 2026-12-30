"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Key, useApp } from "../ui";

type Check = { code: string; ok: boolean; value: number };

/** Chaque point faible dit quoi faire et mène au réglage qui le corrige. */
export default function Security({ minutes }: { minutes: number }) {
  const { t, run } = useApp();
  const [checks, setChecks] = useState<Check[]>([]);
  const load = () => run(async () => setChecks(await invoke<Check[]>("security_status")));
  useEffect(() => void load(), [minutes]);
  const target: Record<string, string> = { lock: "minutes", backup: "backupNow", schedule: "backupNow" };

  return (
    <section className="setting security">
      <h2>{t("securityTitle")}</h2>
      <ul className="plain">
        {checks.map((c) => (
          <li key={c.code} data-check={c.code}>
            <span>
              <strong>{t(`sec_${c.code}` as Key)}</strong>{" "}
              <span className="pill">{t(c.ok ? "secOk" : "secWeak")}</span>
              <small className="muted">
                {t(`sec_${c.code}_${c.ok ? "ok" : c.value < 0 && c.code === "backup" ? "never" : "weak"}` as Key, { n: c.value })}
              </small>
            </span>
            {!c.ok && target[c.code] && (
              <button type="button" className="ghost" onClick={() => {
                const el = document.getElementById(target[c.code]);
                el?.scrollIntoView({ block: "center" });
                el?.focus();
              }}>{t("secFix")}</button>
            )}
          </li>
        ))}
      </ul>
      <button type="button" onClick={() => void load()}>{t("secRecheck")}</button>
    </section>
  );
}
