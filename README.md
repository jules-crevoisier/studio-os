# Studio OS

Plateforme pour faire tourner un studio de design de bout en bout : clients, process automatisés, quiz, moodboards, propositions, contrats, factures, livraison et agents IA. Web d'abord, puis application PC (Tauri).

Cadrage complet (inventaire, améliorations, stack, feuille de route) : voir le doc du projet.

## Structure

| Dossier | Rôle |
| --- | --- |
| `crates/core` | Logique métier partagée (moteur de process, templates). Sans réseau ni base : réutilisable dans l'app desktop. |
| `crates/api` | API HTTP Rust (Axum + SQLx + PostgreSQL), migrations dans `crates/api/migrations`. |
| `apps/web` | Front React + TypeScript (Vite). |
| `apps/desktop` | App PC Tauri 2 : fenêtre native sur une instance Studio OS (voir plus bas). |

## Lancer en local

```bash
docker compose up -d db          # PostgreSQL 16 sur localhost:5432
cargo run -p studio-api          # API sur http://localhost:8080 (migrations auto)
cd apps/web && npm install && npm run dev   # front sur http://localhost:5173
```

Connexion : sans mot de passe, par code à 6 chiffres envoyé par e-mail (membres du studio et clients). En dev, le code s'affiche dans les logs de l'API ; lancez l'API avec `INSECURE_COOKIES=1` pour que le cookie de session passe en HTTP local.

Espace client : `http://localhost:5173/r/<identifiant-du-studio>` (ex. `/r/demo`). Le client se connecte avec son e-mail et un code, voit ses phases, valide ou commente les étapes, signe ses contrats, règle ses factures et écrit au studio. Côté studio, « Voir comme le client » affiche la même page, encadrée de rouge, sans pouvoir agir.

Moodboards : « Générer depuis le quiz » (page Boards ou onglet Boards d'un client) crée trois directions à partir du profil de marque, avec des photos libres de droits trouvées sur Openverse. En anonyme, Openverse limite les rafales ; avec `OPENVERSE_TOKEN` (jeton client gratuit), les quotas sont plus larges.

Brand Hub : onglet Brand Hub de la fiche client. Le premier jet reprend la direction choisie sur le moodboard, le profil du quiz et les images aimées. Une fois publié, il apparaît dans l'espace client et sur `/b/<lien>` (mot de passe facultatif), avec variables CSS, palette JSON et une fiche Markdown pour les IA.

Tâches et agenda : `/taches` regroupe les tâches du studio (liste ou colonnes, sous-tâches, échéances, assignation) et les étapes de process à faire côté studio. `/agenda` affiche semaine, mois et timeline des projets ; les échéances de tâches, de factures et de projets s'y ajoutent seules. « Lien iCal » donne un flux à ajouter dans Google Agenda, Apple Calendrier ou Outlook. Le prochain rendez-vous d'un client apparaît dans son espace.

Finance : `/finance` montre l'encaissé de l'année comparé à l'an dernier, l'histogramme mensuel, les factures ouvertes par ancienneté (relance et encaissement depuis la ligne, paiements partiels) et le détail par client. `/finance/abonnements` suit les dépenses récurrentes du studio, `/finance/relances` active les relances automatiques (J-3, jour J, J+3 puis chaque semaine) et leurs textes. Les liens envoyés par e-mail utilisent `APP_URL`.

Documents et bibliothèque : `/documents` et l'onglet Documents d'un client gèrent des pages rédigées (Markdown), des liens (Figma intégré) ou des fichiers (PDF affiché). Chaque publication crée une version (V1, V2…) que le client valide ou commente depuis son espace. `/bibliotheque` et l'onglet Bibliothèque rangent les fichiers en dossiers ; un fichier client n'est visible dans son espace qu'une fois partagé, et le client peut déposer ses propres fichiers. Les fichiers sont stockés dans `FILES_DIR` (défaut `./data/files`), 50 Mo au plus.

PDF : contrats et factures sont générés par le serveur (Rust, sans dépendance externe, polices standard Helvetica) : `GET /api/studios/{s}/invoices/{id}/pdf`, `GET /api/studios/{s}/contracts/{id}/pdf`, et côté client `GET /api/public/invoices/{token}/pdf`, `GET /api/public/contracts/{token}/pdf`. La facture reprend les mentions légales (TVA non applicable art. 293 B si TVA à 0, pénalités de retard, indemnité de 40 €), les acomptes déjà réglés et le reste à payer ; le contrat signé porte les noms, dates et heures (heure de Paris) des deux signatures.

Paiement par carte (Stripe) : dans Réglages, le studio colle sa clé secrète Stripe (vérifiée auprès de Stripe) et le secret de signature de son webhook, à créer dans Stripe sur l'adresse affichée (`/api/webhooks/stripe/{studio}`, événements `checkout.session.completed` et `checkout.session.async_payment_succeeded`). Le client voit alors « Payer par carte » sur sa facture : une session Stripe Checkout est créée pour le reste dû, et le webhook signé enregistre l'encaissement (une seule fois par session), solde la facture, termine l'étape du projet et prévient dans la discussion. `STRIPE_API_URL` permet de pointer vers un faux serveur en test.

Artefacts : `/artefacts` et l'onglet Artefacts d'un client rangent des prototypes (page `.html` ou archive `.zip` avec `index.html`, 200 Mo décompressés au plus) et des liens (Figma intégré). Le contenu est servi sous `/api/a/{id}/{jeton}/…` avec une CSP `sandbox` : il tourne dans une origine opaque, sans accès aux cookies de l'app. L'adresse à jeton sert aussi de lien de partage et peut être renouvelée. Remplacer le contenu garde l'adresse ; un artefact client n'est visible dans son espace qu'une fois partagé.

Canvas : `/canvas` et l'onglet Canvas d'un client offrent une surface libre (post-it, textes, cadres, images de la bibliothèque, pages web et artefacts dans des cadres isolés, flèches entre éléments), avec déplacement, zoom et redimensionnement. Les images d'un board s'importent en grille. L'enregistrement est automatique et versionné (une modification faite ailleurs entre-temps est signalée au lieu d'être écrasée). Un canvas partagé est visible dans l'espace du client, qui peut y épingler des commentaires ; chaque commentaire arrive aussi dans la discussion.

Variables : `DATABASE_URL` (défaut `postgres://studio:studio@localhost:5432/studio`), `BIND` (défaut `0.0.0.0:8080`), `RUST_LOG`, `OPENVERSE_TOKEN` (facultatif), `APP_URL` (défaut `http://localhost:5173`), `FILES_DIR` (défaut `./data/files`), `STRIPE_API_URL` (défaut `https://api.stripe.com`).

## App PC (Windows, macOS, Linux)

`apps/desktop` est une app Tauri 2 qui ouvre votre instance Studio OS dans une
fenêtre native. Au premier lancement, elle demande l'adresse du serveur
(https obligatoire, http seulement en local), la garde sur le PC, puis charge
l'application web : connexion par code, données et espace client restent ceux
du serveur. Le site chargé n'a accès à aucune commande native ; les liens vers
d'autres sites s'ouvrent dans le navigateur. Menu « Studio OS » :
changer de serveur (Ctrl+Maj+K), recharger, ouvrir dans le navigateur.

- Installeur Windows : onglet Actions du dépôt, workflow « App PC », bouton
  « Run workflow ». Les fichiers `.exe` (NSIS) et `.msi` sont dans l'artefact
  `studio-os-windows` à la fin du run. Un tag `desktop-v0.1.0` le lance aussi.
- En local : `cd apps/desktop/src-tauri && npx @tauri-apps/cli@2 build`
  (sous Linux, il faut `libwebkit2gtk-4.1-dev`).
- Les installeurs ne sont pas signés : Windows SmartScreen affiche un
  avertissement au premier lancement (« Informations complémentaires » puis
  « Exécuter quand même ») tant qu'aucun certificat de signature n'est ajouté.

## Tests

```bash
cargo test
cd apps/web && npm run build
```

## Moteur de process

Un template = des étapes (Découverte, Stratégie, Design, Livraison) contenant des steps. Chaque step a un type (questionnaire, proposition, contrat, facture, moodboard, review...), un public (client ou studio) et un déclencheur :

- `after` : prêt dès que les steps listés sont terminés ;
- `delay` : prêt N jours après (relances, suivis) — une tâche de fond vérifie chaque minute ;
- `manual` : débloqué à la main.

Le template est copié dans le projet au lancement, donc modifier un template ne casse pas les projets en cours.

Édition : deux modèles sont fournis (Identité de marque, Site web), en lecture seule. Depuis `/process`, le studio les duplique ou part de zéro, puis renomme et réordonne les phases, ajoute des étapes client ou des tâches, choisit leur type, le questionnaire lié et leur déclencheur (après d'autres étapes, N jours après, ou à la main). Le serveur refuse un process incohérent (cycle, phase en double, délai de plus d'un an…). Un process peut être choisi par défaut pour les nouveaux projets.
