# Atelier des bâtiments

Modèles et textures créés pour le jeu, sans élément extérieur. À relancer avec Blender 5.3 après une retouche :

```
blender --background --factory-startup --python textures.py -- <jeu>/assets/batiments/textures
blender --background --factory-startup --python modeles.py -- Shelter <jeu>/assets/batiments
blender --background --factory-startup --python decor.py -- Epave <jeu>/assets/decor
blender --background --factory-startup --python vie.py -- Palmier1 <jeu>/assets/decor
```

Les noms possibles sont ceux de `BuildingType` (voir la fin de `modeles.py`), et pour les décors ceux de la fin de `decor.py` et de `vie.py`. Chaque lancement écrit un `.glb` (les pièces)
et un `.json` (position, matières et mouvement de chaque pièce), lus par `src/models.rs`.
