"use client";
// SPDX-License-Identifier: AGPL-3.0-only
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

const KEY = "opportunex-official-updates";
type Offer = { version: string; notes: string; mandatory: boolean; trust: "signed" | "unsigned" | "invalid"; downloadable: boolean; size: number };
type View = { current: string; available: boolean; update: Offer | null };
type Status = "idle" | "checking" | "done" | "error";

export function OfficialPortal({ en }: { en: boolean }) {
  const [automatic, setAutomatic] = useState(() => localStorage.getItem(KEY) === "yes");
  // Une version de développement suit le canal préversion tant que rien n'a été choisi.
  const [preview, setPreview] = useState(() => localStorage.getItem(`${KEY}-preview`) !== "no");
  const [view, setView] = useState<View | null>(null);
  const [status, setStatus] = useState<Status>("idle");
  const [received, setReceived] = useState<number | null>(null);
  const [file, setFile] = useState("");
  const [confirming, setConfirming] = useState(false);
  const [problem, setProblem] = useState("");
  const wanted = useRef(preview);
  const t = (fr: string, english: string) => (en ? english : fr);
  const update = view?.update ?? null;

  async function check(beta = wanted.current) {
    setStatus("checking");
    setProblem("");
    try {
      const answer = await invoke<View>("update_check", { channel: beta ? "preview" : "stable" });
      if (beta !== wanted.current) return;
      setView(answer);
      setFile("");
      setConfirming(false);
      setStatus("done");
    } catch {
      if (beta === wanted.current) setStatus("error");
    }
  }

  useEffect(() => {
    if (!automatic) return;
    let last = 0;
    const poll = () => {
      if (navigator.onLine && document.visibilityState !== "hidden" && Date.now() - last >= 6 * 3600000) {
        last = Date.now();
        void check();
      }
    };
    poll();
    const timer = window.setInterval(poll, 60000);
    window.addEventListener("online", poll);
    document.addEventListener("visibilitychange", poll);
    return () => {
      clearInterval(timer);
      window.removeEventListener("online", poll);
      document.removeEventListener("visibilitychange", poll);
    };
    // La langue ne déclenche jamais de requête.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [automatic, preview]);

  async function download() {
    setProblem("");
    setReceived(0);
    const timer = window.setInterval(() => void invoke<number>("update_progress").then((n) => setReceived((old) => (old === null ? null : n))), 500);
    try {
      setFile(await invoke<string>("update_download"));
    } catch (error) {
      const code = (error as { code?: string }).code;
      setProblem(
        code === "updatecut" ? t("Téléchargement interrompu. Relancez-le : il reprendra où il s’est arrêté.", "Download interrupted. Start it again: it will resume where it stopped.")
          : code === "updatemismatch" ? t("Le fichier reçu ne correspond pas au manifeste signé ; il a été supprimé.", "The file does not match the signed manifest; it was deleted.")
            : t("Téléchargement impossible. Utilisez les téléchargements officiels.", "Download failed. Use the official downloads."),
      );
    } finally {
      window.clearInterval(timer);
      setReceived(null);
    }
  }

  async function install() {
    try {
      await invoke("update_install");
    } catch {
      setProblem(t("Installation impossible. Téléchargez de nouveau le paquet.", "Installation failed. Download the package again."));
      setFile("");
    }
    setConfirming(false);
  }

  async function open(page: "downloads" | "donate") {
    try {
      await invoke("portal_open", { page });
    } catch {
      setStatus("error");
    }
  }

  const windows = typeof navigator !== "undefined" && navigator.userAgent.includes("Windows");
  return (
    <aside className="setting portal" aria-label={t("Portail officiel", "Official portal")}>
      {update && (
        <div>
          <p role="status">
            <strong>{update.mandatory ? t("Mise à jour importante", "Important update") : t("Mise à jour disponible", "Update available")}: {update.version}</strong>
            {update.notes && ` — ${update.notes}`}
          </p>
          {update.trust === "invalid" && <p role="alert">{t("La signature de cette annonce est invalide : aucun téléchargement n’est proposé.", "The signature of this announcement is invalid: no download is offered.")}</p>}
          {update.downloadable && !file && (
            <button type="button" disabled={received !== null} onClick={() => void download()}>
              {received === null
                ? t(`Télécharger (${(update.size / 1048576).toFixed(1)} Mo)`, `Download (${(update.size / 1048576).toFixed(1)} MB)`)
                : t(`Téléchargement… ${Math.floor((received / update.size) * 100)} %`, `Downloading… ${Math.floor((received / update.size) * 100)}%`)}
            </button>
          )}
          {file && <p>{t("Paquet vérifié", "Package verified")}: {file}</p>}
          {file && !confirming && (
            <button type="button" onClick={() => setConfirming(true)}>{windows ? t("Installer…", "Install…") : t("Ouvrir le dossier…", "Open folder…")}</button>
          )}
          {file && confirming && (
            <div role="group">
              <p>{windows
                ? t("Opportunex va se fermer et ouvrir l’installateur. Sauvegardez votre profil avant. Continuer ?", "Opportunex will close and open the installer. Back up your profile first. Continue?")
                : t("Ouvrir le dossier du paquet pour l’installer vous-même ?", "Open the package folder to install it yourself?")}</p>
              <button type="button" onClick={() => void install()}>{t("Confirmer", "Confirm")}</button>{" "}
              <button type="button" className="ghost" onClick={() => setConfirming(false)}>{t("Annuler", "Cancel")}</button>
            </div>
          )}
          {!update.downloadable && <button type="button" onClick={() => void open("downloads")}>{t("Ouvrir le portail", "Open the portal")}</button>}
          {problem && <p role="alert">{problem}</p>}
        </div>
      )}
      <details>
        <summary>{t("Mises à jour et soutien — ETS Monthe Network", "Updates and support — ETS Monthe Network")}</summary>
        <p>{t("Seuls le nom de l’application, sa version, le canal et la plateforme sont envoyés au portail. Aucun profil ni document personnel. Les fonctions locales restent utilisables hors ligne.", "Only the app name, version, channel and platform are sent to the portal. No profile or personal documents. Local features remain available offline.")}</p>
        <label className="check"><input type="checkbox" checked={automatic} onChange={(e) => { setAutomatic(e.target.checked); localStorage.setItem(KEY, e.target.checked ? "yes" : "no"); }} /> {t("Vérifier automatiquement (toutes les 6 heures)", "Check automatically (every 6 hours)")}</label>
        <label className="check"><input type="checkbox" checked={preview} onChange={(e) => {
          wanted.current = e.target.checked;
          setPreview(e.target.checked);
          setView(null);
          setStatus("idle");
          localStorage.setItem(`${KEY}-preview`, e.target.checked ? "yes" : "no");
        }} /> {t("Canal préversion", "Preview channel")}</label>
        <div>
          <button type="button" disabled={status === "checking" || received !== null} onClick={() => void check()}>{t("Vérifier les mises à jour", "Check for updates")}</button>{" "}
          <button type="button" onClick={() => void open("downloads")}>{t("Téléchargements officiels", "Official downloads")}</button>{" "}
          <button type="button" onClick={() => void open("donate")}>{t("Faire un don avec GeniusPay", "Donate with GeniusPay")}</button>
        </div>
        <p role="status">
          {status === "checking" ? t("Vérification…", "Checking…")
            : status === "error" ? t("Portail indisponible. Réessayez plus tard.", "Portal unavailable. Try again later.")
              : status === "done" && !view?.available ? t("Aucune version publiée pour ce canal et cette plateforme.", "No release published for this channel and platform.")
                : status === "done" && !update ? t(`Vous avez la version la plus récente (${view?.current}).`, `You have the latest version (${view?.current}).`)
                  : ""}
        </p>
      </details>
    </aside>
  );
}
