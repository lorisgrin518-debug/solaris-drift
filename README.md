# Solaris Drift (Rust + Bevy — Natif)

Jeu de survie et gestion de colonie 3D natif (Vulkan / DirectX 12 / Metal) sur la planète désertique cristalline **Khepri-IV**.

## Piliers de jeu
- **Bâtiments dynamiques multi-pièces** : dégâts localisés, inclinaison structurelle, éjection de débris physiques, perte d'efficacité, effondrement en ruines et auto-réparation.
- **Écosystème réactif (Résonance)** : 3 nids cristallins réels sur la carte, faune hostile diversifiée (Trotteurs, Cracheurs, Fouisseurs, Guêpes solaires, Broyeurs, Golems piézo) et troupeaux pacifiques (Dromacristaux, Fennecs solaires, Carapaces-prismes).
- **Réseau électrique & Météo** : cycle jour/nuit, tempêtes de sable, éruptions solaires provoquant la surchauffe et les courts-circuits.
- **Arc des 3 Monolithes** : exploration et activation du relais orbital.

## Lancer le jeu en natif (Windows / macOS / Linux)
Prérequis : [Rust (rustup)](https://rustup.rs/)

```bash
cargo run --release
```

### Contrôles
- **ZQSD / WASD / Flèches** : déplacer la caméra
- **E / C** : pivoter la caméra · **Molette** : zoom
- **Clic gauche** : sélectionner un bâtiment ou poser un chantier
- **Espace** : pause · **1 / 2 / 3** : vitesse (×1 / ×2 / ×4)
- **I** : simuler un impact dynamique sur le bâtiment sélectionné
- **K** : déclencher un assaut de test depuis le nid le plus proche
