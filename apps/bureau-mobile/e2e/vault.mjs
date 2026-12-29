// Parcours R01-R04 et modules (source réelle, recherche, suivi, vérification) sur la vraie application Windows, pilotée par le port de débogage de WebView2.
// Usage : node e2e/vault.mjs <chemin de l'exécutable> [dossier des captures]
// Le profil d'essai est supprimé à la fin ; le script s'arrête s'il trouve déjà des profils.
import { spawn } from "node:child_process";
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";

const [exe, shots] = process.argv.slice(2);
assert(exe, "chemin de l'exécutable manquant");
const PORT = 9333;
const PASSWORD = "une phrase longue 2026";
const NEXT = "une autre phrase 2027";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let app, socket, send;
const problems = [];

async function start() {
  app = spawn(exe, [], {
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
    stdio: "ignore",
  });
  let target;
  for (let i = 0; i < 100 && !target; i++) {
    await sleep(200);
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      target = list.find((t) => t.type === "page");
    } catch {}
  }
  assert(target, "la fenêtre ne répond pas");
  socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r) => (socket.onopen = r));
  const waiting = new Map();
  let id = 0;
  socket.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (m.id) waiting.get(m.id)?.(m);
    else if (m.method === "Runtime.exceptionThrown") problems.push(`${m.params.exceptionDetails.text} ${m.params.exceptionDetails.exception?.description ?? ""}`);
    else if (m.method === "Log.entryAdded" && m.params.entry.level === "error") problems.push(m.params.entry.text);
  };
  send = (method, params = {}) =>
    new Promise((resolve) => {
      waiting.set(++id, resolve);
      socket.send(JSON.stringify({ id, method, params }));
    });
  await send("Runtime.enable");
  await send("Log.enable");
}
async function stop() {
  socket?.close();
  const closed = new Promise((r) => app.once("exit", r));
  app.kill();
  await closed;
  await sleep(1000);
}
async function js(expression) {
  const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  assert(!r.result.exceptionDetails, r.result.exceptionDetails?.exception?.description);
  return r.result.result.value;
}
async function until(expression, label) {
  for (let i = 0; i < 400; i++) {
    if (await js(expression)) return;
    await sleep(200);
  }
  throw new Error(`attente dépassée : ${label} — écran : ${await js("document.body.innerText")}`);
}
const title = (text) => until(`document.querySelector("h1")?.textContent === ${JSON.stringify(text)}`, text);
const fill = async (selector, value) => {
  await until(`!!document.querySelector(${JSON.stringify(selector)})`, selector);
  return js(`(() => { const e = document.querySelector(${JSON.stringify(selector)});
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(e), "value").set.call(e, ${JSON.stringify(value)});
    e.dispatchEvent(new Event("input", { bubbles: true })); })()`);
};
// Les écrans changent avec un fondu : on attend que le bouton soit là et actif.
const click = async (text) => {
  const find = `[...document.querySelectorAll("button")].find((b) => { const c = b.cloneNode(true); c.querySelectorAll("[aria-hidden]").forEach((e) => e.remove()); return c.textContent.trim() === ${JSON.stringify(text)} && !b.disabled; })`;
  await until(`!!${find}`, `bouton ${text}`);
  await js(`${find}.click()`);
  await sleep(150);
};
const alerts = (part) => until(`document.querySelector('[role="alert"]')?.textContent.includes(${JSON.stringify(part)})`, part);
async function shot(name) {
  if (!shots) return;
  mkdirSync(shots, { recursive: true });
  const r = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(shots, `${name}.png`), Buffer.from(r.result.data, "base64"));
}
const step = (name) => console.log(`ok  ${name}`);

try {
  await start();
  await until(`!!document.querySelector("h1")`, "premier écran");
  await fill("#lang", "fr");
  await js(`document.querySelector("#lang").dispatchEvent(new Event("change", { bubbles: true }))`);
  await title("Créer mon profil").catch(() => {
    throw new Error("des profils existent déjà sur ce poste : essai interrompu sans rien modifier");
  });
  await sleep(1800);
  await shot("01-creation");

  await fill("#name", "Essai automatique");
  await fill("#password", PASSWORD);
  await fill("#confirm", PASSWORD);
  await click("Créer");
  await title("Vos 12 mots de secours");
  const words = await js(`[...document.querySelectorAll(".words li")].map((l) => l.textContent)`);
  assert.equal(words.length, 12);
  step("R01 coffre créé, 12 mots affichés");

  await click("Je les ai écrits");
  await title("Vérification");
  const asked = await js(`[...document.querySelectorAll("form input")].map((i) => i.id)`);
  for (const id of asked) await fill(`#${id}`, "faux");
  await click("Vérifier");
  await alerts("ne correspondent pas");
  for (const id of asked) await fill(`#${id}`, words[Number(id.slice(1))]);
  await click("Vérifier");
  await title("Bonjour, Essai automatique");
  await shot("02-profil-ouvert");
  step("R01 mots vérifiés, profil ouvert");

  // R04 : un profil rempli sans CV, avec des données fictives.
  const stage = (name) => until(`document.querySelector("form h2")?.textContent === ${JSON.stringify(name)}`, name);
  await click("Mon profil");
  await stage("Informations générales");
  await fill("#country", "Cameroun");
  await fill("#github", "pas une adresse");
  await click("Enregistrer et continuer");
  await alerts("Rien n’a été enregistré");
  await stage("Informations générales");
  await fill("#github", "https://github.com/exemple");
  await click("Enregistrer et continuer");
  await stage("Formation");
  await click("Enregistrer et continuer"); // étape passée sans réponse
  await stage("Expérience");
  await click("Compétences et langues");
  await stage("Compétences et langues");
  await click("Ajouter une compétence");
  await fill("#skill0", "Comptabilité");
  await click("Objectifs");
  await stage("Objectifs");
  await js(`[...document.querySelectorAll("label.check")].find((l) => l.textContent === "Trouver un emploi").click()`);
  await click("Récapitulatif");
  await stage("Récapitulatif");
  await click("Composer à partir de mes données");
  await until(`document.querySelector("#summary").value.includes("Comptabilité")`, "résumé");
  await js(`document.querySelector("label.check input").click()`);
  await shot("04-profil-recapitulatif");
  await click("Enregistrer et fermer");
  await title("Bonjour, Essai automatique");
  step("R04 profil sans CV rempli, adresse invalide refusée");

  await click("Verrouiller");
  await title("Choisissez votre profil");
  await click("Essai automatique");
  await title("Ouvrir");
  await fill("#password", "mauvais mot de passe");
  await click("Déverrouiller");
  await alerts("incorrects");
  await fill("#password", PASSWORD);
  await click("Déverrouiller");
  await title("Bonjour, Essai automatique");
  step("R02 réouverture par mot de passe");

  await click("Verrouiller");
  await title("Choisissez votre profil");
  await click("Essai automatique");
  await click("J’ai oublié mon mot de passe");
  await title("Secours avec les 12 mots");
  await fill("#phrase", words.join(" "));
  await fill("#password", NEXT);
  await fill("#confirm", NEXT);
  await click("Retrouver mes données");
  await title("Bonjour, Essai automatique");
  step("R02 secours par la phrase");

  await stop();
  await start();
  await title("Choisissez votre profil");
  await click("Essai automatique");
  await title("Ouvrir");
  for (let i = 0; i < 4; i++) {
    await fill("#password", "mauvais mot de passe");
    await click("Déverrouiller");
    await alerts("incorrects");
    await until(`![...document.querySelectorAll("button")].some((b) => b.disabled)`, "fin de l'essai");
  }
  await click("Déverrouiller");
  await alerts("Attendez 30");
  await shot("03-attente");
  step("R03 attente après cinq échecs");

  await stop();
  await start();
  await title("Choisissez votre profil");
  await click("Essai automatique");
  await title("Ouvrir");
  await fill("#password", NEXT);
  await click("Déverrouiller");
  await alerts("Trop d’essais");
  step("R03 attente conservée après redémarrage");
  await sleep(31_000);
  await click("Déverrouiller");
  await title("Bonjour, Essai automatique");
  step("nouveau mot de passe conservé après redémarrage");

  await click("Mon profil");
  await until(`document.querySelector("#country")?.value === "Cameroun"`, "pays conservé");
  assert.equal(await js(`document.querySelector("#github").value`), "https://github.com/exemple");
  await click("Récapitulatif");
  await until(`document.querySelector("#summary")?.value.includes("Trouver un emploi")`, "résumé conservé");
  assert.equal(await js(`document.querySelector("label.check input").checked`), true);
  await click("Fermer sans enregistrer");
  await title("Bonjour, Essai automatique");
  step("R04 profil et validation conservés après redémarrage");

  await click("Réglages");
  await fill("#minutes", "1");
  await click("Enregistrer");
  await until(`document.querySelector('[role="status"]')?.textContent.includes("Enregistré.")`, "réglage enregistré");
  // Sans clavier ni souris, le moteur ferme la session et l'écran revient au choix du profil.
  // La souris réelle du poste ne doit pas fausser l'essai : ses événements sont arrêtés ici,
  // avant d'atteindre l'application. L'essai ne couvre donc pas le report par l'activité.
  await js(`for (const e of ["keydown","pointerdown","pointermove"]) addEventListener(e, (v) => v.stopImmediatePropagation(), true)`);
  await sleep(75_000);
  await title("Choisissez votre profil");
  await click("Essai automatique");
  await fill("#password", NEXT);
  await click("Déverrouiller");
  await title("Bonjour, Essai automatique");
  await click("Réglages");
  await until(`document.querySelector("#minutes")?.value === "1"`, "réglage conservé");
  step("verrouillage après une minute d'inactivité, réglage conservé");

  // Modules : la source est un site public réel, lu pendant l'essai.
  await click("Sources");
  await title("Sources");
  await fill("#sourceName", "MINESUP");
  await fill("#address", "https://www.minesup.gov.cm");
  await click("Lire et ajouter");
  await until(`document.querySelector('[role="status"]')?.textContent.includes("Lecture terminée")`, "lecture réelle");
  await shot("05-sources");
  step("source publique réelle lue");

  await click("Accueil");
  await until(`!!document.querySelector(".rows li")`, "annonces à l'accueil");
  await sleep(900);
  await shot("06-accueil");
  await js(`document.querySelector(".rows button").click()`);
  await until(`!!document.querySelector("dialog[open] .criteria")`, "fiche");
  await sleep(600);
  await shot("07-fiche");
  await click("Suivre cette annonce");
  await until(`[...document.querySelectorAll("dialog button")].some((b) => b.textContent === "Ne plus suivre")`, "suivie");
  await js(`document.querySelector("dialog[open]").close()`);
  await click("Suivi");
  await until(`!!document.querySelector(".board article")`, "colonne de suivi");
  await click("Préparer");
  await until(`document.querySelector(".board h2")?.textContent === "En préparation"`, "étape suivante");
  await sleep(500);
  await shot("08-suivi");
  step("annonce ouverte, suivie et avancée d'une étape");

  await click("Rechercher");
  await title("Rechercher");
  await fill("#ask", "zzzintrouvable");
  await click("Chercher");
  await until(`document.querySelector(".empty h2")?.textContent === "Rien ne correspond"`, "recherche sans résultat");
  await click("Tout effacer");
  await until(`!!document.querySelector(".rows li")`, "résultats");
  await sleep(600);
  await shot("09-recherche");
  step("recherche locale et filtres");

  await click("Vérifier");
  await fill("#message", "Urgent : vous avez été retenu sans entretien. Envoyez les frais de dossier par Orange Money.");
  await click("Analyser");
  await until(`document.querySelector(".risk strong")?.textContent === "Risque élevé"`, "analyse");
  await sleep(600);
  await shot("10-verifier");
  step("message à risque expliqué");

  await click("Parcours");
  await until(`!!document.querySelector(".paths details")`, "métiers proches");
  await js(`document.querySelector(".paths summary").click()`);
  await sleep(500);
  await shot("11-parcours");
  await click("Mon CV");
  await until(`document.querySelector(".sheet")?.textContent.includes("Comptabilité")`, "aperçu du CV");
  await sleep(500);
  await shot("12-cv");
  step("parcours et CV tirés du profil saisi");

  // Veille : créée après la lecture, puis exécutée ; rappels réglables.
  await click("Veille");
  await title("Veille");
  await click("Nouvelle veille");
  await fill("#watchName", "Tout ce qui paraît");
  await click("Enregistrer");
  await until(`[...document.querySelectorAll(".sources strong")].some((e) => e.textContent === "Tout ce qui paraît")`, "veille créée");
  await click("Lancer");
  await until(`document.querySelector('[role="status"]')?.textContent.includes("Veille terminée")`, "veille exécutée");
  await js(`document.querySelector(".catalogue summary").click()`);
  await until(`document.body.innerText.includes("Sources lues")`, "historique");
  await sleep(600);
  await shot("15-veille");
  await click("Suspendre");
  await until(`document.body.innerText.includes("Suspendue")`, "suspension");
  step("veille créée, exécutée, historisée et suspendue");

  await click("Accueil");
  await until(`!!document.querySelector(".rows li")`, "accueil");
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: "light" }] });
  await sleep(900);
  await shot("13-accueil-clair");
  await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 800, deviceScaleFactor: 1, mobile: false });
  await sleep(900);
  await shot("14-accueil-etroit");
  await send("Emulation.clearDeviceMetricsOverride");
  await send("Emulation.setEmulatedMedia", { features: [] });

  await click("Réglages");
  await until(`!!document.querySelector("#current")`, "réglages");
  await js(`document.querySelector('input[type="checkbox"]').click()`);
  await fill("#current", NEXT);
  await click("Supprimer définitivement");
  await title("Créer mon profil");
  step("profil d'essai supprimé");

  assert.deepEqual(problems, [], "erreurs dans la console (CSP ou script)");
  step("aucune erreur de console");
} finally {
  await stop();
}
