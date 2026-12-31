"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Key, useApp } from "../ui";

type Reading = { at: number; code: string | null; found: number; ms: number | null };

/** Fiabilité d'une source : part des lectures réussies parmi les dernières, avec leur détail. */
export default function Readings({ source, ok, reads, at }: { source: number; ok: number; reads: number; at: number | null }) {
  const { t, run, lang } = useApp();
  const [list, setList] = useState<Reading[]>([]);
  const [open, setOpen] = useState(false);

  // Relue quand la source vient d'être actualisée.
  useEffect(() => {
    if (open) void run(async () => setList(await invoke<Reading[]>("source_readings", { source })));
  }, [open, reads, at]);

  return (
    <details className="readings" onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>{t("reliability", { ok, reads, percent: Math.round((100 * ok) / reads) })}</summary>
      <ul className="plain">
        {list.map((r, i) => (
          <li key={i}>
            <span>{new Date(r.at * 1000).toLocaleString(lang)}</span>
            <span className={r.code ? "error" : "muted"}>
              {r.code ? t(`read_${r.code}` as Key) : t("readFound", { n: r.found })}
              {r.ms !== null && `, ${(r.ms / 1000).toLocaleString(lang, { maximumFractionDigits: 1 })} s`}
            </span>
          </li>
        ))}
      </ul>
    </details>
  );
}
