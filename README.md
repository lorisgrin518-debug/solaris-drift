# Solaris Drift (Rust + Bevy — Natif)

Jeu de survie et gestion de colonie 3D natif (Vulkan / DirectX 12 / Metal) sur la planète désertique cristalline **Khepri-IV**, construit en **Rust + Bevy 0.15** avec shaders WGSL personnalisés.

## Fonctionnalités (V3)
- **Menu Principal & Pause (`Échap`)** : caméra cinématique orbitale sur le désert au lancement.
- **Interface** : ressources et portraits en haut, construction par catégories en bas (Camp, Énergie, Vivres, Production, Défense), alertes à droite, activité affichée au-dessus de chaque colon.
- **Contrôle direct de l'équipage** : 4 survivants sélectionnables (portraits ou en 3D avec anneau cyan), ordres contextuels au clic droit (déplacement, récolte, chantier, réparation, travail dans un bâtiment, chasse, soins, sommeil, assaut de nid, activation de monolithe) et marqueur visuel animé au sol. Un colon qui a reçu un ordre fait ce travail puis attend le suivant.
- **Menu d'actions** : sélectionner un bâtiment, un animal, une plante, un nid ou un monolithe ouvre à côté la liste de ce qu'on peut y faire et le colon qui s'en charge. Contour bleu pour la sélection, blanc pour ce que la souris survole.
- **Rythme** : à vitesse ×1, une journée dure 10 minutes ; un bâtiment prend plus de temps s'il demande plus de matériaux ; les colons marchent au calme et courent en cas de danger.
- **Colons animés** : 8 personnages reconnaissables à leur portrait (tenue, peau, cheveux) qui marchent, courent, minent à la pioche, creusent, cueillent, cuisinent, boivent à la gourde, visent, se détendent au feu et dorment chacun dans leur lit, sur le dos, sur le côté ou recroquevillés. Un blessé boite tant que sa plaie n'est pas pansée. Une partie des gestes vient des captures de mouvement de la base CMU (mocap.cs.cmu.edu). Corps, tenues et animations de [Quaternius](https://quaternius.com) (CC0), sac et outils de [Mint](https://mint.gg/free-3d-models) (CC0), voir `assets/colons/LICENCE.txt`.
- **Animaux animés** : fennec solaire, Dromacristal et carapace-prisme, sculptés et animés par le code (`src/animals.rs`), qui broutent, trottent, fuient et tombent quand ils sont abattus ; collier rouge une fois apprivoisés.
- **Monstres animés** : les six créatures hostiles ont un vrai corps, se tournent vers leur cible, marchent, frappent et tombent ; le Cracheur projette de l'acide. Les colons valides lâchent leur travail pour défendre la base, les blessés graves s'enfuient, et les créatures se retournent contre ceux qui leur tirent dessus. Modèles libres d'OpenGameArt retouchés avec Blender, dont deux en CC-BY 3.0 : « Lizardman » de sunburn et « Fire/Ice/Stone Golem » d'umask007. Tous les crédits sont dans `assets/monstres/LICENCE.txt`.
- **Compétences, traits & priorités** : chaque colon a 7 compétences qui progressent avec la pratique, des goûts (ce qu'il aime, déteste ou ne sait pas faire), un talent et 2 traits ; le bouton **Équipage** règle ses priorités (soigner, construire, réparer, cuisiner, chasser, cultiver, extraire, étudier).
- **Emploi du temps** : une grille de 24 h par colon (travail, sommeil, détente, libre) à peindre dans **Équipage** ; la détente au coin détente ou près du feu remonte le moral.
- **Carte à code** : chaque nouvelle partie a son relief, son oasis, son épave et ses gisements ; le code affiché au menu et en pause permet de rejouer la même carte.
- **Plantes du désert** : gourde des sables (eau), buisson-braise (rations et moral), aloès de verre (kit médical), lys-écho (étouffe le bruit du camp).
- **Technologies** : au départ, seul le camp de base est constructible ; 14 technologies à étudier au Bureau de recherche (file de 5 sujets) débloquent les autres bâtiments. Les tourelles demandent l'armurerie, l'affinage du métal, le réseau électrique et d'avoir trouvé un processeur.
- **Production** : le four change la ferraille en alliage, l'établi électronique en tire composants et processeurs ; les quantités à garder se règlent dans Fabriquer. Un seul colon par poste. Les épaves cachent des processeurs.
- **Défense** : l'équipage part avec des couteaux et un seul pistolet ; lances, arcs, fusils à plasma, armures et kits se commandent dans Fabriquer et se font à l'Atelier. Clôtures et murs se posent en ligne (R pour tourner) et arrêtent les créatures au sol ; un tireur monte dans chaque tour de guet pendant une attaque.
- **Recherche** : les espèces portent un nom provisoire jusqu'à leur étude au **Bureau de recherche** (échantillon à cueillir, apprivoiser ou abattre), qui révèle leur nom et leur usage ; la Science gagnée paie 4 projets d'amélioration.
- **Champs, chasse & cuisine** : semez dans un **Champ** le cactus et les plantes étudiées, marquez un animal à chasser (menu ou clic droit), et variez les 4 plats : remanger la même chose réconforte moitié moins.
- **Bonheur & crises** : le moral suit des causes visibles (chambre privée, repas à table, loisirs, plats variés, travail aimé ou détesté, deuil...) dans l'onglet **Bonheur** ; trop bas trop longtemps, un colon craque à sa façon.
- **Expéditions & survivants** : le bouton **Expédition** envoie 1 à 3 colons hors de la carte (épave, canyon, oasis, ruines) ; répondre aux signaux de détresse agrandit l'équipage, jusqu'à 8 colons.
- **Sauvegarde automatique** : chaque jour de jeu, à chaque pause et à la fermeture (dossier `Parties enregistrées/Solaris Drift`, fichier `partie.json`) ; **Continuer** reprend la partie après avoir relancé le jeu.
- **Bâtiments dynamiques multi-pièces** : 19 bâtiments constructibles avec aperçu fantôme 3D, dégâts localisés, inclinaison structurelle, éjection de débris physiques, perte d'efficacité, effondrement en ruines et auto-réparation.
- **Survie** : la faim et la soif à zéro font perdre de la santé, le moral règle la vitesse de travail, et les colons épuisés vont dormir à l'abri.
- **Transport** : la récolte et la viande remplissent une caisse que le colon porte au dépôt le plus proche ; la réserve n'augmente qu'une fois la caisse posée. Un dépôt près des gisements raccourcit les trajets.
- **Énergie & stockage** : les batteries se chargent le jour et alimentent la base la nuit ; chaque dépôt augmente le stock maximal ; les ruines se déblaient contre 30 % des matériaux.
- **Fin de partie** : activez les 3 monolithes puis tenez 12 h de jeu jusqu'à l'arrivée des secours. La partie est perdue si tout l'équipage meurt.
- **Artisanat, Cuisine, Médecine & Équipement** : bouton **Fabriquer** pour choisir les plats à garder en stock (cuisinés par un colon), fabriquer des kits médicaux, forger des **Fusils à plasma** et des **Armures composites**, envoyer un colon au lit pour des soins (la Cuisine et l'Atelier doivent être construits et alimentés).
- **Portail** : les colons contournent clôtures et murs et passent par le portail, qui s'ouvre devant eux ; pendant une attaque, ils se battent à l'abri derrière la clôture.
- **Attaques des nids** : la première arrive le 3e jour, puis une tous les deux jours environ, de plus en plus grosses et variées, annoncées 6 h à l'avance. Un camp bruyant les fait venir plus vite ; sans nid actif, elles cessent.
- **Eau sauvage** : réserve vide, les colons assoiffés vont boire à l'oasis, à un cactus ou à une gourde déjà étudiée.
- **Blessures & maladies** : plaie, brûlure, infection ou intoxication ; le blessé garde le lit et attend un soigneur. Des soins ratés infectent la plaie, et le lit de l'**Infirmerie** guérit plus vite, sans kit.
- **Vagues de chaleur** : annoncées 12 h à l'avance, elles assoiffent et fatiguent les colons au soleil, qui font des pauses à l'ombre ; les champs boivent la réserve d'eau et sèchent si elle manque.
- **Pluies de météorites** : la zone visée est marquée au sol 4 h à l'avance ; les roches abîment ce qui s'y trouve et laissent de la ferraille et du cristal à ramasser.
- **Désert qui verdit** : simple décor, la verdure gagne la vallée quand la colonie cultive et condense de l'eau. Les plantes cueillies repoussent.
- **Combat & Bestiaire 3D** : tirs laser/plasma et étincelles visibles, 3 nids cristallins d'où partent les attaques, 6 espèces hostiles multi-pièces et troupeaux pacifiques **apprivoisables** (Dromacristaux, Fennecs solaires, Carapaces-prismes).
- **Événements dynamiques & Dilemmes** : capsule orbitale, surcharge solaire et migrations avec choix aux conséquences réelles.
- **Bâtiments modélisés dans Blender** : les 25 bâtiments sont faits de pièces texturées, cassables et réparables une à une ; l'éolienne, la meule, l'antenne et les anneaux tournent, et la tourelle suit sa cible du canon. L'épave, les mesas, les rochers, les cactus, la ferraille, l'oasis, les plantes, les nids et les monolithes viennent du même atelier. Les scripts qui les fabriquent sont dans `outils/batiments/`.
- **Rendu natif** : shaders WGSL personnalisés (eau d'oasis avec caustiques/Fresnel, ciel désertique avec disque solaire), brouillard volumétrique, SSAO, Bloom HDR et normal map de dunes.

## Installer / Mettre à jour et lancer (Windows / macOS / Linux)
Prérequis : [Rust (rustup)](https://rustup.rs/) et [Git](https://git-scm.com/)

```bash
git pull
cargo run --release
```

## Tests
```bash
cargo test
```

## Contrôles
- **Clic gauche + glisser**, **souris au bord de la fenêtre** ou **ZQSD / WASD / Flèches** : déplacer la caméra
- **Clic droit + glisser** ou **E / C** : pivoter la caméra · **Molette** : zoom
- **Clic gauche** : sélectionner (colon, bâtiment, ressource, nid, monolithe, animal), ce qui ouvre son menu d'actions, ou poser un bâtiment
- **Clic droit** : ordonner au colon sélectionné (déplacer, récolter, construire, réparer, travailler, chasser, soigner, dormir, attaquer un nid, activer un monolithe) ou annuler la construction ; il reste ensuite à vos ordres, même désélectionné
- **R** : rendre son autonomie au colon sélectionné, ou le garder à vos ordres ; pendant la pose d'une clôture, la tourner
- **Échap** : Menu Pause · **Espace** : pause rapide · **1 / 2 / 3** : vitesse (×1 / ×2 / ×4)
- **I** : simuler un impact dynamique sur un bâtiment · **K** : déclencher un assaut test
