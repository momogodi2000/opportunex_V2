"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { Item, Key, Rows, useApp } from "../ui";
import Detail from "./detail";
import Verify from "./verify";

const KINDS = ["emploi", "stage", "formation", "bourse", "concours", "aide_sociale"] as const;
const PLACES = ["cm", "remote", "any"] as const;

/** Mode simple : une question par écran, de grands boutons, des phrases courtes. */
export default function Simple({ full, lock }: { full: () => void; lock: () => void }) {
  const { t, run, busy } = useApp();
  const [kind, setKind] = useState<string | null>(null);
  const [items, setItems] = useState<Item[] | null>(null);
  const [checking, setChecking] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const top = useRef<HTMLDivElement>(null);
  // Chaque nouvelle question est annoncée et ramenée en haut.
  useEffect(() => top.current?.focus(), [kind, items, checking]);

  const again = () => {
    setKind(null);
    setItems(null);
    setChecking(false);
  };
  const search = (place: (typeof PLACES)[number]) => void run(async () => {
    setItems(await invoke<Item[]>("search_run", {
      filters: { category: kind, remote: place === "remote", countries: place === "cm" ? ["CM"] : [], keywords: [], level: null, funding: null, audience: null },
    }));
  });

  return (
    <main className="simple">
      <div className="simple-inner" ref={top} tabIndex={-1}>
        {checking ? <Verify /> : items ? (
          <>
            <h1>{t(items.length ? "simpleFound" : "simpleNone", { n: items.length })}</h1>
            {items.length === 0 && <p>{t("simpleNoneHelp")}</p>}
            <Rows items={items.slice(0, 30)} open={(i) => setOpen(i.id)} />
          </>
        ) : kind ? (
          <>
            <h1>{t("simpleWhere")}</h1>
            <div className="choices">
              {PLACES.map((p) => <button type="button" key={p} disabled={busy} onClick={() => search(p)}>{t(`place_${p}`)}</button>)}
            </div>
          </>
        ) : (
          <>
            <h1>{t("simpleWhat")}</h1>
            <div className="choices">
              {KINDS.map((k) => <button type="button" key={k} onClick={() => setKind(k)}>{t(`cat_${k}` as Key)}</button>)}
            </div>
            <button type="button" className="wide" onClick={() => setChecking(true)}>{t("simpleCheck")}</button>
          </>
        )}
      </div>
      <div className="simple-bar">
        {(kind || checking) && <button type="button" onClick={again}>{t("simpleAgain")}</button>}
        <button type="button" onClick={full}>{t("fullMode")}</button>
        <button type="button" onClick={lock}>{t("lock")}</button>
      </div>
      {open !== null && <Detail id={open} close={() => setOpen(null)} />}
    </main>
  );
}
