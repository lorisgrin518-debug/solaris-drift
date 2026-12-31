# Atelier des bâtiments

Modèles et textures créés pour le jeu, sans élément extérieur. À relancer avec Blender 5.3 après une retouche :

```
blender --background --factory-startup --python textures.py -- <jeu>/assets/batiments/textures
blender --background --factory-startup --python modeles.py -- Shelter <jeu>/assets/batiments
```

Les noms possibles sont ceux de `BuildingType` (voir la fin de `modeles.py`). Chaque lancement écrit un `.glb` (les pièces)
et un `.json` (position, matières et mouvement de chaque pièce), lus par `src/models.rs`.
