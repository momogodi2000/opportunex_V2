"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { field } from "../auth";
import { Drawer, Empty, Icon, Key, transition, useApp } from "../ui";

export type Field = { type: "text" | "long" | "date" | "time" | "number" | "url" | "choice"; options?: string[] };
export type KindDef = { id: string; group: string; fields: [string, Field][] };
export type Rec = { id: number; kind: string; title: string; opportunity_id: number | null; values: Record<string, string>; updated_at: number };

/** Un champ saisi, rendu selon son type. */
function Input({ name, def, value }: { name: string; def: Field; value: string }) {
  const { t } = useApp();
  const id = `r_${name}`;
  if (def.type === "long") return <textarea id={id} name={id} rows={4} defaultValue={value} maxLength={20000} />;
  if (def.type === "choice") {
    return (
      <select id={id} name={id} defaultValue={value || def.options?.[0]}>
        {def.options?.map((o) => <option key={o} value={o}>{t(`o_${o}` as Key)}</option>)}
      </select>
    );
  }
  return (
    <input id={id} name={id} defaultValue={value} type={def.type}
      {...(def.type === "number" ? { min: 0, step: "any" } : {})} />
  );
}

export default function Records({ group, only }: { group: "desk" | "career" | "projects" | "freelance"; only?: string }) {
  const { t, run, busy, say, lang } = useApp();
  const [kinds, setKinds] = useState<KindDef[]>([]);
  const [kind, setKind] = useState("");
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<Rec[] | null>(null);
  const [edit, setEdit] = useState<Rec | null>(null);

  const load = async (k: string, q: string) => {
    const next = await invoke<Rec[]>("record_list", { kind: k, query: q });
    transition(() => {
      setKind(k);
      setItems(next);
    });
  };
  useEffect(() => void run(async () => {
    // Les lettres ont leur propre atelier.
    const all = (await invoke<KindDef[]>("record_kinds")).filter((k) => k.group === group && (only ? k.id === only : k.id !== "letter"));
    setKinds(all);
    setItems(null);
    await load(all[0].id, "");
  }), [group]);

  const def = kinds.find((k) => k.id === kind);
  const shown = (name: string, value: string) => {
    const type = def?.fields.find(([n]) => n === name)?.[1].type;
    if (type === "choice") return t(`o_${value}` as Key);
    if (type === "date") return new Date(`${value}T12:00:00`).toLocaleDateString(lang);
    return value.length > 160 ? `${value.slice(0, 160)}…` : value;
  };
  // Les dépenses affichées sont additionnées par monnaie, sans conversion inventée.
  const totals = kind === "expense" && items
    ? Object.entries(items.reduce<Record<string, number>>((sum, r) => {
        const currency = r.values.currency ?? "XAF";
        sum[currency] = (sum[currency] ?? 0) + Number(r.values.amount ?? 0);
        return sum;
      }, {}))
    : [];
  const blank = (): Rec => ({ id: 0, kind, title: "", opportunity_id: null, values: {}, updated_at: 0 });

  return (
    <>
      {only ? <h2>{t(`k_${only}` as Key)}</h2> : <h1>{t(`group_${group}` as Key)}</h1>}
      <div className="tabs" role="tablist" hidden={!!only}>
        {kinds.map((k) => (
          <button type="button" role="tab" key={k.id} aria-selected={k.id === kind} onClick={() => {
            setQuery("");
            void run(() => load(k.id, ""));
          }}>{t(`k_${k.id}` as Key)}</button>
        ))}
      </div>
      {def && (
        <>
          <div className="bar">
            <input type="search" aria-label={t("searchHere")} placeholder={t("searchHere")} value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                void run(() => load(kind, e.target.value));
              }} />
            <button type="button" className="primary" onClick={() => setEdit(blank())}>
              <Icon name="plus" />{t("addEntry")}
            </button>
          </div>
          {totals.length > 0 && (
            <p className="notice">
              {t("totals")} {totals.map(([c, n]) => `${n.toLocaleString(lang)} ${c}`).join(", ")}
            </p>
          )}
          {items?.length === 0 && <Empty title={t("noEntryTitle")} text={t(`h_${kind}` as Key)} />}
          {kind === "offer" && items && items.length > 1 && (
            <div className="compare">
              <table id="offers">
                <caption>{t("offersCompared")}</caption>
                <thead>
                  <tr>
                    <th scope="col">{t("f_title")}</th>
                    {def.fields.filter(([name]) => name !== "details").map(([name]) => <th scope="col" key={name}>{t(`f_${name}` as Key)}</th>)}
                  </tr>
                </thead>
                <tbody>
                  {items.map((r) => (
                    <tr key={r.id}>
                      <th scope="row">{r.title}</th>
                      {def.fields.filter(([name]) => name !== "details").map(([name]) => <td key={name}>{r.values[name] ? shown(name, r.values[name]) : "—"}</td>)}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          <ul className="records">
            {items?.map((r) => (
              <li key={r.id} className={r.values.done === "yes" ? "done" : ""}>
                <button type="button" onClick={() => setEdit(r)}>
                  <strong>{r.title}</strong>
                  <span className="muted">
                    {def.fields
                      .filter(([name]) => r.values[name] && !(name === "done" && r.values[name] === "no"))
                      .slice(0, 4)
                      .map(([name]) => (
                        <span key={name}><em>{t(`f_${name}` as Key)}</em> {shown(name, r.values[name])}</span>
                      ))}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}

      {edit && def && (
        <Drawer title={t(`k_${kind}` as Key)} close={() => setEdit(null)}>
          <form onSubmit={(e) => {
            e.preventDefault();
            const form = e.currentTarget;
            void run(async () => {
              await invoke("record_save", {
                record: {
                  ...edit,
                  kind,
                  title: field(form, "r_title"),
                  values: Object.fromEntries(def.fields.map(([name]) => [name, field(form, `r_${name}`)])),
                },
              });
              setEdit(null);
              say("saved");
              await load(kind, query);
            });
          }}>
            <h2>{t(`k_${kind}` as Key)}</h2>
            <p className="muted">{t(`h_${kind}` as Key)}</p>
            <label htmlFor="r_title">{t(kind === "answer" ? "f_question" : "f_title")}</label>
            <input id="r_title" name="r_title" maxLength={200} required defaultValue={edit.title} />
            {def.fields.map(([name, f]) => (
              <div key={name}>
                <label htmlFor={`r_${name}`}>{t(`f_${name}` as Key)}</label>
                <Input name={name} def={f} value={edit.values[name] ?? ""} />
              </div>
            ))}
            <button type="submit" className="primary wide" disabled={busy}>{t("save")}</button>
            {group === "freelance" && edit.id !== 0 && (
              <button type="button" className="wide" disabled={busy} onClick={() => void run(async () => {
                // Le document reprend la fiche enregistrée, avec les intitulés affichés.
                const labels = Object.fromEntries(def.fields.flatMap(([name, f]) => [
                  [`f_${name}`, t(`f_${name}` as Key)],
                  ...(f.options ?? []).map((o) => [`o_${o}`, t(`o_${o}` as Key)]),
                ]));
                say("savedIn", { path: await invoke<string>("record_export", { record: edit.id, labels }) });
              })}>{t("exportWord")}</button>
            )}
            {edit.id !== 0 && (
              <button type="button" className="ghost" disabled={busy} onClick={() => void run(async () => {
                await invoke("record_remove", { record: edit.id });
                setEdit(null);
                await load(kind, query);
              })}>{t("remove")}</button>
            )}
          </form>
        </Drawer>
      )}
    </>
  );
}
