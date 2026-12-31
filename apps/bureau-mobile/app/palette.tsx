"use client";

import { useEffect, useRef, useState } from "react";
import { Icon, IconName, useApp } from "./ui";

export type Command = { id: string; label: string; icon: IconName; act: () => void };

/** Ctrl+K : aller à un écran ou lancer une action au clavier. Sans animation, car très fréquent. */
export default function Palette({ commands }: { commands: Command[] }) {
  const { t } = useApp();
  const ref = useRef<HTMLDialogElement>(null);
  const [text, setText] = useState("");
  const [at, setAt] = useState(0);
  const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase();
  const found = commands.filter((c) => plain(c.label).includes(plain(text.trim())));

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== "k") return;
      e.preventDefault();
      if (ref.current?.open) return ref.current.close();
      setText("");
      setAt(0);
      ref.current?.showModal();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  const choose = (c?: Command) => {
    if (!c) return;
    ref.current?.close();
    c.act();
  };

  return (
    <dialog ref={ref} className="palette" aria-label={t("paletteTitle")} onClick={(e) => e.target === ref.current && ref.current?.close()}>
      <input autoFocus value={text} placeholder={t("paletteTitle")} aria-label={t("paletteTitle")}
        role="combobox" aria-expanded="true" aria-controls="commands" aria-activedescendant={found[at] && `cmd-${found[at].id}`}
        onChange={(e) => { setText(e.target.value); setAt(0); }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            const next = (at + (e.key === "ArrowDown" ? 1 : -1) + found.length) % (found.length || 1);
            setAt(next);
            document.getElementById(`cmd-${found[next]?.id}`)?.scrollIntoView({ block: "nearest" });
          } else if (e.key === "Enter") {
            e.preventDefault();
            choose(found[at]);
          }
        }} />
      <ul id="commands" role="listbox">
        {found.map((c, i) => (
          <li key={c.id} id={`cmd-${c.id}`} role="option" aria-selected={i === at}
            onPointerMove={() => setAt(i)} onClick={() => choose(c)}>
            <Icon name={c.icon} />
            {c.label}
          </li>
        ))}
      </ul>
    </dialog>
  );
}
