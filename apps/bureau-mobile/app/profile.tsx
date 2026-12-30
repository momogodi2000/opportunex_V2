"use client";

import { invoke } from "@tauri-apps/api/core";
import { FormEvent, ReactNode, RefObject, useEffect, useState } from "react";
import type fr from "../lib/fr.json";
import PublicLinks from "./screens/publiclinks";

type Key = keyof typeof fr;
type Education = { level: string; field: string; school: string; year: number | null };
type Experience = { role: string; employer: string; start: string; end: string; missions: string };
type Skill = { name: string; level: number; transversal: boolean };
type Language = { name: string; cefr: string };
type Profile = {
  name: string; country: string; city: string; language: string; status: string;
  locations: string[]; mobility: string; work_modes: string[];
  links: { portfolio: string; linkedin: string; github: string; website: string };
  education: Education[]; certifications: string[]; distinctions: string[];
  experience: Experience[]; skills: Skill[]; languages: Language[];
  goals: string[]; free_goals: string[];
  project: {
    category: string; description: string; stage: string; need: string; min: number | null; max: number | null;
    currency: string; country: string; beneficiaries: string; legal_status: string; schedule: string;
  };
  organisation: { name: string; sector: string; status: string; country: string; annual_budget: number | null };
  summary: string; summary_validated: boolean;
};
type View = {
  profile: Profile;
  completeness: { percent: number; missing: string[] };
  goals: { id: string; fr: string; en: string }[];
};

const STEPS: Key[] = [
  "stepGeneral", "stepEducation", "stepExperience", "stepSkills", "stepGoals", "stepProject", "stepSummary",
];

type Props = {
  lang: "fr" | "en";
  t: (key: Key) => string;
  heading: RefObject<HTMLHeadingElement | null>;
  run: (work: () => Promise<void>) => Promise<void>;
  busy: boolean;
  close: () => void;
};

export default function ProfileEditor({ lang, t, heading, run, busy, close }: Props) {
  const [view, setView] = useState<View | null>(null);
  const [p, setP] = useState<Profile | null>(null);
  const [step, setStep] = useState(0);

  const receive = (next: View) => {
    setView(next);
    setP(next.profile);
  };

  useEffect(() => {
    heading.current?.focus();
    void run(async () => receive(await invoke<View>("profile_load")));
  }, []);

  if (!view || !p) {
    return (
      <section className="card">
        <h1 ref={heading} tabIndex={-1}>{t("myProfile")}</h1>
        <p>{t("loading")}</p>
        <button type="button" onClick={close}>{t("back")}</button>
      </section>
    );
  }

  /** Chaque changement d'étape enregistre ; un refus garde l'écran et la saisie. */
  const save = (then: () => void) =>
    void run(async () => {
      receive(await invoke<View>("profile_save", { profile: p }));
      then();
    });
  const goTo = (next: number) => save(() => setStep(next));
  const set = (change: Partial<Profile>) => setP({ ...p, ...change });

  const input = (
    id: string, label: Key, value: string, change: (v: string) => void, extra?: { type?: string; maxLength?: number },
  ) => (
    <div>
      <label htmlFor={id}>{t(label)}</label>
      <input id={id} type={extra?.type ?? "text"} maxLength={extra?.maxLength ?? 200} value={value}
        onChange={(e) => change(e.target.value)} />
    </div>
  );
  const number = (id: string, label: Key, value: number | null, change: (v: number | null) => void, max?: number) => (
    <div>
      <label htmlFor={id}>{t(label)}</label>
      <input id={id} type="number" min={0} max={max} step={1} value={value ?? ""}
        onChange={(e) => change(e.target.value === "" ? null : Math.max(0, Math.trunc(Number(e.target.value))))} />
    </div>
  );
  const area = (id: string, label: Key, value: string, change: (v: string) => void, rows = 3) => (
    <div>
      <label htmlFor={id}>{t(label)}</label>
      <textarea id={id} rows={rows} maxLength={4000} value={value} onChange={(e) => change(e.target.value)} />
    </div>
  );
  /** Une valeur par ligne ; le moteur retire les lignes vides à l'enregistrement. */
  const lines = (id: string, label: Key, value: string[], change: (v: string[]) => void) =>
    area(id, label, value.join("\n"), (v) => change(v === "" ? [] : v.split("\n")));
  const check = (label: string, checked: boolean, change: (v: boolean) => void, key?: string) => (
    <label className="check" key={key}>
      <input type="checkbox" checked={checked} onChange={(e) => change(e.target.checked)} />
      {label}
    </label>
  );
  const select = (id: string, label: Key, value: string, options: [string, string][], change: (v: string) => void) => (
    <div>
      <label htmlFor={id}>{t(label)}</label>
      <select id={id} value={value} onChange={(e) => change(e.target.value)}>
        {options.map(([v, text]) => <option key={v} value={v}>{text}</option>)}
      </select>
    </div>
  );
  const toggle = (list: string[], id: string, on: boolean) => (on ? [...list, id] : list.filter((x) => x !== id));

  function rows<T>(items: T[], change: (next: T[]) => void, empty: T, add: Key, title: Key,
    body: (item: T, set: (c: Partial<T>) => void, i: number) => ReactNode) {
    return (
      <>
        {items.map((item, i) => (
          <fieldset key={i}>
            <legend>{t(title)} {i + 1}</legend>
            {body(item, (c) => change(items.map((x, j) => (j === i ? { ...x, ...c } : x))), i)}
            <div className="row">
              <button type="button" onClick={() => change(items.filter((_, j) => j !== i))}>{t("remove")}</button>
            </div>
          </fieldset>
        ))}
        <button type="button" onClick={() => change([...items, empty])}>{t(add)}</button>
      </>
    );
  }

  const body = () => {
    switch (step) {
      case 0:
        return (
          <>
            {input("name", "fullName", p.name, (name) => set({ name }))}
            {input("country", "country", p.country, (country) => set({ country }))}
            {input("city", "city", p.city, (city) => set({ city }))}
            {input("language", "prefLanguage", p.language, (language) => set({ language }))}
            {input("situation", "situation", p.status, (status) => set({ status }))}
            {lines("locations", "locations", p.locations, (locations) => set({ locations }))}
            {input("mobility", "mobility", p.mobility, (mobility) => set({ mobility }))}
            <fieldset>
              <legend>{t("workModes")}</legend>
              {(["remote", "hybrid", "onsite"] as const).map((m) =>
                check(t(m), p.work_modes.includes(m), (on) => set({ work_modes: toggle(p.work_modes, m, on) }), m))}
            </fieldset>
            <p className="hint">{t("linkHint")}</p>
            {(["portfolio", "linkedin", "github", "website"] as const).map((k) => (
              <div key={k}>
                <label htmlFor={k}>{k === "linkedin" ? "LinkedIn" : k === "github" ? "GitHub" : t(k)}</label>
                <input id={k} type="url" maxLength={500} value={p.links[k]}
                  onChange={(e) => set({ links: { ...p.links, [k]: e.target.value } })} />
              </div>
            ))}
          </>
        );
      case 1:
        return (
          <>
            {rows(p.education, (education) => set({ education }), { level: "", field: "", school: "", year: null },
              "addEducation", "stepEducation", (e, change, i) => (
                <>
                  {input(`level${i}`, "level", e.level, (level) => change({ level }))}
                  {input(`field${i}`, "fieldStudy", e.field, (field) => change({ field }))}
                  {input(`school${i}`, "school", e.school, (school) => change({ school }))}
                  {number(`year${i}`, "year", e.year, (year) => change({ year }), 2100)}
                </>
              ))}
            {lines("certifications", "certifications", p.certifications, (certifications) => set({ certifications }))}
            {lines("distinctions", "distinctions", p.distinctions, (distinctions) => set({ distinctions }))}
          </>
        );
      case 2:
        return rows(p.experience, (experience) => set({ experience }),
          { role: "", employer: "", start: "", end: "", missions: "" }, "addExperience", "stepExperience",
          (e, change, i) => (
            <>
              {input(`role${i}`, "role", e.role, (role) => change({ role }))}
              {input(`employer${i}`, "employer", e.employer, (employer) => change({ employer }))}
              {input(`start${i}`, "start", e.start, (start) => change({ start }), { maxLength: 7 })}
              {input(`end${i}`, "end", e.end, (end) => change({ end }), { maxLength: 7 })}
              {area(`missions${i}`, "missions", e.missions, (missions) => change({ missions }))}
            </>
          ));
      case 3:
        return (
          <>
            {rows(p.skills, (skills) => set({ skills }), { name: "", level: 0, transversal: false },
              "addSkill", "skill", (s, change, i) => (
                <>
                  {input(`skill${i}`, "skill", s.name, (name) => change({ name }))}
                  {select(`skillLevel${i}`, "skillLevel", String(s.level),
                    [["0", t("unspecified")], ["1", t("level1")], ["2", t("level2")], ["3", t("level3")], ["4", t("level4")]],
                    (v) => change({ level: Number(v) }))}
                  {check(t("transversal"), s.transversal, (transversal) => change({ transversal }))}
                </>
              ))}
            {rows(p.languages, (languages) => set({ languages }), { name: "", cefr: "" },
              "addLanguage", "languageName", (l, change, i) => (
                <>
                  {input(`lang${i}`, "languageName", l.name, (name) => change({ name }))}
                  {select(`cefr${i}`, "cefr", l.cefr,
                    [["", t("unspecified")], ...["A1", "A2", "B1", "B2", "C1", "C2"].map((v): [string, string] => [v, v])],
                    (cefr) => change({ cefr }))}
                </>
              ))}
          </>
        );
      case 4:
        return (
          <>
            <fieldset>
              <legend>{t("stepGoals")}</legend>
              {view.goals.map((g) =>
                check(g[lang], p.goals.includes(g.id), (on) => set({ goals: toggle(p.goals, g.id, on) }), g.id))}
            </fieldset>
            {lines("freeGoals", "freeGoals", p.free_goals, (free_goals) => set({ free_goals }))}
          </>
        );
      case 5: {
        const j = p.project;
        const o = p.organisation;
        const project = (c: Partial<Profile["project"]>) => set({ project: { ...j, ...c } });
        const org = (c: Partial<Profile["organisation"]>) => set({ organisation: { ...o, ...c } });
        return (
          <>
            {input("category", "category", j.category, (category) => project({ category }))}
            {area("description", "description", j.description, (description) => project({ description }))}
            {input("stage", "stage", j.stage, (stage) => project({ stage }))}
            {input("need", "need", j.need, (need) => project({ need }))}
            {number("min", "fundingMin", j.min, (min) => project({ min }))}
            {number("max", "fundingMax", j.max, (max) => project({ max }))}
            {select("currency", "currency", j.currency,
              [["", t("unspecified")], ["XAF", "XAF"], ["XOF", "XOF"], ["EUR", "EUR"], ["USD", "USD"]],
              (currency) => project({ currency }))}
            {input("projectCountry", "country", j.country, (country) => project({ country }))}
            {input("beneficiaries", "beneficiaries", j.beneficiaries, (beneficiaries) => project({ beneficiaries }))}
            {input("legal", "legalStatus", j.legal_status, (legal_status) => project({ legal_status }))}
            {input("schedule", "schedule", j.schedule, (schedule) => project({ schedule }))}
            <fieldset>
              <legend>{t("organisation")}</legend>
              {input("orgName", "orgName", o.name, (name) => org({ name }))}
              {input("sector", "sector", o.sector, (sector) => org({ sector }))}
              {input("orgStatus", "orgStatus", o.status, (status) => org({ status }))}
              {input("orgCountry", "orgCountry", o.country, (country) => org({ country }))}
              {number("budget", "budget", o.annual_budget, (annual_budget) => org({ annual_budget }))}
            </fieldset>
          </>
        );
      }
      default:
        return (
          <>
            {view.completeness.missing.length > 0 && (
              <>
                <p>{t("improve")}</p>
                <ul>{view.completeness.missing.map((m) => <li key={m}>{t(`field_${m}` as Key)}</li>)}</ul>
              </>
            )}
            <button type="button" disabled={busy} onClick={() => void run(async () => {
              const summary = await invoke<string>("profile_summary", { profile: p, lang });
              set({ summary, summary_validated: false });
            })}>{t("generate")}</button>
            {area("summary", "summary", p.summary, (summary) => set({ summary, summary_validated: false }), 8)}
            {check(t("validated"), p.summary_validated, (summary_validated) => set({ summary_validated }))}
          </>
        );
    }
  };

  const last = step === STEPS.length - 1;
  return (
    <>
    <form className="card" noValidate onSubmit={(e: FormEvent) => {
      e.preventDefault();
      if (last) save(close);
      else goTo(step + 1);
    }}>
      <h1 ref={heading} tabIndex={-1}>{t("myProfile")}</h1>
      <p className="hint">{t("profileOptional")}</p>
      <p>{t("completeness").replace("{percent}", String(view.completeness.percent))}</p>
      <nav aria-label={t("steps")}>
        <ol className="steps">
          {STEPS.map((key, i) => (
            <li key={key}>
              <button type="button" aria-current={i === step ? "step" : undefined} disabled={busy}
                onClick={() => goTo(i)}>{t(key)}</button>
            </li>
          ))}
        </ol>
      </nav>
      <h2>{t(STEPS[step])}</h2>
      {body()}
      <div className="row">
        {step > 0 && <button type="button" disabled={busy} onClick={() => goTo(step - 1)}>{t("previous")}</button>}
        {!last && <button className="primary" type="submit" disabled={busy}>{t("saveNext")}</button>}
        <button type="button" className={last ? "primary" : undefined} disabled={busy} onClick={() => save(close)}>
          {t("closeProfile")}
        </button>
        <button type="button" disabled={busy} onClick={close}>{t("discard")}</button>
      </div>
    </form>
    {(view.profile.links.github || view.profile.links.portfolio || view.profile.links.website) && (
      <PublicLinks added={() => void run(async () => receive(await invoke<View>("profile_load")))} />
    )}
    </>
  );
}
