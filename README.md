# Studio OS

Plateforme pour faire tourner un studio de design de bout en bout : clients, process automatisés, quiz, moodboards, propositions, contrats, factures, livraison et agents IA. Web d'abord, puis application PC (Tauri).

Cadrage complet (inventaire, améliorations, stack, feuille de route) : voir le doc du projet.

## Structure

| Dossier | Rôle |
| --- | --- |
| `crates/core` | Logique métier partagée (moteur de process, templates). Sans réseau ni base : réutilisable dans l'app desktop. |
| `crates/api` | API HTTP Rust (Axum + SQLx + PostgreSQL), migrations dans `crates/api/migrations`. |
| `apps/web` | Front React + TypeScript (Vite). |
| `apps/desktop` | À venir (phase 7) : coquille Tauri 2 autour de `apps/web`. |

## Lancer en local

```bash
docker compose up -d db          # PostgreSQL 16 sur localhost:5432
cargo run -p studio-api          # API sur http://localhost:8080 (migrations auto)
cd apps/web && npm install && npm run dev   # front sur http://localhost:5173
```

Connexion : sans mot de passe, par code à 6 chiffres envoyé par e-mail (membres du studio et clients). En dev, le code s'affiche dans les logs de l'API ; lancez l'API avec `INSECURE_COOKIES=1` pour que le cookie de session passe en HTTP local.

Espace client : `http://localhost:5173/r/<identifiant-du-studio>` (ex. `/r/demo`). Le client se connecte avec son e-mail et un code, voit ses phases, valide ou commente les étapes, signe ses contrats, règle ses factures et écrit au studio. Côté studio, « Voir comme le client » affiche la même page, encadrée de rouge, sans pouvoir agir.

Variables : `DATABASE_URL` (défaut `postgres://studio:studio@localhost:5432/studio`), `BIND` (défaut `0.0.0.0:8080`), `RUST_LOG`.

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
