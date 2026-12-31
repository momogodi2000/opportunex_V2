"use client";

import { useState } from "react";
import type { Page } from "../shell";
import { useApp } from "../ui";

/** Premiers pas, cochés d'après les données réelles du profil. */
export default function Guide({ done, go }: { done: [boolean, boolean, boolean, boolean]; go: (page: Page) => void }) {
  const { t } = useApp();
  const [hidden, setHidden] = useState(() => window.localStorage.getItem("guide") === "off");
  if (hidden || done.every(Boolean)) return null;
  const steps = [["guideProfile", "profile"], ["guideSource", "sources"], ["guideNotice", "explore"], ["guideFollow", "explore"]] as const;
  return (
    <section className="setting" id="guide">
      <h2>{t("guideTitle")}</h2>
      <ol className="plain">
        {steps.map(([key, page], i) => (
          <li key={key}>
            <button type="button" className="ghost" onClick={() => go(page)}>{t(key)}</button>
            <span className="pill">{t(done[i] ? "guideDone" : "guideTodo")}</span>
          </li>
        ))}
      </ol>
      <button type="button" onClick={() => { window.localStorage.setItem("guide", "off"); setHidden(true); }}>{t("guideHide")}</button>
    </section>
  );
}
