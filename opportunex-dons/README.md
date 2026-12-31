# Service de dons Opportunex (historique, retiré)

> **Retiré.** Les paiements GeniusPay appartiennent au seul portail
> https://monthenetwork.com. Ne déployez pas ce service pour de nouveaux dons. Il reste ici
> pour rapprocher un ancien historique (`OPX_SERVICE_HISTORIQUE=oui`). Ne supprimez ni sa
> base ni son `.env`. / Retired: kept only to reconcile past history.

Seul GeniusPay est utilisé (API V2, page de paiement hébergée : Mobile Money et carte).
La clé secrète reste sur ce serveur ; l'application n'en reçoit aucune.

1. Copier `.env.example` en `.env` sur le serveur et le remplir.
2. Lancer `opportunex-dons` derrière un mandataire HTTPS qui limite le débit de `/v1/dons`.
3. Dans le tableau de bord GeniusPay, déclarer le webhook `https://VOTRE-DOMAINE/v1/avis/geniuspay`.
4. Dans le `.env` de l'application, mettre `OPX_DONS_URL` et la clé publique affichée au démarrage.
5. Essayer en Sandbox (réussite et échec) avant toute clé de production.

Non vérifié à ce jour : aucun appel réel à GeniusPay, aucun webhook reçu de GeniusPay.
