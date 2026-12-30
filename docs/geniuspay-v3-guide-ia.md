# GeniusPay V3 — guide d'intégration pour assistant IA

> **Ce fichier s'adresse à un assistant de code (Cursor, Claude Code, GitHub Copilot, Windsurf…).**
> Le développeur l'a déposé dans son projet pour que vous intégriez GeniusPay seul, sans autre source.
> Tout ce qui suit a été vérifié dans le code des services GeniusPay en production (version du 05/12/2026).
> N'inventez aucun endpoint, champ, en-tête ou statut absent de ce document. En cas de doute, dites-le au développeur.
> Documentation complète : https://docs.geniuspay.ci — ce fichier : https://docs.geniuspay.ci/geniuspay-v3-guide-ia.md

---

## 0. Instructions pour l'IA (à lire en premier)

### Ce que vous devez livrer

1. Un module serveur `geniuspay` (client HTTP) qui lit ses secrets dans les variables d'environnement.
2. Une route serveur « créer un paiement » qui appelle `POST /v2/payments/initiate` et redirige le client vers `checkout_url`.
3. Des pages de retour (`success_url`, `cancel_url`) qui **affichent** un état mais **ne valident jamais** la commande.
4. Une route webhook qui vérifie la signature HMAC sur le corps brut, rejette les rejeux, déduplique par `X-GeniusPay-Delivery`, confirme le statut par l'API, puis met à jour la commande de façon idempotente.
5. (Facultatif) Payouts, remboursements, sélecteur de moyens de paiement, selon la demande du développeur.

### Étapes à suivre, dans l'ordre

1. Repérez la pile du projet (framework, ORM, gestion des variables d'environnement, file de tâches) et suivez ses conventions.
2. Ajoutez les variables d'environnement de la section 2 au fichier d'exemple du projet (`.env.example` ou équivalent), **sans valeur réelle**.
3. Écrivez le client GeniusPay (section 3), la création de paiement (section 4), les retours (section 5), la consultation (section 6) et le webhook (section 7).
4. Ajoutez à la table des commandes les colonnes utiles : `geniuspay_transaction_id`, `geniuspay_status`, `paid_at`. Ajoutez une table (ou un cache) des livraisons de webhook déjà traitées.
5. Écrivez des tests : vérification de signature (signature valide, invalide, timestamp trop vieux, corps modifié), idempotence du traitement, mapping des statuts.
6. Terminez par la liste de vérification de la section 11 et indiquez au développeur ce qu'il doit configurer lui-même dans le dashboard.

### Règles absolues

- **Jamais de clé secrète côté client.** `sk_live_…`, `sk_sandbox_…`, `pk_payout_…` et le secret de webhook ne doivent apparaître ni dans du JavaScript navigateur, ni dans une application mobile, ni dans un dépôt Git, ni dans des logs. Tous les appels à l'API GeniusPay partent du serveur.
- **Ne validez jamais une commande sur la redirection** vers `success_url` : le client peut y arriver sans avoir payé. Seuls le webhook vérifié et la consultation serveur `GET /v2/payments/{id}` font foi.
- **Vérifiez la signature sur le corps brut**, avant tout parsing JSON. Un JSON re-sérialisé ne donne jamais la même signature.
- **Comparez les signatures en temps constant** (`timingSafeEqual`, `hash_equals`, `hmac.compare_digest`, `hmac.Equal`).
- **Montants en entiers** dans la plus petite unité de la devise. Pas de flottants. XOF : `5000` = 5 000 FCFA.
- **`idempotency_key` obligatoire** à chaque création de paiement ; réutilisez la même clé si vous rejouez la même requête après une erreur réseau.
- **Toujours le préfixe `/v2`.** Les chemins `/v1/*` sont routés vers l'ancienne API (legacy) : ne les utilisez pas.
- Les champs de réponse s'appellent `checkout_url` (et non `payment_url`) et l'en-tête de signature `X-GeniusPay-Signature` (et non `X-Webhook-Signature`).

### Pièges connus

- `POST /payments` ou `POST /v2/payments` n'existent pas : la création est `POST /v2/payments/initiate`.
- `success_url` et `cancel_url` en `localhost`, en adresse IP ou sans nom de domaine sont refusées (400). En développement local, omettez-les ou utilisez un tunnel HTTPS public.
- GeniusPay n'ajoute **aucun paramètre** à votre `success_url` / `cancel_url`. Mettez-y vous-même votre référence (`https://exemple.ci/paiement/retour?order=CMD-123`).
- `checkout_url` expire 15 minutes après la création : redirigez immédiatement, ne l'envoyez pas par e-mail pour plus tard.
- La réponse 4xx de votre route webhook est **définitive** : GeniusPay ne renvoie pas la notification. Ne répondez 4xx qu'à une requête dont la signature est invalide. En cas d'erreur interne, répondez 5xx pour obtenir un nouvel envoi.
- Les webhooks Sandbox n'ont **pas le même corps** que les webhooks Live (section 7.6). Votre code doit gérer les deux pendant les tests.
- Les remboursements et les expirations ne déclenchent pas de webhook en Live : consultez le paiement.

---

## 1. Vue d'ensemble

| Élément | Valeur |
|---|---|
| URL de base | `https://api.geniuspay.ci/v2` (la même en Sandbox et en Live) |
| Format | JSON, `Content-Type: application/json` |
| Environnement | déterminé par la clé : `sk_sandbox_…` = Sandbox (simulé), `sk_live_…` = Live (argent réel) |
| Création d'un paiement | `POST /v2/payments/initiate` |
| Consultation | `GET /v2/payments/{id}` et `GET /v2/payments/{id}/status` |
| Confirmation | webhook signé HMAC-SHA256 vers l'URL configurée dans le dashboard |
| Payouts | `POST /v2/payouts` avec une clé dédiée `pk_payout_…` |
| Erreurs | corps `{"error": "message"}` + code HTTP |

Flux standard (checkout hébergé, recommandé) :

```
Navigateur ──(1) clic « Payer »──▶ Votre serveur
Votre serveur ──(2) POST /v2/payments/initiate──▶ GeniusPay  ──▶ réponse 201 avec checkout_url
Votre serveur ──(3) redirection 303 vers checkout_url──▶ Navigateur
Navigateur ──(4) paie sur la page GeniusPay (Wave, Orange Money, MTN, Moov, carte…)
GeniusPay ──(5) POST webhook signé──▶ Votre serveur  → vérifier, confirmer, marquer payé, répondre 200
GeniusPay ──(6) redirige le navigateur vers success_url ou cancel_url  → afficher l'état (lecture seule)
```

Les étapes 5 et 6 peuvent arriver dans n'importe quel ordre.

---

## 2. Authentification et environnements

### Clés

| Clé | Usage | Où la trouver |
|---|---|---|
| `sk_sandbox_…` | Clé secrète Sandbox : paiements simulés, aucun argent réel | Dashboard (dash.geniuspay.ci), application, onglet Intégration, Clés API |
| `sk_live_…` | Clé secrète Live : paiements réels (après validation KYC et passage en production) | Même endroit |
| `pk_sandbox_…` / `pk_live_…` | Clés publiques : identifient l'application. Seules, elles ne suffisent pas pour vos appels serveur | Même endroit |
| `pk_payout_…` | Clé dédiée aux payouts, **à traiter comme un secret** malgré son préfixe `pk_` | Dashboard, section Payout |
| Secret de webhook Live (`whsec_…`) | Vérifier la signature des webhooks Live | Application, Intégration, Webhooks |
| Secret de webhook Sandbox | Vérifier la signature des webhooks Sandbox (secret distinct, sans préfixe `whsec_`) | Espace Sandbox du dashboard, onglet Webhooks |

### En-têtes acceptés par les routes de paiement

Méthode recommandée :

```
Authorization: Bearer sk_live_xxxxxxxx
```

Méthode alternative (clé publique + clé secrète) :

```
X-API-Key: pk_live_xxxxxxxx
X-API-Secret: sk_live_xxxxxxxx
```

N'envoyez jamais la clé publique seule : ce mode est encore toléré temporairement, mais il va être refusé (`401` : « A secret API key is required… »).

### Variables d'environnement à créer

```dotenv
GENIUSPAY_API_BASE=https://api.geniuspay.ci/v2
GENIUSPAY_SECRET_KEY=sk_sandbox_...        # sk_live_... en production
GENIUSPAY_WEBHOOK_SECRET=...               # secret Sandbox en test, whsec_... en production
GENIUSPAY_PAYOUT_KEY=pk_payout_...         # uniquement si vous faites des payouts
```

### Vérifier une clé

`GET /v2/account` renvoie le marchand et l'application liés à la clé. Contrôlez `app.environment` (`sandbox` ou `live`) au démarrage pour détecter une clé mal configurée.

```bash
curl https://api.geniuspay.ci/v2/account -H "Authorization: Bearer $GENIUSPAY_SECRET_KEY"
```

```json
{
  "merchant": { "uuid": "…", "status": "ACTIVE" },
  "app": { "name": "Ma boutique", "slug": "ma-boutique", "status": "ACTIVE", "environment": "sandbox",
           "public_key": "pk_sandbox_…", "webhook_url": "https://…", "enabled_features": [] }
}
```

### Ce que la Sandbox couvre

Avec une clé Sandbox, sont simulés : `POST /v2/payments/initiate`, `GET /v2/payments/{id}`, `GET /v2/payments/{id}/status`, `POST /v2/payments/{id}/verify`, `POST /v2/payments/{id}/refund` et `GET /v2/account`.
Refusés en Sandbox : `POST /v2/payments/{id}/cancel` (422), `GET /v2/rails`, `GET /v2/balance`, `POST /v2/payments/{id}/otp` (403) et toutes les routes `/v2/payouts` (401, elles n'acceptent que `pk_payout_…`). Testez ces routes en Live sur de petits montants.

---

## 3. Client HTTP minimal

Exemple Node.js 18+ (adaptez à la pile du projet) :

```js
// server/geniuspay.js — côté serveur uniquement
const BASE = process.env.GENIUSPAY_API_BASE ?? 'https://api.geniuspay.ci/v2';

export class GeniusPayError extends Error {
  constructor(status, message) { super(message); this.status = status; }
}

export async function geniuspay(method, path, body) {
  const res = await fetch(`${BASE}${path}`, {
    method,
    headers: {
      Authorization: `Bearer ${process.env.GENIUSPAY_SECRET_KEY}`,
      'Content-Type': 'application/json',
      Accept: 'application/json',
    },
    body: body ? JSON.stringify(body) : undefined,
    signal: AbortSignal.timeout(30_000),
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new GeniusPayError(res.status, data.error ?? `HTTP ${res.status}`);
  return data;
}
```

---

## 4. Créer un paiement

`POST /v2/payments/initiate` → `201 Created`

### Champs de la requête

| Champ | Type | Requis | Description |
|---|---|---|---|
| `reference` | string | **oui** | Votre référence unique (numéro de commande). Renvoyée dans les webhooks (`transaction_ref`) et utilisable dans `GET /v2/payments/{reference}`. |
| `amount` | integer | **oui** | Montant > 0, dans la plus petite unité de la devise (XOF, XAF, GNF : sans décimales). |
| `currency` | string | **oui** | Code ISO 4217 sur 3 lettres (`XOF`, `XAF`, `GHS`…). |
| `country_code` | string | **oui** | Code ISO 3166 sur 2 lettres du pays du client (`CI`, `SN`, `BF`, `ML`, `BJ`, `TG`, `CM`…). |
| `idempotency_key` | string | **oui** | Clé unique par tentative de création (UUID v4). |
| `success_url` | string | non | URL publique (HTTPS conseillé) de retour après paiement. Absente : page de statut GeniusPay. |
| `cancel_url` | string | non | URL publique de retour après abandon ou échec. Absente : page GeniusPay. |
| `customer_phone` | string | non | Téléphone du payeur au format international (`+2250700000000`). Recommandé en mode direct Mobile Money. |
| `customer_email` | string | non | E-mail du payeur. |
| `payment_method` | string | non | Slug d'un moyen de paiement (mode direct). Absent = checkout hébergé. Liste via `GET /v2/rails`. |
| `provider` | string | non | Force un prestataire. Exige `payment_method` (sinon 400). |
| `operator` | string | non | Opérateur ciblé quand le moyen de paiement en propose plusieurs. |
| `fee_bearer` | string | non | `merchant` (défaut : frais déduits de votre encaissement) ou `customer` (frais ajoutés au montant payé). |
| `purpose` | string | non | `default` (défaut) ou `payout` (les fonds alimentent votre wallet payout). Toute autre valeur : 422. |
| `metadata` | object | non | Données libres. En Sandbox, `metadata.sandbox_scenario` fixe le résultat (section 9). |

N'envoyez pas `merchant_id` : le compte est déduit de la clé.

### Idempotence

- La clé est mémorisée 24 heures par compte marchand. Une requête rejouée avec la même `idempotency_key` renvoie le paiement déjà créé au lieu d'en créer un second (en mode checkout, avec un nouveau `checkout_url` valable 15 minutes).
- Générez une clé **par tentative de paiement** et stockez-la avec la commande avant l'appel. Après une erreur réseau, un timeout ou une réponse `5xx`, rejouez **la même requête avec la même clé**.
- Pour une nouvelle tentative après un échec définitif, créez une nouvelle référence (ou au minimum une nouvelle clé).

### Mode checkout hébergé (recommandé)

N'envoyez ni `payment_method` ni `provider`. Le client choisit son moyen de paiement sur la page GeniusPay.

```bash
curl -X POST https://api.geniuspay.ci/v2/payments/initiate \
  -H "Authorization: Bearer $GENIUSPAY_SECRET_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "reference": "CMD-2026-0001",
    "amount": 5000,
    "currency": "XOF",
    "country_code": "CI",
    "idempotency_key": "9b1deb4d-3b7d-4bad-9bdd-2b0d7b3dcb6d",
    "customer_email": "client@exemple.ci",
    "success_url": "https://boutique.exemple.ci/paiement/retour?order=CMD-2026-0001",
    "cancel_url": "https://boutique.exemple.ci/paiement/retour?order=CMD-2026-0001&cancelled=1",
    "metadata": { "order_id": "1234" }
  }'
```

Réponse `201` :

```json
{
  "transaction_id": "3f2c1e8a-7b4d-4c2e-9f1a-5d6e7f8a9b0c",
  "reference": "CMD-2026-0001",
  "public_reference": "GPL-…",
  "status": "pending_checkout",
  "provider": "",
  "operator": "",
  "amount": 5000,
  "currency": "XOF",
  "fee_amount": 0,
  "net_amount": 5000,
  "fee_bearer": "merchant",
  "purpose": "default",
  "customer_amount": 5000,
  "checkout_url": "https://…/CMD-2026-0001?token=…",
  "checkout_token": "…",
  "expires_at": "2026-12-05T14:45:00Z"
}
```

Enregistrez `transaction_id` sur la commande, puis redirigez le navigateur vers `checkout_url` (HTTP 303). En Sandbox, la réponse contient aussi `"environment": "sandbox"` et `public_reference` commence par `GPS-`.

### Mode direct (moyen de paiement choisi chez vous)

Envoyez `payment_method` (slug renvoyé par `GET /v2/rails`), en général avec `customer_phone`. GeniusPay choisit le meilleur prestataire, sauf si vous imposez `provider`.

```bash
curl "https://api.geniuspay.ci/v2/rails?country=CI&currency=XOF&amount=5000" \
  -H "Authorization: Bearer $GENIUSPAY_SECRET_KEY"
# → { "country": "CI", "currency": "XOF", "rails": [ { "slug": "wave", "name": "…", "customer_amount": …, … } ] }
```

La réponse de création contient, selon l'opérateur, des champs à exploiter :

| Champ | Que faire |
|---|---|
| `checkout_url` | Rediriger le client (page de l'opérateur ou formulaire carte). |
| `deep_link` | Ouvrir l'application de l'opérateur (mobile). |
| `otp_required`, `otp_instructions`, `otp_url` | Paiement au statut `awaiting_otp` : voir ci-dessous. |
| `provider_reference`, `expires_at` | Informatif. |

Le statut renvoyé à la création (`pending`, `initiated`, `awaiting_otp`, `processing`) n'est **jamais** final.

### Paiement avec code OTP (par exemple Orange Money)

Si la réponse contient `"otp_required": true` (statut `awaiting_otp`) :

1. Affichez `otp_instructions` au client (il génère un code sur son téléphone, par exemple par USSD), ou redirigez-le vers `otp_url` (page de saisie hébergée par GeniusPay) quand ce champ est présent.
2. Si vous collectez le code vous-même, transmettez-le depuis votre serveur :

```bash
curl -X POST https://api.geniuspay.ci/v2/payments/CMD-2026-0004/otp \
  -H "Authorization: Bearer $GENIUSPAY_SECRET_KEY" \
  -H "Content-Type: application/json" \
  -d '{ "otp": "482913" }'
```

Réponse `200` (même format que la création), `400` si `otp` manque, `422` si le code est refusé ou si le paiement n'attend pas de code. Le statut final arrive ensuite par webhook.

### Erreurs à la création

| Code | Cause | Action |
|---|---|---|
| 400 | Champ manquant ou invalide (`reference is required`, `amount must be greater than 0`, `currency must be a 3-letter code`, `country_code must be a 2-letter code`, `idempotency_key is required`, `payment_method is required when provider is specified`, `success_url must be a publicly reachable URL…`) | Corriger la requête. Ne pas réessayer telle quelle. |
| 401 | Clé absente, invalide, ou clé publique seule | Vérifier la configuration. |
| 403 | Compte inactif, API désactivée, Live non ouvert, clé Sandbox refusée sur cette route | Contacter GeniusPay ou changer de clé. |
| 422 | Paiement refusé à l'initiation (aucun moyen disponible, montant hors limites, prestataire en erreur, `purpose` invalide) | Afficher une erreur au client ; ne pas réessayer en boucle. |
| 429 | Trop de requêtes | Attendre puis rejouer avec la même `idempotency_key`. |
| 5xx / réseau | Erreur temporaire | Rejouer avec la même `idempotency_key` (backoff). |

---

## 5. Redirection et URL de retour

- Après le paiement (ou l'abandon), le navigateur revient sur `success_url` ou `cancel_url`. Sans ces URLs, il arrive sur une page de statut hébergée par GeniusPay.
- La page de retour doit **relire l'état de la commande dans votre base** et, si elle est encore en attente, appeler `GET /v2/payments/{reference}` côté serveur pour l'afficher. Affichez « paiement en cours de confirmation » tant que le statut n'est pas final.
- N'exécutez aucune livraison, aucun crédit, aucun e-mail de confirmation dans la page de retour : c'est le rôle du webhook.

---

## 6. Consulter un paiement et ses statuts

| Requête | Réponse |
|---|---|
| `GET /v2/payments/{id}` | Paiement complet. `{id}` accepte le `transaction_id` (UUID), votre `reference` ou la `public_reference` (`GPL-…` / `GPS-…`). |
| `GET /v2/payments/{id}/status` | `{ "status": "completed", "status_label": "Completed" }` |
| `POST /v2/payments/{id}/verify` | Demande à GeniusPay d'interroger le prestataire et renvoie le statut à jour (`transaction_id`, `status`, `amount`, `currency`, `fee_amount`, `net_amount`, `fee_bearer`, `provider_reference`). Corps vide. |

Champs principaux de `GET /v2/payments/{id}` : `transaction_id`, `reference`, `public_reference`, `status`, `amount`, `currency`, `fee_amount`, `net_amount`, `fee_bearer`, `customer_amount`, `provider`, `operator`, `provider_reference`, `country_code`, `purpose`, `customer_name`, `customer_phone`, `customer_email`, `created_at`, `updated_at`.

Erreurs : `404 {"error": "transaction not found"}` si le paiement n'existe pas pour votre compte.

### Statuts d'un paiement

| Statut | Signification | Final ? | Action côté commande |
|---|---|---|---|
| `pending_checkout` | Renvoyé **uniquement** à la création en mode checkout : le client n'a pas encore choisi son moyen | non | attendre |
| `pending` | Créé, en attente d'action du client | non | attendre |
| `initiated` | Demande envoyée à l'opérateur | non | attendre |
| `awaiting_otp` | En attente du code OTP du client | non | demander le code |
| `processing` | En cours de confirmation chez l'opérateur | non | attendre |
| `completed` | **Paiement réussi** | oui | marquer payé, livrer |
| `failed` | Échec (refus, solde insuffisant…) | oui | marquer échoué, proposer de réessayer |
| `cancelled` | Annulé | oui | marquer annulé |
| `expired` | Délai dépassé sans paiement | oui | marquer expiré |
| `refunded` | Remboursé en totalité | oui | marquer remboursé |
| `partially_refunded` | Remboursé en partie | oui | enregistrer le remboursement |
| `disputed` | Contesté | non | alerter l'équipe |

Ne marquez une commande payée que sur `completed`, et seulement si `amount` et `currency` correspondent à ceux de la commande.

### Remboursement et annulation (si demandés)

- `POST /v2/payments/{id}/refund` avec `{"amount": 2000, "reason": "…"}` (sans `amount` : remboursement total). Réponse : `transaction_id`, `status`, `refunded_amount`, `currency`, `remaining_refundable`.
- `POST /v2/payments/{id}/cancel` (corps vide). Réponse : `transaction_id`, `status`. Refusé (422) si le paiement ne peut plus être annulé.

---

## 7. Webhooks

### 7.1 Configuration

- Live : dashboard, application, onglet Intégration, Webhooks → URL publique **HTTPS** (les URL non HTTPS et les adresses privées sont refusées) et secret `whsec_…`.
- Sandbox : espace Sandbox du dashboard, onglet Webhooks → URL et secret Sandbox (secret distinct du Live).
- Une seule URL par application. Il n'existe pas d'API pour créer ou modifier les webhooks.

### 7.2 Requête reçue

`POST` sur votre URL, `Content-Type: application/json`, avec les en-têtes :

| En-tête | Contenu |
|---|---|
| `X-GeniusPay-Signature` | `t=<timestamp>,v1=<signature hexadécimale>` |
| `X-GeniusPay-Timestamp` | Timestamp Unix (secondes), égal à `t` |
| `X-GeniusPay-Event` | Type d'événement, par exemple `transaction.completed` |
| `X-GeniusPay-Delivery` | Identifiant unique de la notification (identique lors des renvois) → déduplication |
| `X-GeniusPay-API-Version` | `v2` (Live) |
| `X-GeniusPay-Trace-ID` | Identifiant de suivi, à donner au support |

Signature : `v1 = hex( HMAC-SHA256( secret, "<t>.<corps brut>" ) )`.

Les en-têtes `X-Webhook-Signature`, `X-Webhook-Timestamp` ou `X-Gateway-Signature` appartiennent à l'ancienne API : ne les utilisez pas.

### 7.3 Corps (Live)

```json
{
  "event_id": "1c2d3e4f-5a6b-4c7d-8e9f-0a1b2c3d4e5f",
  "event_type": "transaction.completed",
  "transaction_ref": "CMD-2026-0001",
  "provider": "wave",
  "provider_reference": "cos-1a2b3c",
  "new_status": "completed",
  "amount": 5000,
  "currency": "XOF",
  "merchant_id": "6c5b4a39-2817-4f6e-9d8c-7b6a5f4e3d2c",
  "app_id": 311,
  "app_uuid": "0f9e8d7c-6b5a-4c3d-2e1f-0a9b8c7d6e5f",
  "ledger_entry_id": 918273,
  "trace_id": "9f8e7d6c-5b4a-4392-8170-6f5e4d3c2b1a",
  "occurred_at": "2026-12-05T14:31:12Z"
}
```

Événements Live : `transaction.completed`, `transaction.failed`, `transaction.cancelled`, `transaction.pending`, `transaction.processing` (`event_type` = `transaction.` + `new_status`). `transaction_ref` est votre `reference`.

### 7.4 Renvois

- Réponse `2xx` = livré.
- Réponse `5xx`, timeout (30 s) ou erreur réseau = nouvel essai : 5 tentatives au total, espacées d'environ 20 s, 40 s, 80 s puis 160 s.
- Réponse `3xx` ou `4xx` = **échec définitif, pas de renvoi**.
- Le marchand peut renvoyer une notification depuis l'historique des webhooks du dashboard ; le renvoi garde le même `X-GeniusPay-Delivery` avec une nouvelle signature et un nouveau timestamp.
- Les notifications peuvent arriver plusieurs fois ou dans le désordre.

### 7.5 Algorithme de traitement (à implémenter tel quel)

1. Lire le **corps brut** (octets) sans le parser.
2. Lire `X-GeniusPay-Signature`, en extraire `t` et `v1` (découper sur `,` puis sur le premier `=`).
3. Refuser (401) si `t` ou `v1` manque, si `t` diffère de `X-GeniusPay-Timestamp`, ou si `|maintenant − t| > 300 s` (anti-rejeu).
4. Calculer `HMAC-SHA256(secret, t + "." + corps brut)` en hexadécimal et comparer à `v1` en temps constant ; refuser (401) si différent.
5. Si `X-GeniusPay-Delivery` a déjà été traité avec succès, répondre `200` sans rien refaire.
6. Parser le JSON. Extraire la référence : `transaction_ref` (Live) ou `data.external_reference` (Sandbox).
7. Retrouver la commande ; si elle est inconnue, journaliser et répondre `200`.
8. **Confirmer** l'état avec `GET /v2/payments/{reference}` (source de vérité, indépendante du format Live/Sandbox). Vérifier `amount` et `currency`.
9. Appliquer la transition de façon idempotente (ne jamais repasser une commande `paid` en `pending` ; ignorer les statuts non finaux s'ils arrivent après un statut final).
10. Enregistrer `X-GeniusPay-Delivery` comme traité, puis répondre `200`. En cas d'exception aux étapes 6 à 9, répondre `500` pour obtenir un renvoi.

Le traitement doit rester rapide (largement sous 30 s). Si votre logique métier est lente, déposez une tâche en file après l'étape 5 et répondez `200`.

### 7.6 Différences en Sandbox

Les webhooks Sandbox portent les mêmes en-têtes `X-GeniusPay-*` et la même signature, mais :

- ils sont signés avec le **secret Sandbox** (pas le `whsec_` Live) ;
- le corps a un autre format :

```json
{
  "event": "payment.success",
  "environment": "sandbox",
  "timestamp": "2026-12-05T14:31:12+00:00",
  "data": {
    "reference": "<référence Sandbox, égale au transaction_id renvoyé à la création>",
    "external_reference": "CMD-2026-0001",
    "amount": 5000,
    "currency": "XOF",
    "status": "completed",
    "mode": "checkout",
    "gateway": "wave",
    "customer": { "name": null, "email": "client@exemple.ci", "phone": null },
    "metadata": { "…": "…" },
    "created_at": "…",
    "completed_at": "…"
  }
}
```

- événements Sandbox : `payment.success`, `payment.failed`, `payment.pending`, `payment.refunded`, `payment.fraud_detected`, `payment.otp_required`, `payment.3ds_challenge`, `payment.disputed`, `payment.chargeback`, `payout.success`, `payout.failed`, `payout.pending` ;
- ils contiennent aussi des en-têtes `X-Webhook-*` hérités : ignorez-les.

L'étape 8 (consultation par l'API) rend votre traitement identique dans les deux environnements.

### 7.7 Code de vérification

#### Node.js (Express)

```js
import express from 'express';
import { createHmac, timingSafeEqual } from 'node:crypto';
import { geniuspay } from './geniuspay.js';

const TOLERANCE_SECONDS = 300;

export function verifyGeniusPaySignature(rawBody, signatureHeader, timestampHeader, secret, now = Date.now()) {
  if (!signatureHeader || !timestampHeader || !secret) return false;
  const parts = Object.fromEntries(
    signatureHeader.split(',').map((kv) => {
      const i = kv.indexOf('=');
      return i < 0 ? ['', ''] : [kv.slice(0, i).trim(), kv.slice(i + 1).trim()];
    }),
  );
  const { t, v1 } = parts;
  if (!t || !v1 || t !== String(timestampHeader).trim()) return false;
  const ts = Number(t);
  if (!Number.isInteger(ts) || Math.abs(Math.floor(now / 1000) - ts) > TOLERANCE_SECONDS) return false;
  const expected = createHmac('sha256', secret).update(`${t}.`).update(rawBody).digest('hex');
  const a = Buffer.from(expected, 'utf8');
  const b = Buffer.from(v1, 'utf8');
  return a.length === b.length && timingSafeEqual(a, b);
}

const app = express();

// express.raw AVANT tout express.json() sur cette route : on a besoin des octets exacts.
app.post('/webhooks/geniuspay', express.raw({ type: '*/*' }), async (req, res) => {
  const ok = verifyGeniusPaySignature(
    req.body,
    req.get('X-GeniusPay-Signature'),
    req.get('X-GeniusPay-Timestamp'),
    process.env.GENIUSPAY_WEBHOOK_SECRET,
  );
  if (!ok) return res.status(401).send('invalid signature');

  const deliveryId = req.get('X-GeniusPay-Delivery') ?? '';
  try {
    if (deliveryId && (await db.webhookDeliveries.exists(deliveryId))) return res.status(200).send('duplicate');

    const event = JSON.parse(req.body.toString('utf8'));
    const reference = event.transaction_ref ?? event.data?.external_reference;
    const order = reference ? await db.orders.findByReference(reference) : null;
    if (order) {
      const payment = await geniuspay('GET', `/payments/${encodeURIComponent(reference)}`);
      await applyPaymentStatus(order, payment); // idempotent, contrôle amount/currency
    }
    if (deliveryId) await db.webhookDeliveries.insert(deliveryId);
    return res.status(200).send('ok');
  } catch (err) {
    console.error('geniuspay webhook', err);
    return res.status(500).send('retry');
  }
});
```

#### PHP (Laravel)

```php
<?php
// routes/api.php : Route::post('/webhooks/geniuspay', [GeniusPayWebhookController::class, 'handle']);
// Exclure la route du middleware CSRF si elle est dans routes/web.php.
namespace App\Http\Controllers;

use App\Models\Order;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Facades\Http;
use Illuminate\Support\Facades\Log;

class GeniusPayWebhookController extends Controller
{
    public static function verify(string $rawBody, ?string $signature, ?string $timestamp, string $secret, ?int $now = null): bool
    {
        if (! $signature || ! $timestamp || $secret === '') {
            return false;
        }
        $parts = [];
        foreach (explode(',', $signature) as $kv) {
            $i = strpos($kv, '=');
            if ($i !== false) {
                $parts[trim(substr($kv, 0, $i))] = trim(substr($kv, $i + 1));
            }
        }
        $t = $parts['t'] ?? '';
        $v1 = $parts['v1'] ?? '';
        if ($t === '' || $v1 === '' || $t !== trim($timestamp) || ! ctype_digit($t)) {
            return false;
        }
        if (abs(($now ?? time()) - (int) $t) > 300) {
            return false;
        }

        return hash_equals(hash_hmac('sha256', $t.'.'.$rawBody, $secret), $v1);
    }

    public function handle(Request $request)
    {
        $raw = $request->getContent(); // corps brut
        if (! self::verify($raw, $request->header('X-GeniusPay-Signature'), $request->header('X-GeniusPay-Timestamp'),
            (string) config('services.geniuspay.webhook_secret'))) {
            return response('invalid signature', 401);
        }

        $deliveryId = (string) $request->header('X-GeniusPay-Delivery', '');
        if ($deliveryId !== '' && Cache::has("geniuspay:delivery:{$deliveryId}")) {
            return response('duplicate', 200);
        }

        try {
            $event = json_decode($raw, true, 512, JSON_THROW_ON_ERROR);
            $reference = $event['transaction_ref'] ?? ($event['data']['external_reference'] ?? null);
            $order = $reference ? Order::where('reference', $reference)->first() : null;
            if ($order) {
                $payment = Http::withToken(config('services.geniuspay.secret_key'))
                    ->acceptJson()->timeout(30)
                    ->get(config('services.geniuspay.base_url').'/payments/'.rawurlencode($reference))
                    ->throw()->json();
                $order->applyGeniusPayStatus($payment); // idempotent, contrôle amount/currency
            }
            if ($deliveryId !== '') {
                Cache::put("geniuspay:delivery:{$deliveryId}", true, now()->addDays(7));
            }

            return response('ok', 200);
        } catch (\Throwable $e) {
            Log::error('geniuspay webhook', ['error' => $e->getMessage()]);

            return response('retry', 500);
        }
    }
}
```

`config/services.php` :

```php
'geniuspay' => [
    'base_url' => env('GENIUSPAY_API_BASE', 'https://api.geniuspay.ci/v2'),
    'secret_key' => env('GENIUSPAY_SECRET_KEY'),
    'webhook_secret' => env('GENIUSPAY_WEBHOOK_SECRET'),
],
```

#### Python (FastAPI ; même logique pour Flask ou Django avec `request.body`)

```python
import hashlib
import hmac
import os
import time

import httpx
from fastapi import APIRouter, Request, Response

router = APIRouter()
API_BASE = os.environ.get("GENIUSPAY_API_BASE", "https://api.geniuspay.ci/v2")


def verify_geniuspay_signature(raw_body: bytes, signature: str | None, timestamp: str | None,
                               secret: str, now: float | None = None) -> bool:
    if not signature or not timestamp or not secret:
        return False
    parts = dict(kv.strip().split("=", 1) for kv in signature.split(",") if "=" in kv)
    t, v1 = parts.get("t", ""), parts.get("v1", "")
    if not t or not v1 or t != timestamp.strip() or not t.isdigit():
        return False
    if abs((now or time.time()) - int(t)) > 300:
        return False
    expected = hmac.new(secret.encode(), f"{t}.".encode() + raw_body, hashlib.sha256).hexdigest()
    return hmac.compare_digest(expected, v1)


@router.post("/webhooks/geniuspay")
async def geniuspay_webhook(request: Request) -> Response:
    raw = await request.body()
    if not verify_geniuspay_signature(raw, request.headers.get("x-geniuspay-signature"),
                                      request.headers.get("x-geniuspay-timestamp"),
                                      os.environ["GENIUSPAY_WEBHOOK_SECRET"]):
        return Response("invalid signature", status_code=401)

    delivery_id = request.headers.get("x-geniuspay-delivery", "")
    if delivery_id and await deliveries.exists(delivery_id):
        return Response("duplicate", status_code=200)
    try:
        event = await request.json()
        reference = event.get("transaction_ref") or (event.get("data") or {}).get("external_reference")
        order = await orders.find_by_reference(reference) if reference else None
        if order:
            async with httpx.AsyncClient(timeout=30) as client:
                r = await client.get(f"{API_BASE}/payments/{reference}",
                                     headers={"Authorization": f"Bearer {os.environ['GENIUSPAY_SECRET_KEY']}"})
                r.raise_for_status()
            await apply_payment_status(order, r.json())  # idempotent, contrôle amount/currency
        if delivery_id:
            await deliveries.insert(delivery_id)
        return Response("ok", status_code=200)
    except Exception:
        return Response("retry", status_code=500)
```

#### Go (net/http)

```go
package geniuspay

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"io"
	"net/http"
	"os"
	"strconv"
	"strings"
	"time"
)

const tolerance = 300 * time.Second

func VerifySignature(rawBody []byte, signature, timestamp, secret string, now time.Time) bool {
	if signature == "" || timestamp == "" || secret == "" {
		return false
	}
	var t, v1 string
	for _, kv := range strings.Split(signature, ",") {
		k, v, ok := strings.Cut(strings.TrimSpace(kv), "=")
		if !ok {
			continue
		}
		switch k {
		case "t":
			t = v
		case "v1":
			v1 = v
		}
	}
	if t == "" || v1 == "" || t != strings.TrimSpace(timestamp) {
		return false
	}
	ts, err := strconv.ParseInt(t, 10, 64)
	if err != nil {
		return false
	}
	if d := now.Sub(time.Unix(ts, 0)); d > tolerance || d < -tolerance {
		return false
	}
	mac := hmac.New(sha256.New, []byte(secret))
	mac.Write([]byte(t + "."))
	mac.Write(rawBody)
	expected := hex.EncodeToString(mac.Sum(nil))
	return hmac.Equal([]byte(expected), []byte(v1))
}

func WebhookHandler(w http.ResponseWriter, r *http.Request) {
	raw, err := io.ReadAll(io.LimitReader(r.Body, 1<<20))
	if err != nil {
		http.Error(w, "read error", http.StatusInternalServerError)
		return
	}
	if !VerifySignature(raw, r.Header.Get("X-GeniusPay-Signature"), r.Header.Get("X-GeniusPay-Timestamp"),
		os.Getenv("GENIUSPAY_WEBHOOK_SECRET"), time.Now()) {
		http.Error(w, "invalid signature", http.StatusUnauthorized)
		return
	}
	deliveryID := r.Header.Get("X-GeniusPay-Delivery")
	// 1. si deliveryID déjà traité : répondre 200.
	// 2. json.Unmarshal(raw, &event) ; reference := event.TransactionRef, sinon event.Data.ExternalReference.
	// 3. GET {GENIUSPAY_API_BASE}/payments/{reference} avec Authorization: Bearer GENIUSPAY_SECRET_KEY.
	// 4. appliquer le statut de façon idempotente ; en cas d'erreur, répondre 500.
	// 5. enregistrer deliveryID, puis répondre 200.
	_ = deliveryID
	w.WriteHeader(http.StatusOK)
}
```

### 7.8 Test de la vérification

Vecteur de test à placer dans vos tests unitaires (calculé avec l'algorithme ci-dessus) :

- secret : `whsec_test_secret`
- timestamp `t` : `1764943200`
- corps brut : `{"event_type":"transaction.completed","transaction_ref":"CMD-1","new_status":"completed","amount":5000,"currency":"XOF"}`
- en-tête `X-GeniusPay-Signature` attendu : `t=1764943200,v1=b95bdc61fef3f3f415ae15674f452968613af5f794b51baa556c84bd7ba7ba7e`
- vérifiez aussi qu'un octet modifié dans le corps, un autre secret ou un `t` décalé de plus de 300 s fait échouer la vérification (passez `now` explicitement, par exemple `1764943200`).

Recalcul en ligne de commande :

```bash
printf '%s' '1764943200.{"event_type":"transaction.completed","transaction_ref":"CMD-1","new_status":"completed","amount":5000,"currency":"XOF"}' \
  | openssl dgst -sha256 -hmac 'whsec_test_secret'
```

---

## 8. Payouts (envoyer de l'argent), si le projet en a besoin

- Authentification : **uniquement** `Authorization: Bearer pk_payout_…`. Les clés `pk_live_`, `pk_test_`, `sk_…` et Sandbox sont refusées (401). Pas de Sandbox pour les payouts : testez en Live sur de petits montants.
- Le wallet payout doit être approvisionné (dashboard, ou paiements créés avec `purpose: "payout"`).

`POST /v2/payouts` → `201`

```bash
curl -X POST https://api.geniuspay.ci/v2/payouts \
  -H "Authorization: Bearer $GENIUSPAY_PAYOUT_KEY" \
  -H "Content-Type: application/json" \
  -H "Idempotency-Key: 2f1e0d9c-8b7a-4c6d-9e5f-4a3b2c1d0e9f" \
  -d '{
    "reference": "PAY-FOURN-0042",
    "amount": 25000,
    "currency": "XOF",
    "beneficiary": {
      "type": "mobile_money",
      "country_code": "CI",
      "phone_number": "+2250700000000",
      "operator": "orange_money",
      "name": "Awa Koné"
    },
    "metadata": { "invoice": "F-2026-118" }
  }'
```

| Champ | Requis | Description |
|---|---|---|
| `reference` | oui | Votre référence unique. |
| `amount` | oui | Entier > 0, maximum 500 000 000. |
| `currency` | oui | ISO 4217. |
| `beneficiary.type` | oui | `mobile_money`, `bank_account` ou `djamo`. |
| `beneficiary.country_code` | oui | ISO 3166, 2 lettres. |
| `beneficiary.phone_number` | selon le type | Format international (mobile money, djamo). `phone_number` ou `account_number` est obligatoire. |
| `beneficiary.operator`, `beneficiary.name` | non | Opérateur et nom du bénéficiaire. |
| `beneficiary.bank_code`, `beneficiary.account_number` | selon le type | Pour `bank_account`. |
| `idempotency_key` (ou en-tête `Idempotency-Key`) | recommandé | Évite un double envoi après une coupure réseau. |
| `metadata` | non | 4 Ko maximum. |

Réponse : `id`, `reference`, `status`, `psp`, `rail`, `amount`, `fee`, `total_debit`, `currency`, `beneficiary`, `provider_reference`, `failure_reason`, `created_at`, `updated_at`, `completed_at`.

Autres routes : `GET /v2/payouts/{id}`, `GET /v2/payouts`, `POST /v2/payouts/{id}/reverse` (`{"reason": "…"}`, seulement un payout `succeeded`, dans les 72 h), `GET /v2/payouts/wallet/balance`, `GET /v2/payouts/rails`.

Statuts : `pending`, `processing`, `succeeded` (final), `failed` (final, montant recrédité, motif dans `failure_reason`), `cancelled` (final), `reversed` (final).

Suivez chaque payout avec `GET /v2/payouts/{id}` jusqu'à un statut final.

Erreurs spécifiques : `402` solde insuffisant ; `403` `PAYOUT_BLOCKED` ; `423` `PAYOUT_HELD_FOR_REVIEW` (retenu pour vérification, rien n'est débité) ; `409` doublon, wallet non configuré ou statut incompatible ; `422` liquidité insuffisante sur le rail ; `429` plafond dépassé ; `503` aucun rail disponible ou contrôle de sécurité indisponible.

---

## 9. Tester en Sandbox

- Clé `sk_sandbox_…`, même URL. Aucun opérateur réel n'est appelé.
- Sans scénario, la page de checkout Sandbox laisse choisir le résultat.
- Pour forcer le résultat à la création, ajoutez `metadata.sandbox_scenario` : `success`, `failure`, `pending`, `fraud_detected`, `3ds` (étape 3-D Secure puis succès) ou `otp` (étape OTP puis succès).
- L'annulation (`POST /v2/payments/{id}/cancel`) n'est pas simulée (422).
- Webhooks Sandbox : voir 7.6 (secret et format propres à la Sandbox).

---

## 10. Codes HTTP et erreurs

Corps d'erreur : `{"error": "message lisible"}` (les payouts peuvent ajouter `code` et d'autres champs). Basez votre logique sur le code HTTP.

| Code | Sens | Réessayer ? |
|---|---|---|
| 200 / 201 | Succès / créé | — |
| 400 | Requête invalide | non, corriger |
| 401 | Clé absente, invalide, clé publique seule, mauvaise clé pour les payouts | non |
| 402 | Solde payout insuffisant | non |
| 403 | Compte inactif, API désactivée, Live non ouvert, route non disponible en Sandbox, payout bloqué | non |
| 404 | Ressource introuvable pour votre compte | non |
| 409 | Conflit (idempotence, statut) | non |
| 422 | Refus métier | non |
| 423 | Payout retenu pour vérification | non (attendre GeniusPay) |
| 429 | Limite de débit | oui, après un délai, même clé d'idempotence |
| 500 / 502 / 503 / réseau | Erreur temporaire | oui, backoff exponentiel, même clé d'idempotence |

Messages d'authentification exacts : `API key is required. Provide it via Authorization: Bearer <key> or X-API-Key header.`, `The provided API key is invalid.`, `Merchant account is not active.`, `API access is disabled for this account.`, `Live mode is not available for this account.`, `A secret API key is required. Send Authorization: Bearer <secret key>, or X-API-Key with X-API-Secret.`, `Sandbox keys cannot be used on the live API…`, `This endpoint is not available with sandbox keys…`.

---

## 11. Liste de vérification avant la mise en production

- [ ] Aucune clé (`sk_…`, `pk_payout_…`, secret de webhook) dans le code client, le dépôt Git ou les logs ; tout est en variables d'environnement.
- [ ] Les appels GeniusPay partent uniquement du serveur, vers `https://api.geniuspay.ci/v2/...`.
- [ ] Chaque création de paiement envoie une `idempotency_key` unique, stockée avant l'appel et réutilisée en cas de nouvel essai.
- [ ] Les montants sont des entiers dans la plus petite unité de la devise.
- [ ] La commande n'est marquée payée que sur `completed`, confirmé par `GET /v2/payments/{reference}`, avec contrôle du montant et de la devise.
- [ ] La page de retour ne valide rien.
- [ ] La route webhook lit le corps brut, vérifie la signature en temps constant, rejette les timestamps de plus de 5 minutes et déduplique sur `X-GeniusPay-Delivery`.
- [ ] La route webhook répond `401` uniquement sur signature invalide, `200` quand c'est traité (ou déjà traité), `500` sur erreur interne.
- [ ] Les tests couvrent signature valide, invalide, corps modifié, timestamp expiré et doublon.
- [ ] `success_url` / `cancel_url` sont publiques (HTTPS) et contiennent votre référence.
- [ ] En production : clé `sk_live_…`, secret `whsec_…` Live, URL de webhook Live HTTPS configurée dans l'application de production du dashboard.
- [ ] `GET /v2/account` renvoie `app.environment = live` avec la configuration de production.
- [ ] Un premier paiement réel de petit montant a été encaissé et son webhook reçu et vérifié.

## 12. À dire au développeur en fin d'intégration

1. Créer l'application dans le dashboard (dash.geniuspay.ci) et copier les clés dans les variables d'environnement.
2. Configurer l'URL de webhook Sandbox (espace Sandbox, Webhooks) et copier son secret dans `GENIUSPAY_WEBHOOK_SECRET`.
3. Tester un paiement Sandbox de bout en bout (scénarios `success` et `failure`).
4. Pour la production : valider le KYC, demander le passage en Live, remplacer la clé par `sk_live_…`, configurer l'URL de webhook Live et son secret `whsec_…`, faire un paiement réel de petit montant.
