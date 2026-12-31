//! Corps animés des créatures hostiles : modèle, démarche, attaque et mort.

use std::f32::consts::PI;
use std::time::Duration;

use bevy::animation::RepeatAnimation;
use bevy::prelude::*;

use crate::fauna::{AcidSpit, Carcass, HostileCreature, HostileKind, CARCASS_SINKS, WASP_HEIGHT};
use crate::state::{ColonyState, SpawnVfxEvent};

pub struct MonstersPlugin;

impl Plugin for MonstersPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_monsters).add_systems(Update, (dress, link_players, act, topple, play, spit, fly).chain());
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Strike,
    Walk,
    Die,
    Rest,
}

/// Animations de chaque fichier, dans l'ordre. Le broyeur et le golem ont leur propre chute.
const CLIPS: [(Act, &str); 3] = [(Act::Strike, "Attaque"), (Act::Walk, "Marche"), (Act::Rest, "Repos")];
const FALL_CLIPS: [(Act, &str); 4] = [(Act::Strike, "Attaque"), (Act::Walk, "Marche"), (Act::Die, "Mort"), (Act::Rest, "Repos")];

const KINDS: [HostileKind; 6] = [
    HostileKind::Skitter,
    HostileKind::Spitter,
    HostileKind::Burrower,
    HostileKind::Wasp,
    HostileKind::Brute,
    HostileKind::Golem,
];

struct Model {
    file: &'static str,
    clips: &'static [(Act, &'static str)],
    scale: f32,
    /// Hauteur à ajouter pour que les pieds touchent le sol.
    lift: f32,
    /// Vitesse à laquelle les pieds ne glissent pas.
    pace: f32,
    /// Mort : angle de bascule et hauteur du corps une fois au sol.
    fall: (f32, f32),
}

fn model(kind: HostileKind) -> Model {
    let m = |file, scale, lift, pace, fall| Model { file, clips: &CLIPS, scale, lift, pace, fall };
    match kind {
        HostileKind::Skitter => m("trotteur", 1.7, 0.0, 2.0, (PI, 0.80)),
        HostileKind::Spitter => m("cracheur", 0.62, 0.0, 1.7, (1.5, 0.40)),
        HostileKind::Burrower => m("fouisseur", 0.42, 0.04, 1.4, (PI, 0.55)),
        HostileKind::Wasp => m("guepe", 1.5, 0.0, 1.0, (PI, 0.45 - WASP_HEIGHT)),
        HostileKind::Brute => Model { clips: &FALL_CLIPS, ..m("broyeur", 0.26, 1.24, 1.5, (0.0, 0.0)) },
        HostileKind::Golem => Model { clips: &FALL_CLIPS, ..m("golem", 0.52, 0.0, 1.2, (0.0, 0.0)) },
    }
}

fn index(kind: HostileKind) -> usize {
    KINDS.iter().position(|k| *k == kind).unwrap_or(0)
}

struct Loaded {
    scene: Handle<Scene>,
    graph: Handle<AnimationGraph>,
    nodes: Vec<AnimationNodeIndex>,
}

/// Chargés dès le menu, dans l'ordre de `KINDS`.
#[derive(Resource)]
struct MonsterAssets(Vec<Loaded>);

#[derive(Resource)]
struct AcidScene(Handle<Scene>);

fn load_monsters(mut commands: Commands, assets: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>) {
    let loaded = KINDS.map(|kind| {
        let m = model(kind);
        let file = format!("monstres/{}.glb", m.file);
        let clips = (0..m.clips.len()).map(|i| assets.load(GltfAssetLabel::Animation(i).from_asset(file.clone())));
        let (graph, nodes) = AnimationGraph::from_clips(clips);
        Loaded { scene: assets.load(GltfAssetLabel::Scene(0).from_asset(file.clone())), graph: graphs.add(graph), nodes }
    });
    commands.insert_resource(MonsterAssets(loaded.into()));
    commands.insert_resource(AcidScene(assets.load(GltfAssetLabel::Scene(0).from_asset("monstres/acide.glb"))));
}

/// Corps d'une créature, enfant de l'entité `HostileCreature`.
#[derive(Component)]
struct Monster {
    owner: Entity,
    kind: HostileKind,
    act: Act,
    pace: f32,
    last: Vec3,
    last_cd: f32,
    /// Secondes restantes du geste d'attaque.
    strike: f32,
}

const STRIKE_SECS: f32 = 0.75;

#[derive(Component)]
struct Animated {
    monster: Entity,
    playing: Option<Act>,
}

fn dress(mut commands: Commands, assets: Res<MonsterAssets>, fresh: Query<(Entity, &HostileCreature, &Transform), Added<HostileCreature>>) {
    for (owner, h, tr) in &fresh {
        let m = model(h.kind);
        commands.entity(owner).with_children(|p| {
            p.spawn((
                Monster { owner, kind: h.kind, act: Act::Rest, pace: 0.0, last: tr.translation, last_cd: h.attack_cd, strike: 0.0 },
                SceneRoot(assets.0[index(h.kind)].scene.clone()),
                // Les modèles regardent vers +Z alors que le jeu avance vers -Z
                Transform::from_xyz(0.0, m.lift, 0.0).with_rotation(Quat::from_rotation_y(PI)).with_scale(Vec3::splat(m.scale)),
            ));
        });
    }
}

fn link_players(
    mut commands: Commands,
    assets: Res<MonsterAssets>,
    fresh: Query<Entity, Added<AnimationPlayer>>,
    parents: Query<&Parent>,
    monsters: Query<&Monster>,
) {
    for e in &fresh {
        let Some(monster) = parents.iter_ancestors(e).find(|a| monsters.contains(*a)) else { continue };
        let Ok(m) = monsters.get(monster) else { continue };
        commands.entity(e).insert((
            AnimationGraphHandle(assets.0[index(m.kind)].graph.clone()),
            AnimationTransitions::new(),
            Animated { monster, playing: None },
        ));
    }
}

fn act(
    time: Res<Time>,
    state: Res<ColonyState>,
    hostiles: Query<(&HostileCreature, &Transform)>,
    dead: Query<(), With<Carcass>>,
    mut monsters: Query<&mut Monster>,
) {
    let dt = if state.paused { 0.0 } else { time.delta_secs() * state.speed };
    if dt <= 0.0 {
        return;
    }
    for mut m in &mut monsters {
        if dead.contains(m.owner) {
            m.act = Act::Die;
            continue;
        }
        let Ok((h, tr)) = hostiles.get(m.owner) else { continue };
        let pace = (tr.translation - m.last).with_y(0.0).length() / dt;
        m.last = tr.translation;
        m.pace += (pace.min(8.0) - m.pace) * (dt * 10.0).min(1.0);
        m.strike = (m.strike - dt).max(0.0);
        // Le temps de recharge remonte à l'instant où elle frappe
        if h.attack_cd > m.last_cd {
            m.strike = STRIKE_SECS;
        }
        m.last_cd = h.attack_cd;
        m.act = if m.strike > 0.0 {
            Act::Strike
        } else if m.pace > 0.25 {
            Act::Walk
        } else {
            Act::Rest
        };
    }
}

/// Renverse la créature morte, puis l'enfonce dans le sable.
fn topple(state: Res<ColonyState>, dead: Query<&Carcass>, mut monsters: Query<(&Monster, &mut Transform)>) {
    if state.paused {
        return;
    }
    for (m, mut tr) in &mut monsters {
        let Ok(body) = dead.get(m.owner) else { continue };
        let model = model(m.kind);
        let down = (body.age / 0.6).min(1.0).powi(2);
        let (angle, height) = model.fall;
        // Sur le flanc, le corps repose sur sa largeur et non plus sur ses pieds
        let sunk = (body.age - CARCASS_SINKS).max(0.0) * 0.6;
        tr.translation = Vec3::new(if angle < 3.0 { model.lift * down * angle.sin() } else { 0.0 }, model.lift * (1.0 - down * (angle > 0.0) as u8 as f32) + height * down - sunk, 0.0);
        tr.rotation = Quat::from_rotation_z(angle * down) * Quat::from_rotation_y(PI);
    }
}

fn play(
    state: Res<ColonyState>,
    assets: Res<MonsterAssets>,
    monsters: Query<&Monster>,
    mut players: Query<(&mut Animated, &mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    for (mut anim, mut player, mut fade) in &mut players {
        let Ok(m) = monsters.get(anim.monster) else { continue };
        let model = model(m.kind);
        let Some(clip) = model.clips.iter().position(|(a, _)| *a == m.act) else {
            // Pas de chute animée : le corps se fige pendant qu'il bascule
            player.pause_all();
            continue;
        };
        let node = assets.0[index(m.kind)].nodes[clip];
        if anim.playing != Some(m.act) {
            anim.playing = Some(m.act);
            let active = fade.play(&mut player, node, Duration::from_millis(150));
            if matches!(m.act, Act::Strike | Act::Die) {
                active.set_repeat(RepeatAnimation::Never).replay();
            } else {
                active.repeat();
            }
        }
        if let Some(active) = player.animation_mut(node) {
            let rate = if m.act == Act::Walk && m.kind != HostileKind::Wasp { m.pace / model.pace } else { 1.0 };
            active.set_speed(if state.paused { 0.0 } else { rate * state.speed });
        }
    }
}

/// Boule d'acide en vol.
#[derive(Component)]
pub struct AcidGlob {
    from: Vec3,
    to: Vec3,
    age: f32,
}

const FLIGHT_SECS: f32 = 0.55;
const GLOB_SIZE: f32 = 0.6;

/// Position en cloche entre la gueule et la cible, `t` allant de 0 à 1.
fn arc(from: Vec3, to: Vec3, t: f32) -> Vec3 {
    from.lerp(to, t) + Vec3::Y * from.distance(to) * 0.5 * t * (1.0 - t)
}

fn spit(mut commands: Commands, scene: Res<AcidScene>, mut shots: EventReader<AcidSpit>) {
    for s in shots.read() {
        commands.spawn((AcidGlob { from: s.from, to: s.to, age: 0.0 }, SceneRoot(scene.0.clone()), Transform::from_translation(s.from).with_scale(Vec3::splat(GLOB_SIZE))));
    }
}

fn fly(
    mut commands: Commands,
    time: Res<Time>,
    state: Res<ColonyState>,
    mut vfx: EventWriter<SpawnVfxEvent>,
    mut globs: Query<(Entity, &mut AcidGlob, &mut Transform)>,
) {
    if state.paused {
        return;
    }
    for (e, mut g, mut tr) in &mut globs {
        g.age += time.delta_secs() * state.speed;
        let t = g.age / FLIGHT_SECS;
        if t >= 1.0 {
            for lift in [0.0, 0.35] {
                vfx.send(SpawnVfxEvent::Spark { pos: g.to + Vec3::Y * lift, color: Color::srgb(0.45, 0.95, 0.2) });
            }
            commands.entity(e).despawn_recursive();
            continue;
        }
        let (at, next) = (arc(g.from, g.to, t), arc(g.from, g.to, t + 0.02));
        // La tête de la goutte est du côté +Z du modèle
        if let Ok(back) = Dir3::new(at - next) {
            *tr = Transform::from_translation(at).looking_to(back, Vec3::Y).with_scale(Vec3::splat(GLOB_SIZE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'en-tête JSON d'un fichier .glb.
    fn header(file: &str) -> serde_json::Value {
        let path = format!("{}/assets/monstres/{file}.glb", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(&path).expect(&path);
        let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&bytes[20..20 + len]).expect(&path)
    }

    #[test]
    fn acid_flies_from_the_mouth_to_the_target() {
        let (a, b) = (Vec3::new(0.0, 1.6, 0.0), Vec3::new(8.0, 1.0, 0.0));
        assert!(arc(a, b, 0.0).distance(a) < 0.001 && arc(a, b, 1.0).distance(b) < 0.001);
        assert!(arc(a, b, 0.5).y > a.y);
        assert!(!header("acide")["meshes"].as_array().unwrap().is_empty());
    }

    #[test]
    fn every_monster_has_a_rigged_model_with_its_clips() {
        for kind in KINDS {
            let m = model(kind);
            let doc = header(m.file);
            let clips: Vec<_> = doc["animations"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
            let expected: Vec<_> = m.clips.iter().map(|(_, n)| *n).collect();
            assert_eq!(clips, expected, "{kind:?}");
            assert_eq!(doc["skins"].as_array().map(Vec::len), Some(1), "{kind:?}");
            assert!([Act::Strike, Act::Walk, Act::Rest].iter().all(|a| m.clips.iter().any(|(c, _)| c == a)));
        }
    }
}
