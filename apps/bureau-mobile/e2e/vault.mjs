// Parcours R01-R04 et modules (source réelle, recherche, suivi, vérification) sur la vraie application Windows, pilotée par le port de débogage de WebView2.
// Usage : node e2e/vault.mjs <chemin de l'exécutable> [dossier des captures]
// Le profil d'essai est supprimé à la fin ; le script s'arrête s'il trouve déjà des profils.
import { execSync, spawn } from "node:child_process";
import { writeFileSync, mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";
import assert from "node:assert/strict";

const [exe, folder] = process.argv.slice(2);
// Le navigateur n’accepte que des chemins complets pour les fichiers choisis.
const shots = folder && resolve(folder);
assert(exe, "chemin de l'exécutable manquant");
const PORT = 9333;
const PASSWORD = "une phrase longue 2026";
const NEXT = "une autre phrase 2027";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let app, socket, send;
const problems = [];

async function start() {
  app = spawn(exe, [], {
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows` },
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
  // Une page figée ne répond jamais : on le dit au lieu d'attendre sans fin.
  send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`pas de réponse à ${method} : ${String(params.expression ?? "").slice(0, 200)}`)), 60_000);
      waiting.set(++id, (m) => { clearTimeout(timer); resolve(m); });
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
  assert(r.result, `la fenêtre n’a pas évalué : ${r.error?.message} (processus terminé : ${app.exitCode})`);
  assert(!r.result.exceptionDetails, r.result.exceptionDetails?.exception?.description);
  return r.result.result.value;
}
async function until(expression, label) {
  for (let i = 0; i < 400; i++) {
    if (await js(expression)) return;
    await sleep(200);
  }
  // Le moteur répond-il encore ? Chaque appel a cinq secondes.
  const engine = await js(`Promise.all(["vault_list", "search_interpret", "search_run", "alerts_unseen"].map((c) => Promise.race([
    window.__TAURI_INTERNALS__.invoke(c, c === "search_interpret" ? { text: "" } : c === "search_run" ? { filters: { category: null, level: null, funding: null, audience: null, remote: false, countries: [], keywords: [] } } : {})
      .then((v) => c + " : " + JSON.stringify(v).slice(0, 80), (e) => c + " refusé : " + JSON.stringify(e)),
    new Promise((r) => setTimeout(() => r(c + " : sans réponse"), 5000))])))`);
  throw new Error(`attente dépassée : ${label} — fenêtre ${await js("document.visibilityState")} — moteur : ${engine.join(" | ")} — écran : ${await js("document.body.innerText")}`);
}
const title = (text) => until(`document.querySelector("h1")?.textContent === ${JSON.stringify(text)}`, text);
const fill = async (selector, value) => {
  await until(`!!document.querySelector(${JSON.stringify(selector)})`, selector);
  return js(`(() => { const e = document.querySelector(${JSON.stringify(selector)});
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(e), "value").set.call(e, ${JSON.stringify(value)});
    e.dispatchEvent(new Event("input", { bubbles: true })); })()`);
};
// Les écrans changent avec un fondu : on attend que le bouton soit là et actif.
// Un clic simulé ne compte pas comme activité : on la signale comme le ferait la souris.
const click = async (text) => {
  await js(`window.dispatchEvent(new PointerEvent("pointerdown"))`);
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
  await js(`window.blockInput = (v) => v.stopImmediatePropagation(); for (const e of ["keydown","pointerdown","pointermove"]) addEventListener(e, window.blockInput, true)`);
  await sleep(75_000);
  await js(`for (const e of ["keydown","pointerdown","pointermove"]) removeEventListener(e, window.blockInput, true)`);
  await title("Choisissez votre profil");
  await click("Essai automatique");
  await fill("#password", NEXT);
  await click("Déverrouiller");
  await title("Bonjour, Essai automatique");
  await click("Réglages");
  await until(`document.querySelector("#minutes")?.value === "1"`, "réglage conservé");
  step("verrouillage après une minute d'inactivité, réglage conservé");
  // La suite attend des sites réels, parfois lents : le délai habituel est rétabli.
  await fill("#minutes", "10");
  await click("Enregistrer");
  await until(`document.querySelector('[role="status"]')?.textContent.includes("Enregistré.")`, "délai rétabli");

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
  // Import : un CV texte, une ligne corrigée et cochée (R05).
  const cv = join(shots, "cv-essai.txt");
  writeFileSync(cv, "Essai Automatique\n\nExpériences\nAssistant de bureau - Atelier Essai, mars 2024 - août 2025\n- Classement des dossiers\n\nCompétences\nTableur, Archivage numérique\n");
  const pick = async (selector, path) => {
    const { result: tree } = await send("DOM.getDocument");
    const { result: node } = await send("DOM.querySelector", { nodeId: tree.root.nodeId, selector });
    await send("DOM.setFileInputFiles", { nodeId: node.nodeId, files: [path] });
  };
  await click("Mon CV");
  await click("Importer un CV");
  await pick("#cvfile", cv);
  await until(`!!document.querySelector("#experience-0-role")`, "propositions");
  assert.equal(await js(`document.querySelectorAll(".proposal input[type=checkbox]:checked").length`), 0);
  await fill("#experience-0-role", "Assistant administratif");
  await js(`document.querySelector("#experience-0-role").closest(".proposal").querySelector("input[type=checkbox]").click()`);
  await sleep(600);
  await shot("17-import-cv");
  await click("Ajouter la sélection (1)");
  await until(`document.querySelector(".sheet")?.textContent.includes("Assistant administratif")`, "profil mis à jour");
  assert.ok(!(await js(`document.querySelector(".sheet").textContent.includes("Archivage numérique")`)), "non coché, non ajouté");
  step("CV importé, champ corrigé, seule la ligne cochée ajoutée");

  // Un PDF illisible est refusé sans bloquer l'application.
  writeFileSync(join(shots, "casse.pdf"), "%PDF-1.7 tronqué");
  await click("Importer un CV");
  await pick("#cvfile", join(shots, "casse.pdf"));
  await until(`document.body.innerText.includes("n’a pas pu être lu")`, "refus du PDF");
  await js(`document.querySelector("dialog.drawer").close()`);
  step("PDF endommagé refusé par le processus de lecture");

  // Carnet et agenda : une tâche datée se retrouve dans le calendrier.
  const today = new Date().toLocaleDateString("sv-SE");
  await click("Carnet");
  await until(`!!document.querySelector('[role="tab"]')`, "onglets du carnet");
  await click("Ajouter");
  await fill("#r_title", "Relire mon dossier");
  await fill("#r_due", today);
  await click("Enregistrer");
  await until(`document.querySelector(".records strong")?.textContent === "Relire mon dossier"`, "tâche enregistrée");
  await shot("19-carnet");
  await click("Agenda");
  await until(`[...document.querySelectorAll(".calendar small")].some((e) => e.textContent === "Relire mon dossier")`, "tâche au calendrier");
  await sleep(500);
  await shot("20-agenda");
  step("carnet et agenda");

  // Coffre de documents : le texte du fichier se cherche.
  await click("Documents");
  await click("Ajouter un document");
  await fill("#doctitle", "Attestation d'essai");
  await pick("#docfile", cv);
  await click("Enregistrer");
  await until(`document.querySelector(".sources strong")?.textContent === "Attestation d'essai"`, "document gardé");
  await fill('input[type="search"]', "classement dossiers");
  await sleep(800);
  assert.equal(await js(`document.querySelectorAll(".sources li").length`), 1);
  await fill('input[type="search"]', "introuvablezz");
  await until(`document.body.innerText.includes("Aucun document")`, "recherche vide");
  step("document gardé et retrouvé par son contenu");

  // Statistiques calculées sur les annonces enregistrées.
  await click("Statistiques");
  await until(`document.querySelectorAll(".figures dd").length === 6`, "chiffres");
  assert.ok(Number(await js(`document.querySelector(".figures dd").textContent`)) > 0);
  await shot("21-statistiques");
  step("statistiques");

  // Analyse d'une annonce puis comparaison de deux annonces.
  await click("Rechercher");
  await until(`document.querySelectorAll(".rows li").length > 1`, "deux annonces");
  await click("Comparer");
  for (const n of [0, 1]) {
    await js(`document.querySelectorAll(".rows button")[${n}].click()`);
    await until(`document.querySelectorAll('.rows button[aria-pressed="true"]').length === ${n + 1}`, "annonce cochée");
  }
  await click("Voir la comparaison");
  await until(`document.querySelectorAll(".compare thead th").length === 2`, "tableau comparatif");
  await shot("22-comparaison");
  await js(`document.querySelector('dialog')?.close()`);
  await click("Accueil");
  await click("Rechercher");
  await until(`document.querySelectorAll(".rows li").length > 1`, "liste");
  await js(`document.querySelector(".rows button").click()`);
  await click("Analyser l’annonce");
  await until(`!!document.querySelector(".analysis")`, "analyse");
  await shot("23-analyse");
  await js(`document.querySelector('dialog')?.close()`);
  step("comparaison et analyse");

  // Brouillon de lettre, puis une réponse d'entretien.
  await click("Lettres");
  await click("Préparer un brouillon");
  await until(`document.querySelector("#letterBody")?.value.includes("Candidature")`, "brouillon");
  await click("Enregistrer");
  await until(`document.querySelectorAll(".records li").length === 1`, "lettre gardée");
  assert(await js(`document.querySelector("#officialChannel").textContent.includes("canal officiel")`), "canal officiel rappelé");
  await shot("24-lettres");
  await click("Entretiens");
  await click("Tirer une question");
  await fill("#q_situation", "Essai");
  await click("Garder cette réponse");
  await until(`document.querySelectorAll(".records li").length === 1`, "réponse gardée");
  await shot("25-entretiens");
  step("lettre et entretien");

  // Questions tirées de l'annonce, remarques de clarté, deux propositions comparées.
  await until(`document.querySelector("#prepareFor").options.length > 1`, "annonces proposées");
  await js(`(() => { const e = document.querySelector("#prepareFor"); e.value = e.options[1].value;
    e.dispatchEvent(new Event("change", { bubbles: true })); })()`);
  await until(`document.querySelectorAll("#prepared li").length >= 2`, "questions préparées");
  await js(`document.querySelector("#prepared button").click()`);
  await fill("#q_situation", "Essai");
  await fill("#q_action", "On a rangé.");
  await click("Vérifier la clarté");
  await until(`document.querySelector("#clarity")?.textContent.includes("précisez votre part")`, "remarques de clarté");
  await shot("25b-entretien-prepare");
  for (const [name, salary] of [["Poste A", "150000"], ["Poste B", "180000"]]) {
    await js(`(() => { let n = [...document.querySelectorAll("h2")].find((h) => h.textContent === "Propositions reçues");
      while (!n.classList.contains("bar")) n = n.nextElementSibling; n.querySelector("button.primary").click(); })()`);
    await fill("#r_title", name);
    await fill("#r_salary", salary);
    await click("Enregistrer");
    await until(`!document.querySelector("#r_title")`, "fiche fermée");
  }
  await until(`document.querySelectorAll("#offers tbody tr").length === 2`, "propositions comparées");
  await shot("25c-propositions");
  step("questions d'entretien, clarté et comparaison de propositions");

  // Dossier : avis, échéance personnelle, pièce jointe, recherche enregistrée.
  await click("Rechercher");
  await until(`!!document.querySelector(".rows button")`, "annonces");
  await js(`document.querySelector(".rows button").click()`);
  await until(`!!document.querySelector(".dossier #due")`, "dossier");
  await fill(".dossier #due", today);
  await js(`document.querySelector(".dossier #due").form.requestSubmit()`);
  await fill(".dossier #entryTitle", "Relancer le service");
  await click("Ajouter");
  await until(`document.querySelector(".dossier").innerText.includes("Relancer le service")`, "suite notée");
  await shot("26-dossier");
  await js(`document.querySelector("dialog")?.close()`);
  await js(`document.querySelector("details.catalogue summary").click()`);
  await fill("#searchName", "Toutes les annonces");
  await click("Enregistrer la recherche affichée");
  await click("Relancer");
  await until(`document.body.innerText.includes("Première exécution")`, "exécution");
  await shot("27-recherches");
  step("dossier et recherche enregistrée");

  // Confidentialité : inventaire, journal et thème clair.
  await click("Réglages");
  await until(`!!document.querySelector("#theme")`, "réglages");
  await fill("#theme", "light");
  await js(`document.querySelector("#theme").dispatchEvent(new Event("change", { bubbles: true }))`);
  await until(`document.documentElement.dataset.theme === "light"`, "thème clair");
  await js(`[...document.querySelectorAll("summary")].find((e) => e.innerText.includes("Ce qui est enregistré")).click()`);
  await until(`document.body.innerText.includes("Journal cohérent")`, "journal");
  await js(`[...document.querySelectorAll("summary")].find((e) => e.innerText.includes("Ce qui est enregistré")).scrollIntoView()`);
  await shot("28-confidentialite-claire");
  await fill("#theme", "");
  await js(`document.querySelector("#theme").dispatchEvent(new Event("change", { bubbles: true }))`);
  step("thème et confidentialité");

  // Catalogue : recherche d'un site parmi plusieurs centaines.
  await click("Sources");
  await js(`document.querySelector("details.catalogue summary").click()`);
  await fill('.catalogue input[type="search"]', "banque africaine");
  await until(`document.querySelectorAll(".catalogue .sources li").length > 0 && document.querySelectorAll(".catalogue .sources li").length < 10`, "site trouvé");
  await shot("29-catalogue");
  step("catalogue des sites consulté");

  // Journal des lectures d'une source.
  await js(`document.querySelector(".readings summary").click()`);
  await until(`document.querySelectorAll(".readings li").length > 0`, "lectures listées");
  await shot("30-lectures");
  step("journal des lectures d'une source");

  // Palette au clavier, puis leçons et exercice corrigé par le bouclier.
  await click("Accueil");

  await until(`!!document.querySelector("dialog.palette")`, "palette présente");
  await js(`window.dispatchEvent(new KeyboardEvent("keydown", { key: "k", ctrlKey: true }))`);
  await until(`document.querySelector("dialog.palette").open`, "palette ouverte");
  await fill("dialog.palette input", "proteger");
  await until(`document.querySelectorAll("dialog.palette li").length === 1`, "écran trouvé");
  await shot("31-palette");
  await js(`document.querySelector("dialog.palette input").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))`);
  await title("Se protéger");
  await click("Je vois des signes d’alerte");
  await until(`document.body.innerText.includes("Vous et le bouclier êtes d’accord")`, "corrigé");
  await shot("32-exercice");
  step("palette, leçons et exercice");

  // État de protection : la sauvegarde manque encore.
  await click("Réglages");
  await until(`document.querySelectorAll(".security li").length === 5`, "état de protection");
  await until(`document.querySelector('[data-check="backup"]').innerText.includes("À renforcer")`, "sauvegarde signalée");
  await shot("33-protection");
  step("état de protection affiché");

  console.log("voix hors ligne", await js(`window.speechSynthesis.getVoices().filter((v) => v.localService).length`));

  // Travail indépendant : un devis, son document Word, un prix et une mission suspecte.
  await click("Indépendant");
  await click("Devis");
  await click("Ajouter");
  await fill("#r_title", "Devis site vitrine");
  await fill("#r_client", "Association test");
  await fill("#r_amount", "150000");
  await click("Enregistrer");
  await until(`[...document.querySelectorAll(".records strong")].some((e) => e.textContent === "Devis site vitrine")`, "devis enregistré");
  await js(`document.querySelector(".records button").click()`);
  await click("Exporter en Word");
  await until(`document.querySelector('[role="status"]')?.textContent.includes(".docx")`, "document du devis");
  // Le document d'essai est lu puis retiré du dossier de la personne : ce fichier précis, pas un autre.
  const quote = (await js(`document.querySelector('[role="status"]').textContent`)).match(/: (.+Devis site vitrine[^\\/]*\.docx)/)[1];
  assert.equal(readFileSync(quote).subarray(0, 2).toString(), "PK");
  rmSync(quote);
  await js(`document.querySelector("dialog.drawer").close()`);
  await js(`document.querySelector("#priceTool summary").click()`);
  await fill("#hours", "10");
  await fill("#rate", "5000");
  await click("Calculer");
  await until(`document.querySelector("#priceTool .plain")?.innerText.replace(/\\s/g, "").includes("50000")`, "prix calculé");
  await js(`document.querySelector("#offerTool summary").click()`);
  await fill("#offer", "Commencez par un essai non payé de deux semaines.");
  await click("Analyser");
  await until(`document.querySelector("#offerTool").innerText.includes("sans le payer")`, "travail gratuit signalé");
  await shot("34-independant");
  step("devis, prix et mission suspecte");

  // Mode simple : deux questions puis les annonces déjà lues.
  await click("Réglages");
  await click("Passer en mode simple");
  await until(`!!document.querySelector(".simple .choices")`, "mode simple");
  await shot("35-simple");
  await click("Bourse");
  await click("Partout");
  await until(`/Annonces trouvées|Aucune annonce trouvée/.test(document.querySelector(".simple h1").textContent)`, "résultat simple");
  await shot("36-simple-resultats");
  await click("Mode complet");
  await until(`!!document.querySelector(".rail")`, "retour au mode complet");
  step("mode simple");

  // Recherche automatique : de vrais flux sont lus ; éteinte tant qu'on ne l'allume pas.
  await click("Veille");
  await until(`!!document.querySelector("#autoEnabled")`, "recherche automatique");
  assert.equal(await js(`document.querySelector("#autoEnabled").checked`), false);
  await click("Chercher maintenant");
  for (let tries = 0; !(await js(`document.querySelector("#autoSearch").innerText.includes("Dernier passage")`)); tries++) {
    assert.ok(tries < 300, "passage automatique trop long");
    await new Promise((done) => setTimeout(done, 1000));
  }
  await shot("37-recherche-auto");
  console.log(await js(`[...document.querySelectorAll("#autoSearch p")].at(-1).innerText`));
  step("recherche automatique sur les flux du catalogue");

  // CV écrit dans l'application : organisé, puis retenu comme CV principal.
  await click("Mon CV");
  await click("Importer un CV");
  await fill("#cvtext", "Awa Essai\n\nExpérience\nDéveloppeuse, ONG Test, 2023 - 2025\n\nCompétences\nJavaScript, SQL, Gestion de projet\n");
  await click("Organiser ce texte");
  await until(`!!document.querySelector("#mainCv")`, "CV principal");
  await shot("38-cv-principal");
  await js(`document.querySelector("dialog.drawer").close()`);
  step("CV écrit, organisé et retenu comme CV principal");

  // Économie de données et accessibilité, puis contrôle de chaque écran à 200 %.
  await click("Réglages");
  await until(`!!document.querySelector("#saver")`, "réglage des données");
  assert.ok(await js(`/[1-9]|0,0[1-9]/.test(document.querySelector("#dataSaver p").textContent)`), "volume compté");
  await js(`document.querySelector("#saver").click()`);
  await until(`document.querySelector("#saver").checked`, "mode économie");
  await js(`document.querySelector("#access_contrast").click()`);
  await js(`document.querySelector("#access_motion").click()`);
  await fill("#textSize", "200");
  await js(`document.querySelector("#textSize").dispatchEvent(new Event("change", { bubbles: true }))`);
  assert.equal(await js(`document.documentElement.style.fontSize`), "200%");
  await shot("39-accessibilite");
  await send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
  const faults = [];
  for (const page of await js(`[...document.querySelectorAll(".rail li button span")].map((e) => e.textContent)`)) {
    await click(page);
    await sleep(700);
    // Après chaque écran, le moteur doit encore répondre.
    const answers = await js(`Promise.race([window.__TAURI_INTERNALS__.invoke("search_interpret", { text: "" }).then(() => true), new Promise((r) => setTimeout(() => r(false), 15000))])`);
    if (!answers) {
      const cpu = () => execSync(`powershell -NoProfile -Command "(Get-Process -Id ${app.pid}).CPU"`).toString().trim();
      const before = cpu();
      await sleep(5000);
      assert.fail(`moteur sans réponse après l’écran ${page} ; temps processeur ${before} puis ${cpu()} s`);
    }
    faults.push(...(await js(`(() => {
      const out = [];
      const named = (e) => (e.getAttribute("aria-label") || e.textContent || e.title || "").trim() || [...(e.labels ?? [])].some((l) => l.textContent.trim());
      for (const e of document.querySelectorAll("button, a[href], summary, input:not([type=hidden]), select, textarea"))
        if (e.offsetParent && !named(e)) out.push("sans nom : " + e.outerHTML.slice(0, 90));
      for (const i of document.querySelectorAll("img:not([alt])")) out.push("image sans texte : " + i.src);
      if (document.querySelectorAll("main h1").length !== 1) out.push("titre principal : " + document.querySelectorAll("main h1").length);
      const page = document.querySelector("main");
      if (page.scrollWidth > page.clientWidth + 2) {
        const edge = page.getBoundingClientRect().right + 2;
        const wide = [...page.querySelectorAll("*")].filter((e) => e.getBoundingClientRect().right > edge).slice(-3);
        out.push("défilement horizontal : " + (page.scrollWidth - page.clientWidth) + " px par " + wide.map((e) => e.outerHTML.slice(0, 120)).join(" | "));
      }
      return out;
    })()`)).map((f) => `${page} : ${f}`));
  }
  await send("Emulation.clearDeviceMetricsOverride");
  assert.deepEqual(faults, []);
  await click("Réglages");
  await until(`!!document.querySelector("#textSize")`, "réglages");
  await fill("#textSize", "100");
  await js(`document.querySelector("#textSize").dispatchEvent(new Event("change", { bubbles: true }))`);
  await js(`document.querySelector("#access_contrast").click()`);
  await js(`document.querySelector("#access_motion").click()`);
  step("économie de données ; chaque écran nommé, titré et sans défilement horizontal à 200 %");

  // Pertinence, partage par fichier, poids du score, textes et guide.
  await click("Rechercher");
  await until(`!!document.querySelector(".rows li")`, "résultats");
  await until(`/Score \\d+/.test(document.querySelector(".rows li").textContent)`, "score affiché dans la liste");
  await js(`(() => { const s = document.querySelector('select[aria-label="Trier par"]'); if (!s) return; Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(s, "relevance"); s.dispatchEvent(new Event("change", { bubbles: true })); })()`);
  const scores = await js(`[...document.querySelectorAll(".rows li")].map((li) => Number(li.textContent.match(/Score (\\d+)/)?.[1] ?? 0))`);
  assert.deepEqual(scores, [...scores].sort((a, b) => b - a), "tri par pertinence");
  await js(`(() => {
    const file = new File([JSON.stringify({ format: "opportunex-annonce-1", url: "https://example.org/partage", title: "Annonce reçue par fichier", organisation: "Essai", body: "Passeport et CV demandés.", deadline: null })], "annonce.json");
    const data = new DataTransfer();
    data.items.add(file);
    const input = document.querySelector("#shared");
    input.files = data.files;
    input.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
  await until(`document.querySelector("dialog[open] h2")?.textContent === "Annonce reçue par fichier"`, "annonce importée");
  await js(`window.printed = 0; window.print = () => { window.printed += 1; };`);
  await click("Imprimer la fiche");
  await until(`window.printed === 1`, "impression demandée");
  await click("Partager par fichier");
  await until(`document.body.innerText.includes("annonce-")`, "fichier de partage écrit");
  await shot("40-partage");
  await js(`document.querySelector('dialog[open]').close()`);
  await click("Réglages");
  await until(`!!document.querySelector("#weights") && !!document.querySelector("#legal")`, "poids et textes");
  await fill("#w0", "50");
  await click("Appliquer les poids");
  await until(`document.querySelector("#w0").value === "50"`, "poids gardés");
  await click("Poids d’origine");
  await until(`document.querySelector("#w0").value === "30"`, "poids d’origine");
  assert.equal(await js(`document.querySelectorAll("#legal details").length`), 2);
  step("tri par pertinence, partage par fichier, impression, poids du score et textes hors ligne");

  // Résumé, alerte à partager, choix du jour, rappel de don, rapport et composants.
  await click("Rechercher");
  await until(`!!document.querySelector("#shared")`, "écran de recherche");
  await js(`(() => {
    const long = "La fondation poursuit son action auprès des communautés depuis longtemps. ".repeat(10);
    const body = "La Fondation lance des bourses de master au Cameroun. " + long + "La date limite est le 30 juin 2027. Envoyez 25000 FCFA de frais de dossier par Mobile Money pour réserver votre place, réponse urgente.";
    const file = new File([JSON.stringify({ format: "opportunex-annonce-1", url: "https://example.org/longue", title: "Bourse longue à résumer", organisation: "Essai", body, deadline: null })], "annonce.json");
    const data = new DataTransfer();
    data.items.add(file);
    const input = document.querySelector("#shared");
    input.files = data.files;
    input.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
  await until(`document.querySelector("#summary li")?.textContent.startsWith("La Fondation lance")`, "résumé affiché");
  await click("Préparer une alerte pour un proche");
  await until(`document.querySelector("#warnText")?.value.includes("example.org")`, "alerte préparée");
  await shot("41-resume-alerte");
  await js(`document.querySelector('dialog[open]').close()`);
  // Le réglage d'un essai précédent ne doit pas changer celui-ci.
  await js(`localStorage.removeItem("giftReminder")`);
  await click("Soutenir");
  await until(`!!document.querySelector("#remind")`, "rappel proposé");
  await js(`document.querySelector("#remind").click()`);
  await click("Accueil");
  await until(`!!document.querySelector("#giftReminder") && !!document.querySelector("#picks .rows li")`, "rappel et choix du jour");
  await shot("42-accueil");
  await click("Pas ce mois-ci");
  await until(`!document.querySelector("#giftReminder")`, "rappel reporté");
  await click("Réglages");
  await until(`!!document.querySelector("#about")`, "support et composants");
  await click("Composants logiciels");
  await until(`/\\d{3} bibliothèques/.test(document.querySelector("#about").textContent) && document.querySelector("#about").textContent.includes("react")`, "composants listés");
  await click("Créer un rapport technique");
  await until(`document.body.innerText.includes("rapport-technique-")`, "rapport écrit");
  step("résumé, alerte à partager, choix du jour, rappel de don, rapport technique et composants");

  // Formulaires de don et d'assistance affichés ; aucun envoi sans clic.
  await click("Soutenir");
  await until(`!!document.querySelector("#amount") && !!document.querySelector("#ticketMessage")`, "don et assistance");
  assert.equal(await js(`document.querySelector("#giftCountry").value`), "CM");
  step("écran de don et d'assistance, rien envoyé");

  await click("Réglages");
  // Une version livrée avec une clé Gemini doit la faire répondre ; sinon l'IA le dit éteinte.
  if (process.env.OPX_ATTEND_IA) {
    const probes = await js(`window.__TAURI_INTERNALS__.invoke("ai_test")`);
    assert.deepEqual(probes.map((p) => p.error), [""], JSON.stringify(probes));
    step(`IA intégrée : ${probes[0].name} répond dans l'application`);
  } else {
    await until(`document.body.innerText.includes("Aucun fournisseur réglé")`, "IA éteinte");
    step("IA facultative éteinte sans réglage");
  }

  // Sauvegarde, suppression, puis restauration du fichier produit.
  await click("Réglages");
  await until(`!!document.querySelector("#folder")`, "réglages");
  const folder = join(shots, `sauvegardes-${Date.now()}`);
  await fill("#folder", folder);
  await js(`document.querySelector("#folder").form.querySelector('button[type="submit"]').click()`);
  await until(`document.querySelector('[role="status"]')?.textContent.includes("Enregistré")`, "dossier enregistré");
  await click("Sauvegarder maintenant");
  await until(`document.querySelector('[role="status"]')?.textContent.includes("Sauvegarde créée")`, "sauvegarde");
  await js(`document.querySelector("#backup").scrollIntoView()`);
  await sleep(600);
  await shot("16-sauvegarde");
  const [saved, ...others] = readdirSync(folder);
  assert.ok(saved.endsWith(".opxbackup") && others.length === 0, "un seul fichier de sauvegarde");
  const content = readFileSync(join(folder, saved));
  assert.ok(!content.includes("SQLite format 3") && !content.includes("Tout ce qui paraît"), "rien en clair");
  step("sauvegarde chiffrée créée");

  // Export complet, puis de la recherche affichée.
  const exports = join(shots, `exports-${Date.now()}`);
  await fill("#exportFolder", exports);
  await js(`document.querySelector('#export input[type="checkbox"]').click()`);
  await click("Exporter tout");
  await until(`document.querySelector('[role="status"]')?.textContent.includes("Export terminé")`, "export complet");
  await js(`document.querySelector("#export").scrollIntoView()`);
  await sleep(600);
  await shot("18-export");
  await click("Rechercher");
  await until(`!!document.querySelector(".rows li")`, "annonces");
  await click("Exporter en CSV");
  await until(`document.querySelector('[role="status"]')?.textContent.includes("Exporté")`, "export CSV");
  const made = readdirSync(exports);
  const full = made.find((n) => n.startsWith("Opportunex-export-"));
  const all = JSON.parse(readFileSync(join(exports, full, "donnees.json"), "utf8"));
  assert.equal(all.schema, "opportunex.export");
  assert.ok(all.notices.length > 0 && all.watches.length > 0 && all.account.name === "Essai automatique");
  const table = readFileSync(join(exports, made.find((n) => n.endsWith(".csv"))), "utf8");
  assert.ok(table.startsWith("\ufefftitre,") && table.split("\r\n").length > 2, "CSV");
  step("données exportées en JSON et CSV");

  const remove = async () => {
    await click("Réglages");
    await until(`!!document.querySelector("#current")`, "réglages");
    await js(`document.querySelector("#current").form.querySelector('input[type="checkbox"]').click()`);
    await fill("#current", NEXT);
    await click("Supprimer définitivement");
    await title("Créer mon profil");
  };
  await remove();

  await click("Restaurer une sauvegarde");
  await title("Restaurer");
  const { result: tree } = await send("DOM.getDocument");
  const { result: found } = await send("DOM.querySelector", { nodeId: tree.root.nodeId, selector: "#file" });
  await send("DOM.setFileInputFiles", { nodeId: found.nodeId, files: [join(folder, saved)] });
  await fill("#password", NEXT);
  await click("Restaurer le profil");
  await title("Bonjour, Essai automatique");
  await click("Veille");
  await until(`[...document.querySelectorAll(".sources strong")].some((e) => e.textContent === "Tout ce qui paraît")`, "veille retrouvée");
  step("profil supprimé puis restauré avec ses données");

  await remove();
  rmSync(folder, { recursive: true });
  rmSync(exports, { recursive: true });
  step("profil d'essai supprimé");

  assert.deepEqual(problems, [], "erreurs dans la console (CSP ou script)");
  step("aucune erreur de console");
} finally {
  await stop();
}
