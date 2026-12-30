"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Drawer, Key, useApp } from "../ui";

type Column = {
  id: number; title: string; organisation: string; category: string | null;
  deadline: string | null; days_left: number | null; score: number; missing_skills: string[];
  risk: string; documents_needed: number; documents_held: number; benefits: string[]; eligibility: string[];
};

export default function Compare({ ids, close }: { ids: number[]; close: () => void }) {
  const { t, run, lang } = useApp();
  const [columns, setColumns] = useState<Column[] | null>(null);
  useEffect(() => void run(async () => setColumns(await invoke<Column[]>("insight_compare", { ids }))), []);

  const rows: [Key, (c: Column) => string][] = [
    ["cmp_score", (c) => `${c.score}/100`],
    ["cmp_category", (c) => (c.category ? t(`cat_${c.category}` as Key) : t("unclassified"))],
    ["cmp_deadline", (c) => (c.deadline ? new Date(`${c.deadline}T12:00:00`).toLocaleDateString(lang) : t("noDeadline"))],
    ["cmp_risk", (c) => t(`risk_${c.risk}` as Key)],
    ["cmp_documents", (c) => (c.documents_needed ? `${c.documents_held}/${c.documents_needed}` : t("notPublished"))],
    ["cmp_missing", (c) => c.missing_skills.join(", ") || "–"],
    ["an_benefits", (c) => c.benefits.slice(0, 2).join(" ") || t("notPublished")],
    ["an_eligibility", (c) => c.eligibility.slice(0, 2).join(" ") || t("notPublished")],
  ];

  return (
    <Drawer title={t("compareTitle")} close={close}>
      <h2>{t("compareTitle")}</h2>
      {!columns ? <p>{t("loading")}</p> : (
        <div className="compare">
          <table>
            <thead>
              <tr>
                <td />
                {columns.map((c) => <th key={c.id} scope="col">{c.title}<br /><small className="muted">{c.organisation}</small></th>)}
              </tr>
            </thead>
            <tbody>
              {rows.map(([label, value]) => (
                <tr key={label}>
                  <th scope="row">{t(label)}</th>
                  {columns.map((c) => <td key={c.id}>{value(c)}</td>)}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Drawer>
  );
}
