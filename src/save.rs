//! Sauvegarde automatique : chaque jour de jeu, à chaque pause et à la fermeture.
use std::path::PathBuf;
use std::{env, fs, io};

use bevy::app::AppExit;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::buildings::{spawn_building, BuildStatus, Building, BuildingPart};
use crate::camera::RtsCamera;
use crate::colonists::{profiles, spawn_colonist, Colonist, ColonistOrder};
use crate::fauna::{spawn_animal, spawn_hostile, HostileCreature, HostileKind, PeacefulAnimal};
use crate::food::Field;
use crate::map::MapCode;
use crate::research::Species;
use crate::session::{GameSession, NewGameSet};
use crate::state::{height_at, ActiveDilemma, AppScreen, ColonyState, DILEMMAS};
use crate::meteors::{spawn_chunk, Fallen};
use crate::world::{AlienNest, Monolith, NodeKind, ResourceNode, SharedMaterials};

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SaveFile>()
            .init_resource::<PendingLoad>()
            .add_systems(OnExit(AppScreen::MainMenu), (restore_game, restore_parts).chain().in_set(NewGameSet::Load))
            .add_systems(OnExit(AppScreen::Playing), save_or_forget)
            .add_systems(Update, save_every_day.run_if(in_state(AppScreen::Playing)))
            // La fenêtre a été fermée en pleine partie
            .add_systems(Last, save_or_forget.run_if(on_event::<AppExit>).run_if(in_state(AppScreen::Playing)));
    }
}

/// À augmenter quand une ancienne sauvegarde ne peut plus être relue correctement.
const VERSION: u32 = 1;

/// Fichier de la partie ; sans chemin (tests), rien n'est écrit.
#[derive(Resource, Default)]
pub struct SaveFile {
    path: Option<PathBuf>,
    /// Raison du dernier échec d'écriture.
    pub error: Option<String>,
}

impl SaveFile {
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: Some(path.into()), error: None }
    }

    /// Dossier habituel des sauvegardes de jeux.
    pub fn standard() -> Self {
        let dir = if let Some(home) = env::var_os("USERPROFILE") {
            PathBuf::from(home).join("Saved Games").join("Solaris Drift")
        } else {
            PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share/solaris-drift")
        };
        Self::at(dir.join("partie.json"))
    }

    /// `None` s'il n'y a pas de sauvegarde, `Err` si elle est abîmée ou d'une autre version.
    pub fn read(&self) -> Option<Result<SaveGame, String>> {
        let text = match fs::read_to_string(self.path.as_ref()?) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(e) => return Some(Err(e.to_string())),
        };
        #[derive(Deserialize)]
        struct Header {
            version: u32,
        }
        Some(match serde_json::from_str::<Header>(&text) {
            Ok(h) if h.version != VERSION => Err("elle vient d'une autre version du jeu".into()),
            _ => serde_json::from_str(&text).map_err(|e| e.to_string()),
        })
    }

    /// Met de côté une sauvegarde illisible, pour ne jamais l'écraser.
    pub fn set_aside(&self) {
        if let Some(path) = &self.path {
            if let Err(e) = fs::rename(path, path.with_extension("illisible.json")) {
                warn!("sauvegarde illisible non deplacee : {e}");
            }
        }
    }

    /// Écrit d'abord à côté : une coupure en pleine écriture ne détruit pas l'ancienne sauvegarde.
    fn write(&mut self, save: &SaveGame) {
        let Some(path) = &self.path else { return };
        let attempt = || -> io::Result<()> {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            let draft = path.with_extension("tmp");
            fs::write(&draft, serde_json::to_string(save)?)?;
            fs::rename(&draft, path)
        };
        self.error = attempt().err().map(|e| e.to_string());
        if let Some(e) = &self.error {
            error!("sauvegarde impossible : {e}");
        }
    }

    fn delete(&self) {
        if let Some(path) = &self.path {
            match fs::remove_file(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => warn!("sauvegarde non effacee : {e}"),
                _ => {}
            }
        }
    }
}

/// Partie à remettre en place en quittant le menu.
#[derive(Resource, Default)]
pub struct PendingLoad(Option<SaveGame>);

impl PendingLoad {
    /// Demande une nouvelle partie sur la même carte, puis y remet le contenu sauvegardé.
    pub fn request(&mut self, save: SaveGame, map: &mut MapCode, session: &mut GameSession) {
        map.draft = save.map.clone();
        session.reset_requested = true;
        self.0 = Some(save);
    }
}

#[derive(Serialize, Deserialize)]
pub struct SaveGame {
    version: u32,
    map: String,
    state: ColonyState,
    /// Événement en attente d'une réponse, puis minuterie et numéro du suivant.
    dilemma: (Option<u8>, f32, usize),
    crew: Vec<SavedColonist>,
    buildings: Vec<SavedBuilding>,
    /// Position, quantité restante, marqué pour récolte.
    nodes: Vec<([f32; 2], f32, bool)>,
    /// Morceaux de météorites : cristal ou ferraille, puis comme les autres gisements.
    #[serde(default)]
    fallen: Vec<(bool, [f32; 2], f32, bool)>,
    nests: Vec<([f32; 2], AlienNest)>,
    /// Nom, avancement, actif, marqué.
    monoliths: Vec<(String, f32, bool, bool)>,
    animals: Vec<SavedAnimal>,
    hostiles: Vec<(HostileKind, f32, [f32; 3])>,
    /// Cible, distance, rotation, inclinaison.
    camera: Option<([f32; 3], f32, f32, f32)>,
}

#[derive(Serialize, Deserialize)]
struct SavedColonist {
    colonist: Colonist,
    pos: [f32; 3],
    turn: [f32; 4],
    /// Position tenue sur ordre du joueur.
    goal: Option<[f32; 3]>,
    /// Numéro de sa chambre dans `buildings`.
    room: Option<usize>,
    /// Son lit : abri dans `buildings` et numéro. Absent des premières sauvegardes.
    #[serde(default)]
    bed: Option<(usize, usize)>,
    travels: bool,
}

#[derive(Serialize, Deserialize)]
struct SavedBuilding {
    building: Building,
    pos: [f32; 2],
    /// Dégâts et présence de chaque pièce.
    parts: Vec<(f32, bool)>,
    field: Option<Field>,
}

#[derive(Serialize, Deserialize)]
struct SavedAnimal {
    species: Species,
    tamed: bool,
    hunted: bool,
    hp: f32,
    pos: [f32; 3],
}

impl SaveGame {
    pub fn summary(&self) -> String {
        let alive = self.crew.iter().filter(|c| c.colonist.is_alive()).count();
        format!("Jour {} - carte {} - {alive} colon(s)", self.state.day, self.map)
    }
}

fn flat(t: &Transform) -> [f32; 2] {
    t.translation.xz().to_array()
}

/// Accès en lecture à tout ce qui compose une partie.
#[derive(SystemParam)]
struct Snapshot<'w, 's> {
    state: ResMut<'w, ColonyState>,
    map: Res<'w, MapCode>,
    dilemma: Res<'w, ActiveDilemma>,
    crew: Query<'w, 's, (Entity, &'static Colonist, &'static Transform)>,
    buildings: Query<'w, 's, (Entity, &'static Building, &'static Transform, Option<&'static Field>, Option<&'static Children>)>,
    parts: Query<'w, 's, &'static BuildingPart>,
    nodes: Query<'w, 's, (&'static ResourceNode, &'static Transform), Without<Fallen>>,
    fallen: Query<'w, 's, (&'static ResourceNode, &'static Transform), With<Fallen>>,
    nests: Query<'w, 's, (&'static AlienNest, &'static Transform)>,
    monoliths: Query<'w, 's, &'static Monolith>,
    animals: Query<'w, 's, (&'static PeacefulAnimal, &'static Transform)>,
    hostiles: Query<'w, 's, (&'static HostileCreature, &'static Transform)>,
    cameras: Query<'w, 's, &'static RtsCamera>,
}

impl Snapshot<'_, '_> {
    fn take(&self) -> SaveGame {
        let mut sites: Vec<_> = self.buildings.iter().collect();
        // Par emplacement : les numéros d'entité sont recyclés et changent d'une partie à l'autre
        sites.sort_by(|(_, _, a, ..), (_, _, b, ..)| a.translation.x.total_cmp(&b.translation.x).then(a.translation.z.total_cmp(&b.translation.z)));
        let mut crew: Vec<_> = self.crew.iter().collect();
        crew.sort_by_key(|(_, c, _)| c.face);
        let travels = |e: Entity| self.state.expeditions.trip.as_ref().is_some_and(|t| t.team.contains(&e));
        SaveGame {
            version: VERSION,
            map: self.map.current.clone(),
            state: self.state.clone(),
            dilemma: (self.dilemma.current.as_ref().map(|d| d.id), self.dilemma.timer, self.dilemma.next_index),
            crew: crew
                .into_iter()
                .map(|(e, c, t)| SavedColonist {
                    colonist: c.clone(),
                    pos: t.translation.to_array(),
                    turn: t.rotation.to_array(),
                    goal: if let ColonistOrder::MoveTo(p) = c.order { Some(p.to_array()) } else { None },
                    room: c.room.and_then(|r| sites.iter().position(|(b, ..)| *b == r)),
                    bed: c.bed.and_then(|(s, i)| Some((sites.iter().position(|(b, ..)| *b == s)?, i))),
                    travels: travels(e),
                })
                .collect(),
            buildings: sites
                .iter()
                .map(|(_, b, t, field, children)| SavedBuilding {
                    building: (*b).clone(),
                    pos: flat(t),
                    parts: children
                        .iter()
                        .flat_map(|c| c.iter())
                        .filter_map(|c| self.parts.get(*c).ok())
                        .map(|p| (p.dmg, p.attached))
                        .collect(),
                    field: field.cloned(),
                })
                .collect(),
            nodes: self.nodes.iter().map(|(n, t)| (flat(t), n.amount, n.marked)).collect(),
            fallen: self.fallen.iter().map(|(n, t)| (n.kind == NodeKind::Crystal, flat(t), n.amount, n.marked)).collect(),
            nests: self.nests.iter().map(|(n, t)| (flat(t), n.clone())).collect(),
            monoliths: self.monoliths.iter().map(|m| (m.name.into(), m.progress, m.active, m.marked)).collect(),
            animals: self
                .animals
                .iter()
                .map(|(a, t)| SavedAnimal {
                    species: a.species,
                    tamed: a.tamed,
                    hunted: a.hunted,
                    hp: a.hp,
                    pos: t.translation.to_array(),
                })
                .collect(),
            hostiles: self.hostiles.iter().map(|(h, t)| (h.kind, h.hp, t.translation.to_array())).collect(),
            camera: self.cameras.get_single().ok().map(|c| (c.target.to_array(), c.dist, c.yaw, c.pitch)),
        }
    }
}

/// Sauvegarde la partie, ou efface le fichier si elle vient d'être perdue.
fn save_or_forget(snapshot: Snapshot, session: Res<GameSession>, mut file: ResMut<SaveFile>) {
    if session.started {
        file.write(&snapshot.take());
    } else {
        file.delete();
    }
}

fn save_every_day(mut snapshot: Snapshot, mut file: ResMut<SaveFile>, mut last: Local<u32>) {
    let day = snapshot.state.day;
    if day == *last {
        return;
    }
    let next_day = *last != 0 && day == *last + 1;
    *last = day;
    if next_day {
        file.write(&snapshot.take());
        snapshot.state.log(match &file.error {
            None => "Partie sauvegardee.".into(),
            Some(e) => format!("Sauvegarde impossible : {e}"),
        });
    }
}

/// État des pièces à appliquer une fois le bâtiment reconstruit.
#[derive(Component)]
struct SavedParts(Vec<(f32, bool)>);

type Rebuilt = Or<(With<Building>, With<Colonist>, With<PeacefulAnimal>, With<HostileCreature>)>;

/// Garde seulement le cap : les anciennes sauvegardes couchaient les morts en basculant le colon.
fn upright(turn: Quat) -> Quat {
    let up = turn * Vec3::Y;
    if up.y > 0.5 {
        return turn;
    }
    Transform::default().looking_to(up.with_y(0.0).try_normalize().unwrap_or(Vec3::NEG_Z), Vec3::Y).rotation
}

/// La carte vient d'être recréée : le contenu de départ laisse place à celui de la sauvegarde.
#[allow(clippy::too_many_arguments)]
fn restore_game(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    shared: Res<SharedMaterials>,
    mut pending: ResMut<PendingLoad>,
    mut state: ResMut<ColonyState>,
    mut dilemma: ResMut<ActiveDilemma>,
    fresh: Query<Entity, Rebuilt>,
    mut nodes: Query<(Entity, &mut ResourceNode, &Transform)>,
    mut nests: Query<(&mut AlienNest, &Transform), Without<ResourceNode>>,
    mut monoliths: Query<&mut Monolith>,
    mut cameras: Query<&mut RtsCamera>,
) {
    let Some(save) = pending.0.take() else { return };
    for e in &fresh {
        commands.entity(e).despawn_recursive();
    }
    *state = save.state;
    if !state.tech_tree {
        state.tech_tree = true;
        state.research.learn_every_tech();
    }
    let (current, timer, next_index) = save.dilemma;
    *dilemma = ActiveDilemma { current: current.and_then(|id| DILEMMAS.iter().find(|d| d.id == id).cloned()), timer, next_index };

    let sites: Vec<Entity> = save
        .buildings
        .into_iter()
        .map(|b| {
            let built = b.building.status != BuildStatus::Blueprint;
            let e = spawn_building(&mut commands, &shared, b.building.kind, b.pos[0], b.pos[1], built);
            commands.entity(e).insert((b.building, SavedParts(b.parts)));
            if let Some(field) = b.field {
                commands.entity(e).insert(field);
            }
            e
        })
        .collect();

    let mut team = Vec::new();
    for saved in save.crew {
        let mut c = saved.colonist;
        c.recall_identity();
        c.room = saved.room.and_then(|i| sites.get(i).copied());
        c.bed = saved.bed.and_then(|(s, i)| Some((*sites.get(s)?, i)));
        if let Some(goal) = saved.goal {
            c.order = ColonistOrder::MoveTo(Vec3::from_array(goal));
        }
        let mut pos = Vec3::from_array(saved.pos);
        if !c.is_alive() {
            pos.y = height_at(pos.x, pos.z);
        }
        let face = c.face;
        let Some(profile) = profiles().into_iter().nth(face) else { continue };
        let e = spawn_colonist(&mut commands, &mut meshes, &mut materials, profile, face, pos);
        let turn = upright(Quat::from_array(saved.turn));
        commands.entity(e).insert((c, Transform::from_translation(pos).with_rotation(turn)));
        if saved.travels {
            team.push(e);
        }
    }
    if let Some(trip) = &mut state.expeditions.trip {
        trip.team = team;
    }

    for a in save.animals {
        let pos = Vec3::from_array(a.pos);
        let e = spawn_animal(&mut commands, a.species, pos.xz());
        let mut animal = PeacefulAnimal::new(a.species, pos);
        (animal.tamed, animal.hunted, animal.hp) = (a.tamed, a.hunted, a.hp);
        commands.entity(e).insert(animal);
    }
    for (kind, hp, pos) in save.hostiles {
        let pos = Vec3::from_array(pos);
        let e = spawn_hostile(&mut commands, kind, pos);
        commands.entity(e).insert(Transform::from_translation(pos)).entry::<HostileCreature>().and_modify(move |mut h| h.hp = hp);
    }

    for (crystal, at, amount, marked) in save.fallen {
        let kind = if crystal { NodeKind::Crystal } else { NodeKind::Scrap };
        spawn_chunk(&mut commands, &shared, kind, Vec2::from_array(at), amount, marked);
    }

    // Le code de la carte redonne les mêmes lieux : seul leur état change
    let near = |t: &Transform, at: &[f32; 2]| t.translation.xz().distance(Vec2::from_array(*at)) < 0.1;
    for (e, mut node, tr) in &mut nodes {
        if let Some((_, amount, marked)) = save.nodes.iter().find(|(at, ..)| near(tr, at)) {
            (node.amount, node.marked) = (*amount, *marked);
        } else {
            commands.entity(e).despawn_recursive();
        }
    }
    for (mut nest, tr) in &mut nests {
        if let Some((_, saved)) = save.nests.iter().find(|(at, _)| near(tr, at)) {
            *nest = saved.clone();
        }
    }
    for mut m in &mut monoliths {
        if let Some((_, progress, active, marked)) = save.monoliths.iter().find(|(name, ..)| name == m.name) {
            (m.progress, m.active, m.marked) = (*progress, *active, *marked);
        }
    }
    if let (Some((target, dist, yaw, pitch)), Ok(mut cam)) = (save.camera, cameras.get_single_mut()) {
        *cam = RtsCamera { target: Vec3::from_array(target), dist, yaw, pitch };
    }
}

fn restore_parts(
    mut commands: Commands,
    buildings: Query<(Entity, &Building, &SavedParts, &Children)>,
    mut parts: Query<(&mut BuildingPart, &mut Visibility)>,
) {
    for (e, b, saved, children) in &buildings {
        // Sauvegarde d'avant un changement de modèle : les pièces ne se correspondent plus, on repart de l'état général
        if children.iter().filter(|c| parts.contains(**c)).count() != saved.0.len() {
            for child in children {
                let Ok((mut part, mut vis)) = parts.get_mut(*child) else { continue };
                part.dmg = 1.0 - b.hp_ratio();
                if b.status == BuildStatus::Ruined && !part.core {
                    part.attached = false;
                    *vis = Visibility::Hidden;
                }
            }
            commands.entity(e).remove::<SavedParts>();
            continue;
        }
        let mut states = saved.0.iter();
        for child in children {
            let Ok((mut part, mut vis)) = parts.get_mut(*child) else { continue };
            let Some((dmg, attached)) = states.next() else { break };
            (part.dmg, part.attached) = (*dmg, *attached);
            if !attached {
                *vis = Visibility::Hidden;
            }
        }
        commands.entity(e).remove::<SavedParts>();
    }
}

/// Bevy ne sait pas écrire ses vecteurs sans une option qui obligerait à tout recompiler.
pub mod vec3 {
    use bevy::prelude::Vec3;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Vec3, s: S) -> Result<S::Ok, S::Error> {
        v.to_array().serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec3, D::Error> {
        <[f32; 3]>::deserialize(d).map(Vec3::from_array)
    }
}

pub mod vec2 {
    use bevy::prelude::Vec2;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Vec2, s: S) -> Result<S::Ok, S::Error> {
        v.to_array().serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec2, D::Error> {
        <[f32; 2]>::deserialize(d).map(Vec2::from_array)
    }
}

/// Table écrite comme une liste de paires : en JSON, une clé doit être un simple texte.
pub mod pairs {
    use std::collections::HashMap;
    use std::hash::Hash;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<K: Serialize, V: Serialize, S: Serializer>(m: &HashMap<K, V>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(m.iter())
    }
    pub fn deserialize<'de, K, V, D>(d: D) -> Result<HashMap<K, V>, D::Error>
    where
        K: Deserialize<'de> + Eq + Hash,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        Vec::<(K, V)>::deserialize(d).map(|v| v.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upright_keeps_the_heading_even_for_a_body_laid_down() {
        let heading = Quat::from_rotation_y(1.2);
        let laid = heading * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        assert!(upright(heading).angle_between(heading) < 0.001);
        assert!(upright(laid).angle_between(heading) < 0.001);
    }

    #[test]
    fn a_missing_broken_or_foreign_save_is_told_apart() {
        let dir = env::temp_dir().join(format!("solaris-save-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("partie.json");
        let file = SaveFile::at(&path);
        assert!(file.read().is_none());
        fs::write(&path, "{\"version\":1,\"map\":\"KARU").unwrap();
        assert!(matches!(file.read(), Some(Err(_))));
        fs::write(&path, "{\"version\":999}").unwrap();
        assert!(file.read().unwrap().err().unwrap().contains("version"));
        file.set_aside();
        assert!(file.read().is_none() && dir.join("partie.illisible.json").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
