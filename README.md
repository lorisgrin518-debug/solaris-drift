# Solaris Drift (Rust + Bevy — Natif)

Jeu de survie et gestion de colonie 3D natif (Vulkan / DirectX 12 / Metal) sur la planète désertique cristalline **Khepri-IV**, construit en **Rust + Bevy 0.15** avec shaders WGSL personnalisés.

## Fonctionnalités (V3)
- **Menu Principal & Pause (`Échap`)** : caméra cinématique orbitale sur le désert au lancement.
- **Contrôle direct de l'équipage** : 4 survivants sélectionnables (fiches à gauche ou en 3D avec anneau cyan), ordres contextuels au clic droit (déplacement, récolte, assaut de nid, activation de monolithe) et marqueur visuel animé au sol.
- **Bâtiments dynamiques multi-pièces** : 14 bâtiments constructibles avec aperçu fantôme 3D, dégâts localisés, inclinaison structurelle, éjection de débris physiques, perte d'efficacité, effondrement en ruines et auto-réparation.
- **Artisanat, Cuisine, Médecine & Équipement** : bouton **Atelier** pour cuisiner des repas chauds, fabriquer des kits médicaux, forger des **Fusils à plasma** et des **Armures composites**, soigner les colons blessés ou utiliser l'Infirmerie.
- **Combat & Bestiaire 3D** : tirs laser/plasma et étincelles visibles, 3 nids cristallins pilotés par la **Résonance**, 6 espèces hostiles multi-pièces et troupeaux pacifiques **apprivoisables** (Dromacristaux, Fennecs solaires, Carapaces-prismes).
- **Événements dynamiques & Dilemmes** : pluie de météorites, capsule orbitale, surcharge solaire et migrations avec choix aux conséquences réelles.
- **Rendu natif** : shaders WGSL personnalisés (eau d'oasis avec caustiques/Fresnel, ciel désertique avec disque solaire), brouillard volumétrique, SSAO, Bloom HDR et normal map de dunes.

## Installer / Mettre à jour et lancer (Windows / macOS / Linux)
Prérequis : [Rust (rustup)](https://rustup.rs/) et [Git](https://git-scm.com/)

```bash
git pull
cargo run --release
```

## Contrôles
- **ZQSD / WASD / Flèches** : déplacer la caméra
- **E / C** : pivoter la caméra · **Molette** : zoom
- **Clic gauche** : sélectionner (colon, bâtiment, ressource, nid, monolithe, animal) ou poser un bâtiment
- **Clic droit** : ordonner au colon sélectionné (déplacer, récolter, attaquer un nid, activer un monolithe) ou annuler la construction
- **Échap** : Menu Pause · **Espace** : pause rapide · **1 / 2 / 3** : vitesse (×1 / ×2 / ×4)
- **I** : simuler un impact dynamique sur un bâtiment · **K** : déclencher un assaut test
