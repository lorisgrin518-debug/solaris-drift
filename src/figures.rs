//! Corps animés des colons : modèle, geste selon l'activité, outils et position de sommeil.

use std::f32::consts::{FRAC_PI_4, PI};
use std::time::Duration;

use bevy::animation::RepeatAnimation;
use bevy::prelude::*;
use bevy::render::mesh::skinning::SkinnedMesh;
use bevy::render::view::NoFrustumCulling;

use crate::buildings::{deck, Building};
use crate::colonists::{profiles, Colonist, ColonistOrder, SHELTER_BEDS};
use crate::haul::Cargo;
use crate::state::{height_at, BuildingType, ColonyState, WeaponKind};
use crate::world::{NodeKind, ResourceNode, SharedMaterials};

pub struct FiguresPlugin;

impl Plugin for FiguresPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_figures)
            .add_systems(Update, (dress, equip, keep_whole, link_players, choose, go_to_bed, pose, play, show_props, hold_crates).chain());
    }
}

/// Un modèle par colon, dans l'ordre de `profiles`.
const FIGURES: usize = 8;

/// Gestes, dans l'ordre du fichier `gestes.gltf`.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Gesture {
    Idle,
    Walk,
    Run,
    Kneel,
    Handle,
    Swing,
    Aim,
    Sit,
    Fall,
    Talk,
    /// Mouvements réels enregistrés (capture CMU), de la pioche à la boiterie.
    Mine,
    Dig,
    Gather,
    Cook,
    Drink,
    Limp,
    /// Couché ; les deux suivants sont d'autres positions de sommeil.
    Sleep,
    Side,
    Curl,
    LieDown,
    Rise,
    SetDown,
    Carry,
}

const CLIPS: [(Gesture, &str); 23] = [
    (Gesture::Idle, "Idle_Loop"),
    (Gesture::Walk, "Walk_Loop"),
    (Gesture::Run, "Jog_Fwd_Loop"),
    (Gesture::Kneel, "Fixing_Kneeling"),
    (Gesture::Handle, "Interact"),
    (Gesture::Swing, "Sword_Attack"),
    (Gesture::Aim, "Pistol_Idle_Loop"),
    (Gesture::Sit, "Sitting_Idle_Loop"),
    (Gesture::Fall, "Death01"),
    (Gesture::Talk, "Idle_Talking_Loop"),
    (Gesture::Mine, "Pioche"),
    (Gesture::Dig, "Creuser"),
    (Gesture::Gather, "Cueillette"),
    (Gesture::Cook, "Cuisine"),
    (Gesture::Drink, "Boire"),
    (Gesture::Limp, "Boite"),
    (Gesture::Sleep, "Dos"),
    (Gesture::Side, "Cote"),
    (Gesture::Curl, "Boule"),
    (Gesture::LieDown, "Allonge"),
    (Gesture::Rise, "Releve"),
    (Gesture::SetDown, "Depose"),
    (Gesture::Carry, "Porte"),
];

impl Gesture {
    /// Dans le lit ou en train d'en sortir.
    fn in_bed(self) -> bool {
        matches!(self, Self::Sleep | Self::Rise)
    }

    /// Joué une seule fois, sans reprise.
    fn once(self) -> bool {
        matches!(self, Self::Fall | Self::LieDown | Self::Rise | Self::SetDown)
    }

    fn clip(self) -> usize {
        CLIPS.iter().position(|(g, _)| *g == self).unwrap_or(0)
    }
}

/// Vitesses naturelles de la marche et de la course, pour que les pieds ne glissent pas.
const WALK_PACE: f32 = 1.5;
const RUN_PACE: f32 = 3.6;
const LIMP_PACE: f32 = 1.2;

#[derive(Resource)]
struct FigureAssets {
    scenes: Vec<Handle<Scene>>,
    graph: Handle<AnimationGraph>,
    nodes: Vec<AnimationNodeIndex>,
    /// Forme et matière de chaque objet de `ITEMS`.
    items: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
}

/// Chargés dès le menu, pour que l'équipage soit là quand la partie commence.
/// Objets portés, dans l'ordre des maillages de `objets.glb`.
const ITEMS: [&str; 6] = ["0_caisse", "1_pioche", "2_pelle", "3_gourde", "4_sac", "5_rouleau"];
const CRATE: usize = 0;
const PICK: usize = 1;
const SHOVEL: usize = 2;
const FLASK: usize = 3;
const PACK: usize = 4;
const ROLL: usize = 5;

fn load_figures(mut commands: Commands, assets: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>) {
    let clips = (0..CLIPS.len()).map(|i| assets.load(GltfAssetLabel::Animation(i).from_asset("colons/gestes.gltf")));
    let (graph, nodes) = AnimationGraph::from_clips(clips);
    commands.insert_resource(FigureAssets {
        scenes: (0..FIGURES)
            .map(|i| assets.load(GltfAssetLabel::Scene(0).from_asset(format!("colons/colon_{i}.gltf"))))
            .collect(),
        graph: graphs.add(graph),
        nodes,
        items: (0..ITEMS.len())
            .map(|i| {
                // Le rouleau partage la matière du sac
                let look = assets.load(GltfAssetLabel::Material { index: i.min(PACK), is_scale_inverted: false }.from_asset("colons/objets.glb"));
                (assets.load(GltfAssetLabel::Primitive { mesh: i, primitive: 0 }.from_asset("colons/objets.glb")), look)
            })
            .collect(),
    });
}

/// Corps d'un colon, enfant de l'entité `Colonist`.
#[derive(Component)]
struct Figure {
    owner: Entity,
    gesture: Gesture,
    pace: f32,
    last: Vec3,
    /// Secondes passées couché.
    down: f32,
    /// Décale les positions de sommeil d'un colon à l'autre.
    style: usize,
    /// Bâtiment et place occupée pour dormir.
    bed: Option<(Entity, usize)>,
}

/// Secondes pour s'allonger avant de s'endormir.
const LIE_DOWN: f32 = 2.9;
/// Un dormeur change de position toutes les deux heures.
const TURN_OVER: f32 = 2.0;

impl Figure {
    /// Mouvement à jouer : un colon couché s'allonge, puis change parfois de position.
    fn shown(&self, hour: f32) -> Gesture {
        if self.gesture != Gesture::Sleep {
            return self.gesture;
        }
        if self.down < LIE_DOWN {
            return Gesture::LieDown;
        }
        [Gesture::Sleep, Gesture::Side, Gesture::Curl][(self.style + (hour / TURN_OVER) as usize) % 3]
    }
}

#[derive(Component)]
struct Animated {
    figure: Entity,
    playing: Option<Gesture>,
}

#[derive(Component)]
struct Prop {
    figure: Entity,
    kind: PropKind,
}

#[derive(Clone, Copy, PartialEq)]
enum PropKind {
    Pack,
    Pick,
    Shovel,
    Hammer,
    Ladle,
    Flask,
    Knife,
    Spear,
    Bow,
    Pistol,
    Rifle,
    Stool,
    Crate(Cargo),
}

fn dress(
    mut commands: Commands,
    figures: Res<FigureAssets>,
    shared: Res<SharedMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
    fresh: Query<(Entity, &Colonist, &Transform), Added<Colonist>>,
) {
    for (owner, c, tr) in &fresh {
        commands.entity(owner).with_children(|p| {
            let mut body = p.spawn((
                Figure { owner, gesture: Gesture::Idle, pace: 0.0, last: tr.translation, down: LIE_DOWN, style: c.face, bed: None },
                SceneRoot(figures.scenes[c.face % FIGURES].clone()),
                standing(),
            ));
            let figure = body.id();
            body.with_children(|p| {
                p.spawn((
                    Prop { figure, kind: PropKind::Stool },
                    Mesh3d(meshes.add(Cylinder::new(0.20, 0.44))),
                    MeshMaterial3d(shared.wood.clone()),
                    Transform::from_xyz(0.0, 0.22, -0.08),
                    Visibility::Hidden,
                ));
            });
        });
    }
}

/// Les modèles regardent vers +Z alors que le jeu avance vers -Z.
fn standing() -> Transform {
    Transform::from_rotation(Quat::from_rotation_y(PI))
}

/// Sur le dos, la tête vers l'avant : le colon arrive face à son abri.
fn lying() -> Transform {
    Transform::from_xyz(0.0, 0.14, 0.3)
}

/// Le moteur croit un corps animé toujours debout : vu de près et couché, il en effacerait des morceaux.
fn keep_whole(mut commands: Commands, skins: Query<Entity, Added<SkinnedMesh>>, parents: Query<&Parent>, figures: Query<(), With<Figure>>) {
    for skin in &skins {
        if parents.iter_ancestors(skin).any(|a| figures.contains(a)) {
            commands.entity(skin).insert(NoFrustumCulling);
        }
    }
}

/// Une main, pour y tenir la caisse.
#[derive(Component)]
struct Hand(Entity);

/// Secondes avant que la caisse touche le sol, où elle reste ensuite.
const GROUNDED: f32 = 0.55;

/// La caisse suit les deux mains, bien droite, puis reste par terre une fois posée.
fn hold_crates(
    figures: Query<(&Figure, &GlobalTransform)>,
    crew: Query<&Colonist>,
    hands: Query<(&Hand, &GlobalTransform)>,
    mut props: Query<(&Prop, &mut Transform)>,
) {
    for (prop, mut at) in &mut props {
        let PropKind::Crate(_) = prop.kind else { continue };
        let Ok((f, body)) = figures.get(prop.figure) else { continue };
        let put_down = f.gesture == Gesture::SetDown && crew.get(f.owner).is_ok_and(|c| c.load.unloading > GROUNDED);
        if put_down || !matches!(f.gesture, Gesture::Carry | Gesture::SetDown) {
            continue;
        }
        let back = body.affine().inverse();
        let held: Vec<Vec3> = hands.iter().filter(|(h, _)| h.0 == prop.figure).map(|(_, t)| back.transform_point3(t.translation())).collect();
        if let [a, b] = held[..] {
            let mid = (a + b) / 2.0;
            at.translation = Vec3::new(0.0, (mid.y + 0.08).max(0.13), mid.z + 0.07);
        }
    }
}

/// Accroche le sac au dos et les outils à la main droite dès que le squelette est chargé.
fn equip(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    shared: Res<SharedMaterials>,
    looks: Res<FigureAssets>,
    bones: Query<(Entity, &Name), Added<Name>>,
    parents: Query<&Parent>,
    figures: Query<&Figure>,
    crew: Query<&Colonist>,
) {
    for (bone, name) in &bones {
        let back = name.as_str() == "spine_03";
        let left = name.as_str() == "hand_l";
        if !back && !left && name.as_str() != "hand_r" {
            continue;
        }
        let Some(figure) = parents.iter_ancestors(bone).find(|a| figures.contains(*a)) else { continue };
        let Some(c) = figures.get(figure).ok().and_then(|f| crew.get(f.owner).ok()) else { continue };
        if !back {
            commands.entity(bone).insert(Hand(figure));
        }
        if left {
            continue;
        }
        let item = |i: usize| (Mesh3d(looks.items[i].0.clone()), MeshMaterial3d(looks.items[i].1.clone()));
        if back {
            let suit = profiles().get(c.face).map_or(Color::WHITE, |p| p.suit);
            let roll = materials.add(StandardMaterial { base_color: suit, perceptual_roughness: 0.9, ..default() });
            let pieces = [item(PACK), (Mesh3d(looks.items[ROLL].0.clone()), MeshMaterial3d(roll))];
            // Penché pour suivre la courbe du dos
            let worn = Transform::from_xyz(0.0, 0.03, -0.165).with_rotation(Quat::from_rotation_x(0.22));
            // Caisse tenue devant soi, avec ce qu'on rapporte sur le dessus
            let mut color = |c: Color| materials.add(StandardMaterial { base_color: c, perceptual_roughness: 0.9, ..default() });
            let (leaf, flesh) = (color(Color::srgb(0.30, 0.52, 0.20)), color(Color::srgb(0.58, 0.20, 0.16)));
            let mut heap = |mat: &Handle<StandardMaterial>, size: Vec3| {
                [(-0.11, 0.05, 0.3), (0.02, -0.04, 1.1), (0.12, 0.05, 2.0), (-0.03, 0.06, 2.7), (0.10, -0.06, 0.7), (-0.12, -0.06, 1.7)].map(|(x, z, a)| {
                    let turn = Quat::from_euler(EulerRot::YXZ, a, a * 0.4, a * 0.3);
                    (Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(mat.clone()), Transform::from_xyz(x, 0.14, z).with_rotation(turn))
                })
            };
            let crates = Cargo::ALL.map(|cargo| {
                let goods = match cargo {
                    Cargo::Scrap => heap(&shared.scrap, Vec3::new(0.17, 0.04, 0.10)),
                    Cargo::Stone => heap(&shared.basalt, Vec3::new(0.13, 0.11, 0.12)),
                    Cargo::Crystal => heap(&shared.crystal, Vec3::new(0.06, 0.20, 0.06)),
                    Cargo::Plant => heap(&leaf, Vec3::new(0.14, 0.08, 0.10)),
                    Cargo::Meat => heap(&flesh, Vec3::new(0.15, 0.08, 0.11)),
                };
                (cargo, item(CRATE), goods)
            });
            commands.entity(figure).with_children(|p| {
                for (cargo, case, goods) in crates {
                    p.spawn((Prop { figure, kind: PropKind::Crate(cargo) }, Transform::default(), Visibility::Hidden)).with_children(|p| {
                        p.spawn(case);
                        for piece in goods {
                            p.spawn(piece);
                        }
                    });
                }
            });
            commands.entity(bone).with_children(|p| {
                p.spawn((Prop { figure, kind: PropKind::Pack }, worn, Visibility::Inherited)).with_children(|p| {
                    for piece in pieces {
                        p.spawn(piece);
                    }
                });
            });
            continue;
        }
        // Repère de la main : +Y vers les doigts, +Z vers le pouce, paume vers -X
        let grip = Transform::from_xyz(-0.03, 0.085, 0.0);
        // Le manche de la pelle passe par la main gauche
        let shaft = Transform::from_rotation(Quat::from_rotation_arc(Vec3::Z, SHOVEL_AXIS.normalize()));
        for (kind, i, held) in [(PropKind::Pick, PICK, Transform::default()), (PropKind::Shovel, SHOVEL, shaft), (PropKind::Flask, FLASK, Transform::default())] {
            commands.entity(bone).with_children(|p| {
                p.spawn((Prop { figure, kind }, grip * held, Visibility::Hidden, item(i).0, item(i).1));
            });
        }
        let mut hold = |kind: PropKind, pieces: &[(Vec3, Transform, &Handle<StandardMaterial>)]| {
            commands.entity(bone).with_children(|p| {
                p.spawn((Prop { figure, kind }, grip, Visibility::Hidden)).with_children(|p| {
                    for (size, at, mat) in pieces {
                        p.spawn((Mesh3d(meshes.add(Cuboid::from_size(*size))), MeshMaterial3d((*mat).clone()), *at));
                    }
                });
            });
        };
        let v = Vec3::new;
        let at = Transform::from_xyz;
        let along = |r: Quat, d: f32| Transform::from_translation(r * Vec3::Z * d).with_rotation(r);
        hold(PropKind::Hammer, &[
            (v(0.03, 0.03, 0.34), at(0.0, 0.0, 0.12), &shared.wood),
            (v(0.06, 0.17, 0.07), at(0.0, 0.0, 0.28), &shared.scrap),
        ]);
        let spoon = Quat::from_rotation_arc(Vec3::Z, LADLE_AXIS.normalize());
        hold(PropKind::Ladle, &[
            (v(0.022, 0.022, 0.50), along(spoon, 0.16), &shared.wood),
            (v(0.08, 0.05, 0.08), along(spoon, 0.42), &shared.scrap),
        ]);
        hold(PropKind::Knife, &[
            (v(0.035, 0.045, 0.13), at(0.0, 0.0, 0.0), &shared.wood),
            (v(0.012, 0.05, 0.24), at(0.0, 0.0, 0.18), &shared.scrap),
        ]);
        let tip = Quat::from_rotation_x(FRAC_PI_4);
        hold(PropKind::Spear, &[
            (v(0.035, 0.035, 1.75), at(0.0, 0.0, 0.25), &shared.wood),
            (v(0.018, 0.10, 0.10), at(0.0, 0.0, 1.14).with_rotation(tip), &shared.scrap),
            (v(0.016, 0.06, 0.26), at(0.0, 0.0, 1.20), &shared.scrap),
            (v(0.05, 0.05, 0.09), at(0.0, 0.0, 1.04), &shared.crystal),
        ]);
        // Arc : deux branches courbées vers l'archer, corde et flèche encochée
        let curve = |t: f32| Vec3::new(0.0, 0.04 - 0.26 * t * t, 0.72 * t);
        let mut bow = Vec::new();
        for i in -5..5 {
            let (a, b) = (curve(i as f32 / 5.0), curve((i + 1) as f32 / 5.0));
            let thick = 0.045 - 0.0035 * (i as f32 + 0.5).abs();
            bow.push((
                v(thick, thick, a.distance(b) + 0.01),
                Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Z, (b - a).normalize())),
                &shared.wood,
            ));
        }
        bow.push((v(0.008, 0.008, 1.44), at(0.0, -0.22, 0.0), &shared.scrap));
        bow.push((v(0.014, 0.72, 0.014), at(0.0, 0.14, 0.03), &shared.wood));
        bow.push((v(0.012, 0.09, 0.05), at(0.0, 0.52, 0.03), &shared.scrap));
        hold(PropKind::Bow, &bow);
        hold(PropKind::Pistol, &[
            (v(0.03, 0.045, 0.12), at(0.0, 0.0, 0.0), &shared.wood),
            (v(0.04, 0.24, 0.05), at(0.0, 0.09, 0.075), &shared.scrap),
        ]);
        hold(PropKind::Rifle, &[
            (v(0.03, 0.045, 0.12), at(0.0, 0.0, 0.0), &shared.wood),
            (v(0.055, 0.66, 0.08), at(0.0, 0.14, 0.085), &shared.scrap),
            (v(0.03, 0.34, 0.03), at(0.0, 0.26, 0.14), &shared.crystal),
        ]);
    }
}

fn link_players(
    mut commands: Commands,
    assets: Res<FigureAssets>,
    fresh: Query<Entity, Added<AnimationPlayer>>,
    parents: Query<&Parent>,
    figures: Query<(), With<Figure>>,
) {
    for e in &fresh {
        let Some(figure) = parents.iter_ancestors(e).find(|a| figures.contains(*a)) else { continue };
        commands.entity(e).insert((
            AnimationGraphHandle(assets.graph.clone()),
            AnimationTransitions::new(),
            Animated { figure, playing: None },
        ));
    }
}

/// Geste d'un colon selon son allure et ce qu'il fait ; `mining` : son filon est minéral.
fn gesture_for(c: &Colonist, pace: f32, mining: bool) -> Gesture {
    if !c.is_alive() {
        return Gesture::Fall;
    }
    match c.status {
        "Se leve" => return Gesture::Rise,
        "Rapporte" => return Gesture::Carry,
        "Depose" => return Gesture::SetDown,
        _ => {}
    }
    // `progress` n'avance qu'à pied d'œuvre : être bousculé par un voisin n'interrompt pas le geste
    let at_work = c.progress > 0.0 && !c.resting;
    if pace > 0.3 && !at_work && c.body.limps() {
        return Gesture::Limp;
    }
    if pace > 2.5 && !at_work {
        return Gesture::Run;
    }
    if pace > 0.3 && !at_work {
        return Gesture::Walk;
    }
    if c.status.starts_with("Dort") || c.status.starts_with("Alite") {
        return Gesture::Sleep;
    }
    // Le temps de recharge ne court que juste après un tir
    let armed = match (c.weapon.is_melee(), c.fire_cd > 0.0) {
        (true, true) => Gesture::Swing,
        (true, false) => Gesture::Idle,
        (false, _) => Gesture::Aim,
    };
    if c.fire_cd > 0.0 {
        return armed;
    }
    match c.status {
        "Extrait" | "Casse tout" => Gesture::Mine,
        "Attaque nid" if c.weapon.is_melee() => Gesture::Swing,
        "Recolte (ordre)" if mining => Gesture::Mine,
        "Recolte (ordre)" | "Cueille" | "Recolte le champ" => Gesture::Gather,
        "Seme" => Gesture::Dig,
        "Cuisine" => Gesture::Cook,
        "Boit" => Gesture::Drink,
        "Construit" | "Repare" | "Soigne" => Gesture::Kneel,
        "Chasse" | "Poste defensif" | "Defend la base" | "Garde la cloture" | "Fait le guet" | "Attaque nid" => armed,
        "Etudie" | "Fabrique" | "Active monolithe" | "Devore tout" => Gesture::Handle,
        "Se detend" | "S'isole" | "A l'ombre" => Gesture::Sit,
        "Rejoint le feu" => Gesture::Talk,
        _ => Gesture::Idle,
    }
}

fn choose(
    time: Res<Time>,
    state: Res<ColonyState>,
    crew: Query<(&Colonist, &Transform)>,
    nodes: Query<&ResourceNode>,
    mut figures: Query<&mut Figure>,
) {
    let dt = if state.paused { 0.0 } else { time.delta_secs() * state.speed };
    if dt <= 0.0 {
        return;
    }
    for mut f in &mut figures {
        let Ok((c, tr)) = crew.get(f.owner) else { continue };
        let pace = (tr.translation - f.last).with_y(0.0).length() / dt;
        f.last = tr.translation;
        // Lissée, pour ne pas changer de geste au moindre à-coup
        f.pace += (pace.min(8.0) - f.pace) * (dt * 10.0).min(1.0);
        let mining = match c.order {
            ColonistOrder::Harvest(e) => nodes
                .get(e)
                .is_ok_and(|n| matches!(n.kind, NodeKind::Scrap | NodeKind::Stone | NodeKind::Crystal)),
            _ => false,
        };
        f.gesture = gesture_for(c, f.pace, mining);
        f.down = if f.gesture == Gesture::Sleep { f.down + dt } else { 0.0 };
    }
}

/// Position des pieds d'un dormeur par rapport au bâtiment ; la tête est toujours vers le fond (-Z).
/// Dans l'abri : les deux lits, le plancher entre les lits, puis le sable devant l'entrée.
fn sleeping_place(kind: BuildingType, slot: usize) -> Option<Vec3> {
    let places: &[(f32, f32, f32)] = match kind {
        BuildingType::Room => &[(-0.75, 0.82, 0.5)],
        BuildingType::Medbay => &[(0.0, 0.84, 0.85)],
        BuildingType::Shelter => &[
            (-1.1, 0.77, 0.45),
            (0.7, 0.77, 0.45),
            (-0.2, 0.30, 1.0),
            (-0.5, 0.14, 3.7),
            (0.6, 0.14, 3.7),
            (-1.6, 0.14, 3.7),
            (1.7, 0.14, 3.7),
        ],
        _ => &[],
    };
    places.get(slot).map(|p| Vec3::from(*p))
}

/// Couche chacun dans son lit, ou par terre près de l'abri quand tous les lits sont pris.
fn go_to_bed(crew: Query<(&Colonist, &Transform)>, sites: Query<(Entity, &Building, &Transform)>, mut figures: Query<&mut Figure>) {
    let mut taken: Vec<(Entity, usize)> = figures.iter().filter(|f| f.gesture.in_bed()).filter_map(|f| f.bed).collect();
    for mut f in &mut figures {
        // On garde sa place le temps de se lever
        if f.gesture == Gesture::Rise {
            continue;
        }
        if f.gesture != Gesture::Sleep {
            if f.bed.is_some() {
                f.bed = None;
            }
            continue;
        }
        let still_there = f.bed.is_some_and(|(e, _)| sites.contains(e));
        let Ok((c, tr)) = crew.get(f.owner) else { continue };
        let wanted = match c.status {
            "Dort (chambre)" | "Alite (chambre)" => BuildingType::Room,
            "Dort (abri)" | "Alite (abri)" => BuildingType::Shelter,
            "Alite (soins)" => BuildingType::Medbay,
            _ => {
                f.bed = None;
                continue;
            }
        };
        let own = match wanted {
            BuildingType::Room => c.room.map(|r| (r, 0)),
            BuildingType::Medbay => c.station().map(|m| (m, 0)),
            _ => c.bed,
        };
        if own.is_some() {
            if f.bed != own {
                f.bed = own;
            }
            continue;
        }
        if still_there && f.bed.is_some_and(|(_, slot)| slot >= SHELTER_BEDS) {
            continue;
        }
        let near = sites
            .iter()
            .filter(|(_, b, _)| b.kind == wanted)
            .min_by(|a, b| a.2.translation.distance(tr.translation).total_cmp(&b.2.translation.distance(tr.translation)));
        f.bed = near.and_then(|(site, b, _)| {
            (SHELTER_BEDS..).map_while(|i| sleeping_place(b.kind, i).map(|_| (site, i))).find(|place| !taken.contains(place))
        });
        taken.extend(f.bed);
    }
}

/// De combien monter pour se tenir sur le plancher d'un bâtiment.
fn step_up(kind: BuildingType, site: Vec3, at: Vec3) -> f32 {
    match deck(kind) {
        Some((half, top)) if (at.x - site.x).abs() < half.x && (at.z - site.z).abs() < half.y => (site.y + top - at.y).max(0.0),
        _ => 0.0,
    }
}

/// Couche ou relève le corps en douceur.
fn pose(
    time: Res<Time>,
    crew: Query<&Transform, (With<Colonist>, Without<Figure>)>,
    sites: Query<(&Building, &Transform), Without<Figure>>,
    mut figures: Query<(&Figure, &mut Transform)>,
) {
    let k = (time.delta_secs() * 6.0).min(1.0);
    for (f, mut tr) in &mut figures {
        let in_bed = f.bed.and_then(|(site, slot)| {
            let (b, at) = sites.get(site).ok()?;
            let place = sleeping_place(b.kind, slot)?;
            let mut feet = at.translation + at.rotation * place;
            // Hors du plancher, on suit le relief
            let mut lean = at.rotation;
            if place.z > 2.0 {
                feet.y = height_at(feet.x, feet.z) + place.y;
                lean = Quat::IDENTITY;
            }
            let owner = crew.get(f.owner).ok()?;
            let back = owner.rotation.inverse();
            Some(Transform::from_translation(back * (feet - owner.translation)).with_rotation(back * lean))
        });
        let goal = match f.gesture {
            g if g.in_bed() => in_bed.unwrap_or_else(lying),
            _ => {
                // Sur un plancher surélevé, on marche dessus et non dans le sable en dessous
                let mut up = standing();
                if let Ok(owner) = crew.get(f.owner) {
                    up.translation.y += sites.iter().map(|(b, at)| step_up(b.kind, at.translation, owner.translation)).fold(0.0, f32::max);
                }
                up
            }
        };
        if tr.translation.distance(goal.translation) > 0.001 || tr.rotation.angle_between(goal.rotation) > 0.001 {
            tr.translation = tr.translation.lerp(goal.translation, k);
            tr.rotation = tr.rotation.slerp(goal.rotation, k);
        }
    }
}

fn play(
    state: Res<ColonyState>,
    assets: Res<FigureAssets>,
    figures: Query<&Figure>,
    mut players: Query<(&mut Animated, &mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    for (mut anim, mut player, mut fade) in &mut players {
        let Ok(f) = figures.get(anim.figure) else { continue };
        let gesture = f.shown(state.hour);
        let node = assets.nodes[gesture.clip()];
        if anim.playing != Some(gesture) {
            // Un mort retrouvé dans une sauvegarde est déjà au sol
            let already_down = anim.playing.is_none() && f.gesture == Gesture::Fall;
            anim.playing = Some(gesture);
            // On se retourne lentement dans son sommeil
            let blend = if matches!(gesture, Gesture::Sleep | Gesture::Side | Gesture::Curl) { 1500 } else { 250 };
            let active = fade.play(&mut player, node, Duration::from_millis(blend));
            if gesture.once() {
                active.set_repeat(RepeatAnimation::Never);
                if already_down {
                    active.seek_to(FALL_SECS);
                }
            } else {
                active.repeat();
            }
        }
        if let Some(active) = player.animation_mut(node) {
            let rate = match gesture {
                Gesture::Walk => f.pace / WALK_PACE,
                Gesture::Run => f.pace / RUN_PACE,
                Gesture::Limp => f.pace / LIMP_PACE,
                Gesture::Carry => f.pace / WALK_PACE,
                Gesture::Sleep | Gesture::Side | Gesture::Curl => 0.7,
                Gesture::LieDown => 1.5,
                Gesture::Rise => 2.0,
                _ => 1.0,
            };
            active.set_speed(if state.paused { 0.0 } else { rate * state.speed });
        }
    }
}

/// De la main droite vers la gauche pendant qu'on creuse, dans le repère de la main droite.
const SHOVEL_AXIS: Vec3 = Vec3::new(-0.12, 0.21, 0.03);
/// Le bas, un peu en avant, pendant qu'on remue la marmite.
const LADLE_AXIS: Vec3 = Vec3::new(-0.75, 0.45, -0.49);

/// Un peu moins que la durée de `Death01`, pour finir la chute normalement.
const FALL_SECS: f32 = 2.35;

/// L'arme sort dès que le danger approche, et se range après.
fn in_arms(c: &Colonist) -> bool {
    c.fire_cd > 0.0 || matches!(c.status, "Chasse" | "Poste defensif" | "Defend la base" | "Garde la cloture" | "Attaque nid" | "Fait le guet" | "Rejoint la tour")
}

fn show_props(figures: Query<&Figure>, crew: Query<&Colonist>, mut props: Query<(&Prop, &mut Visibility)>) {
    for (prop, mut vis) in &mut props {
        let Ok(f) = figures.get(prop.figure) else { continue };
        let owner = crew.get(f.owner).ok();
        let weapon = owner.filter(|c| c.is_alive() && in_arms(c)).map(|c| c.weapon);
        let shown = match prop.kind {
            PropKind::Pack => !f.gesture.in_bed(),
            PropKind::Crate(cargo) => matches!(f.gesture, Gesture::Carry | Gesture::SetDown) && owner.is_some_and(|c| c.load.look == cargo),
            PropKind::Pick => f.gesture == Gesture::Mine,
            PropKind::Shovel => f.gesture == Gesture::Dig,
            PropKind::Hammer => f.gesture == Gesture::Kneel && owner.is_some_and(|c| c.status != "Soigne"),
            PropKind::Ladle => f.gesture == Gesture::Cook,
            PropKind::Flask => f.gesture == Gesture::Drink,
            PropKind::Knife => weapon == Some(WeaponKind::Knife),
            PropKind::Spear => weapon == Some(WeaponKind::Spear),
            PropKind::Bow => weapon == Some(WeaponKind::Bow),
            PropKind::Pistol => weapon == Some(WeaponKind::LaserPistol),
            PropKind::Rifle => weapon == Some(WeaponKind::PlasmaRifle),
            PropKind::Stool => f.gesture == Gesture::Sit,
        };
        vis.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(file: &str) -> serde_json::Value {
        let path = format!("{}/assets/colons/{file}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_slice(&std::fs::read(&path).expect(&path)).expect(&path)
    }

    fn names(doc: &serde_json::Value, key: &str) -> Vec<String> {
        doc[key].as_array().unwrap().iter().filter_map(|n| n["name"].as_str().map(String::from)).collect()
    }

    #[test]
    fn clips_match_the_animation_file() {
        let expected: Vec<_> = CLIPS.iter().map(|(_, n)| n.to_string()).collect();
        assert_eq!(names(&read("gestes.gltf"), "animations"), expected);
    }

    #[test]
    fn every_colonist_has_a_complete_model() {
        assert_eq!(profiles().len(), FIGURES);
        for i in 0..FIGURES {
            let doc = read(&format!("colon_{i}.gltf"));
            let bones = names(&doc, "nodes");
            assert!(["Head", "hand_r", "spine_03"].iter().all(|b| bones.iter().any(|n| n == b)), "colon {i}");
            for list in ["images", "buffers"] {
                for part in doc[list].as_array().unwrap() {
                    let file = part["uri"].as_str().unwrap();
                    assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/colons").join(file).exists(), "{file}");
                }
            }
        }
    }

    /// Deux colons ont longtemps eu des manches vides : chaque corps doit afficher ses deux mains.
    #[test]
    fn every_colonist_has_both_hands() {
        for i in 0..FIGURES {
            let doc = read(&format!("colon_{i}.gltf"));
            let bin = std::fs::read(format!("{}/assets/colons/colon_{i}.bin", env!("CARGO_MANIFEST_DIR"))).unwrap();
            let int = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
            // Entiers d'un accesseur, et leur nombre par élément
            let list = |id: &serde_json::Value| -> Vec<usize> {
                let a = &doc["accessors"][int(id)];
                let start = int(&doc["bufferViews"][int(&a["bufferView"])]["byteOffset"]) + int(&a["byteOffset"]);
                let n = int(&a["count"]) * if a["type"] == "VEC4" { 4 } else { 1 };
                match int(&a["componentType"]) {
                    5121 => bin[start..start + n].iter().map(|b| *b as usize).collect(),
                    5123 => bin[start..start + n * 2].chunks(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).collect(),
                    _ => bin[start..start + n * 4].chunks(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).collect(),
                }
            };
            for hand in ["index_02_l", "index_02_r"] {
                let drawn = doc["nodes"].as_array().unwrap().iter().filter(|n| n.get("mesh").is_some()).any(|n| {
                    let joints = doc["skins"][int(&n["skin"])]["joints"].as_array().unwrap();
                    let Some(bone) = joints.iter().position(|j| doc["nodes"][int(j)]["name"] == hand) else { return false };
                    doc["meshes"][int(&n["mesh"])]["primitives"].as_array().unwrap().iter().any(|p| {
                        let held = list(&p["attributes"]["JOINTS_0"]);
                        list(&p["indices"]).iter().any(|v| held[v * 4..v * 4 + 4].contains(&bone))
                    })
                });
                assert!(drawn, "colon {i} : {hand}");
            }
        }
    }

    /// Les objets sont chargés par numéro : un ordre changé mettrait une pelle sur le dos.
    #[test]
    fn carried_items_keep_their_order() {
        let glb = std::fs::read("assets/colons/objets.glb").unwrap();
        let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let doc: serde_json::Value = serde_json::from_slice(&glb[20..20 + len]).unwrap();
        let meshes = doc["meshes"].as_array().unwrap();
        assert_eq!(meshes.iter().map(|m| m["name"].as_str().unwrap()).collect::<Vec<_>>(), ITEMS);
        for (i, m) in meshes.iter().enumerate() {
            assert_eq!(m["primitives"].as_array().unwrap().len(), 1);
            assert_eq!(m["primitives"][0]["material"], i.min(PACK));
        }
    }

    #[test]
    fn a_sleeper_lies_down_first_then_turns_over_in_the_night() {
        let mut f = Figure { owner: Entity::PLACEHOLDER, gesture: Gesture::Sleep, pace: 0.0, last: Vec3::ZERO, down: 0.0, style: 1, bed: None };
        assert_eq!(f.shown(23.0), Gesture::LieDown);
        f.down = LIE_DOWN;
        let night: std::collections::HashSet<_> = [0.5, 2.5, 4.5].map(|h| f.shown(h).clip()).into();
        assert_eq!(night.len(), 3);
        assert_ne!(Figure { style: 2, ..f }.shown(0.5), Gesture::LieDown);
    }

    #[test]
    fn a_full_crew_finds_separate_places_to_sleep() {
        let spots: Vec<Vec3> = (0..).map_while(|i| sleeping_place(BuildingType::Shelter, i)).collect();
        assert!(spots.len() >= FIGURES - 1);
        for (i, a) in spots.iter().enumerate() {
            assert!(spots[..i].iter().all(|b| a.distance(*b) > 0.85), "place {i}");
        }
        assert!(sleeping_place(BuildingType::Room, 0).is_some() && sleeping_place(BuildingType::Room, 1).is_none());
    }

    #[test]
    fn gesture_follows_the_activity() {
        let mut c = Colonist::new("Test", "Test", Vec3::ZERO);
        assert_eq!(gesture_for(&c, 0.0, false), Gesture::Idle);
        c.status = "Extrait";
        assert_eq!(gesture_for(&c, 0.0, false), Gesture::Mine);
        assert_eq!(gesture_for(&c, 3.3, false), Gesture::Run);
        assert_eq!(gesture_for(&c, 1.2, false), Gesture::Walk);
        c.progress = 0.4;
        assert_eq!(gesture_for(&c, 1.2, false), Gesture::Mine);
        c.resting = true;
        assert_eq!(gesture_for(&c, 1.2, false), Gesture::Walk);
        c.resting = false;
        c.status = "Recolte (ordre)";
        assert_eq!(gesture_for(&c, 0.0, true), Gesture::Mine);
        assert_eq!(gesture_for(&c, 0.0, false), Gesture::Gather);
        for (status, gesture) in [("Boit", Gesture::Drink), ("Seme", Gesture::Dig), ("Cuisine", Gesture::Cook), ("Rapporte", Gesture::Carry), ("Depose", Gesture::SetDown), ("Se leve", Gesture::Rise), ("Construit", Gesture::Kneel)] {
            c.status = status;
            assert_eq!(gesture_for(&c, 0.0, false), gesture, "{status}");
        }
        c.progress = 0.0;
        c.body.catch(crate::health::Ailment::Wound);
        assert_eq!(gesture_for(&c, 2.0, false), Gesture::Limp);
        assert_eq!(gesture_for(&c, 0.0, false), Gesture::Kneel);
        c.body.treat(false);
        assert_eq!(gesture_for(&c, 2.0, false), Gesture::Walk);
        c.fire_cd = 1.0;
        c.weapon = WeaponKind::Spear;
        assert_eq!(gesture_for(&c, 0.0, false), Gesture::Swing);
        c.weapon = WeaponKind::Bow;
        assert_eq!(gesture_for(&c, 0.0, true), Gesture::Aim);
        c.status = "Dort (abri)";
        assert_eq!(gesture_for(&c, 0.0, false), Gesture::Sleep);
        c.health = 0.0;
        assert_eq!(gesture_for(&c, 3.0, false), Gesture::Fall);
    }
}
