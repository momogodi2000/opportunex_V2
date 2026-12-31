"use client";

import { Key, useApp } from "../ui";

const PRIVACY: Key[] = ["legalStored", "legalSites", "legalOptional", "legalNoTracking", "legalFiles", "legalRights"];
const TERMS: Key[] = ["termsInfo", "termsChecks", "termsYou"];

/** Textes embarqués : lisibles sans connexion. */
export default function Legal() {
  const { t } = useApp();
  return (
    <section className="setting" id="legal">
      <h2>{t("legalTitle")}</h2>
      <p className="notice">{t("legalDraft")}</p>
      {([["legalPrivacy", PRIVACY], ["legalTerms", TERMS]] as const).map(([title, parts]) => (
        <details key={title}>
          <summary>{t(title)}</summary>
          {parts.map((p) => <p key={p}>{t(p)}</p>)}
        </details>
      ))}
    </section>
  );
}
