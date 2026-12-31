"use client";

import { invoke } from "@tauri-apps/api/core";
import { FormEvent, useEffect, useState } from "react";
import { Drawer, Key, useApp } from "../ui";

type Found<T> = { value: T; source: string };
type Education = { level: string; field: string; school: string; year: number | null };
type Experience = { role: string; employer: string; start: string; end: string; missions: string };
type Skill = { name: string; level: number; transversal: boolean };
type Language = { name: string; cefr: string };
type Proposal = {
  name: Found<string> | null;
  links: Found<string>[];
  education: Found<Education>[];
  experience: Found<Experience>[];
  skills: Found<Skill>[];
  languages: Found<Language>[];
  certifications: Found<string>[];
};
type MainCv = { name: string; added_at: number; skills: string[] };
type Read = { proposal: Proposal; main: MainCv | null };
type StoredFile = { id: number; name: string; added_at: number; size: number };
/** Une ligne proposée : ses champs modifiables et la case qui décide de l'ajout. */
type Item = { on: boolean; source: string; value: Record<string, string> };
type Group = "name" | "experience" | "education" | "skills" | "languages" | "certifications" | "links";

const GROUPS: [Group, Key][] = [
  ["name", "name"], ["experience", "experienceTitle"], ["education", "educationTitle"], ["skills", "skillsTitle"],
  ["languages", "languagesTitle"], ["certifications", "certificationsTitle"], ["links", "linksTitle"],
];
const LABELS: Record<string, Key> = {
  text: "value", role: "role", employer: "employer", start: "start", end: "end", missions: "missions",
  level: "level", field: "fieldStudy", school: "school", year: "year", name: "languageName", cefr: "cefr",
  skill: "skill",
};

function items(p: Proposal): Record<Group, Item[]> {
  const item = (source: string, value: Record<string, string>): Item => ({ on: false, source, value });
  const text = (f: Found<string>) => item(f.source, { text: f.value });
  return {
    name: p.name ? [text(p.name)] : [],
    experience: p.experience.map((f) => item(f.source, { ...f.value })),
    education: p.education.map((f) => item(f.source, { ...f.value, year: f.value.year?.toString() ?? "" })),
    skills: p.skills.map((f) => item(f.source, { skill: f.value.name })),
    languages: p.languages.map((f) => item(f.source, { ...f.value })),
    certifications: p.certifications.map(text),
    links: p.links.map(text),
  };
}

export default function CvImport({ done }: { done: () => void }) {
  const { t, run, busy, say, lang } = useApp();
  const [open, setOpen] = useState(false);
  const [file, setFile] = useState<{ name: string; bytes: number[] } | null>(null);
  const [found, setFound] = useState<Record<Group, Item[]> | null>(null);
  const [keep, setKeep] = useState(false);
  const [kept, setKept] = useState<StoredFile[]>([]);
  const [main, setMain] = useState<MainCv | null>(null);
  const [written, setWritten] = useState("");
  const load = async () => {
    setKept(await invoke<StoredFile[]>("cv_files"));
    setMain(await invoke<MainCv | null>("cv_main"));
  };
  useEffect(() => void run(load), []);

  const close = () => {
    setOpen(false);
    setFound(null);
    setFile(null);
    setKeep(false);
  };
  const read = (chosen: File) => void run(async () => {
    setFound(null);
    if (chosen.size > 10 * 1024 * 1024) throw { code: "cvsize" };
    const bytes = Array.from(new Uint8Array(await chosen.arrayBuffer()));
    understood(await invoke<Read>("cv_read", { file: bytes, name: chosen.name }), chosen.name, bytes);
    await load();
  });
  const understood = (read: Read, name: string, bytes: number[]) => {
    setFound(items(read.proposal));
    setFile({ name, bytes });
    if (read.main) say("cvKeptMain");
  };
  const write = () => void run(async () => {
    setFound(null);
    const read = await invoke<Read>("cv_text", { text: written });
    understood(read, "cv.txt", Array.from(new TextEncoder().encode(written)));
    await load();
  });
  const change = (group: Group, index: number, next: Partial<Item>) =>
    setFound((all) => all && { ...all, [group]: all[group].map((x, i) => (i === index ? { ...x, ...next } : x)) });
  const count = found ? Object.values(found).flat().filter((x) => x.on).length : 0;
  const total = found ? Object.values(found).flat().length : 0;

  const apply = (e: FormEvent) => {
    e.preventDefault();
    if (!found || !file) return;
    const on = (group: Group) => found[group].filter((x) => x.on).map((x) => x.value);
    void run(async () => {
      await invoke("cv_apply", {
        chosen: {
          name: on("name")[0]?.text ?? "",
          links: on("links").map((v) => v.text),
          certifications: on("certifications").map((v) => v.text),
          experience: on("experience"),
          education: on("education").map((v) => ({ ...v, year: v.year ? Number(v.year) : null })),
          skills: on("skills").map((v) => ({ name: v.skill, level: 0, transversal: false })),
          languages: on("languages"),
        },
        name: file.name,
        keep: keep ? file.bytes : null,
      });
      close();
      say("imported");
      await load();
      done();
    });
  };

  return (
    <div className="cv-import">
      <button type="button" onClick={() => setOpen(true)}>{t("importCv")}</button>
      {main && (
        <p className="notice" id="mainCv">
          {t("mainCv", { name: main.name, n: main.skills.length })}{" "}
          <button type="button" className="ghost" disabled={busy} onClick={() => void run(async () => {
            await invoke("cv_main_clear");
            await load();
          })}>{t("mainCvStop")}</button>
        </p>
      )}
      {kept.length > 0 && (
        <ul className="sources">
          {kept.map((f) => (
            <li key={f.id}>
              <div>
                <strong>{f.name}</strong>
                <small className="muted">
                  {t("keptOn", { date: new Date(f.added_at * 1000).toLocaleDateString(lang), size: Math.ceil(f.size / 1024) })}
                </small>
              </div>
              <button type="button" className="ghost" disabled={busy} onClick={() => void run(async () => {
                await invoke("cv_file_remove", { file: f.id });
                await load();
              })}>{t("remove")}</button>
            </li>
          ))}
        </ul>
      )}

      {open && (
        <Drawer title={t("importCv")} close={close}>
          <h2>{t("importCv")}</h2>
          <p className="muted">{t("importHelp")}</p>
          <label htmlFor="cvfile">{t("cvFile")}</label>
          <input id="cvfile" type="file" accept=".pdf,.docx,.txt" onChange={(e) => {
            const chosen = e.target.files?.[0];
            if (chosen) read(chosen);
          }} />
          <label htmlFor="cvtext">{t("writeCv")}</label>
          <textarea id="cvtext" rows={8} maxLength={50000} value={written} onChange={(e) => setWritten(e.target.value)} />
          <button type="button" disabled={busy || !written.trim()} onClick={write}>{t("arrangeCv")}</button>
          {busy && !found && <p>{t("working")}</p>}
          {found && total === 0 && <p className="notice">{t("nothingFound")}</p>}
          {found && total > 0 && (
            <form onSubmit={apply}>
              <p className="notice">{t("checkEach")}</p>
              {GROUPS.filter(([g]) => found[g].length > 0).map(([group, title]) => (
                <fieldset key={group}>
                  <legend>{t(title)}</legend>
                  {found[group].map((item, i) => (
                    <div key={i} className={`proposal${item.on ? " on" : ""}`}>
                      <label className="check">
                        <input type="checkbox" checked={item.on} onChange={(e) => change(group, i, { on: e.target.checked })} />
                        {t("addThis")}
                      </label>
                      {Object.entries(item.value).filter(([k]) => k !== "transversal").map(([key, value]) => {
                        const id = `${group}-${i}-${key}`;
                        const set = (next: string) => change(group, i, { value: { ...item.value, [key]: next } });
                        return (
                          <div key={key}>
                            <label htmlFor={id}>{t(LABELS[key] ?? "value")}</label>
                            {key === "missions"
                              ? <textarea id={id} rows={3} value={value} onChange={(e) => set(e.target.value)} />
                              : <input id={id} value={value} required={item.on && key === "skill"} onChange={(e) => set(e.target.value)} />}
                          </div>
                        );
                      })}
                      {item.source && <small className="muted">{t("readFrom", { line: item.source })}</small>}
                    </div>
                  ))}
                </fieldset>
              ))}
              <label className="check">
                <input type="checkbox" checked={keep} onChange={(e) => setKeep(e.target.checked)} />
                {t("keepFile")}
              </label>
              <button type="submit" className="primary wide" disabled={busy || count === 0}>
                {t("addSelected", { n: count })}
              </button>
            </form>
          )}
        </Drawer>
      )}
    </div>
  );
}
