//! Pluies de météorites : la zone visée est marquée au sol, les roches abîment ce qui s'y trouve et laissent des morceaux à ramasser.
use std::f32::consts::TAU;

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use rand::Rng;

use crate::buildings::{BuildStatus, Building};
use crate::colonists::Colonist;
use crate::fauna::{bring_down, HostileCreature};
use crate::state::{ground_pos, AppScreen, ColonyState, DamageBuildingEvent, SpawnVfxEvent, MAP_HALF};
use crate::world::{NodeKind, ResourceNode, SharedMaterials};

pub struct MeteorsPlugin;

impl Plugin for MeteorsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (schedule, fall, mark_zone).chain().run_if(in_state(AppScreen::Playing)));
    }
}

/// Répit après l'atterrissage, puis entre deux pluies (en heures).
const FIRST_SHOWER: f32 = 86.0;
const BETWEEN_SHOWERS: std::ops::Range<f32> = 90.0..150.0;
const WARNING_HOURS: f32 = 4.0;
/// Rayon de la zone touchée, et distance du camp à laquelle elle tombe.
const ZONE: f32 = 13.0;
const FROM_CAMP: std::ops::Range<f32> = 5.0..24.0;
const MOST_ROCKS: u32 = 24;
/// Heures entre deux roches.
const PACE: std::ops::Range<f32> = 0.05..0.14;
/// Les colons quittent la zone un peu avant la première roche.
const CLEAR_OUT: f32 = 0.8;
/// Rayon des dégâts d'une roche.
const BLAST: f32 = 3.2;
const FALL_SECONDS: f32 = 2.4;
/// D'où viennent les roches, par rapport au point d'impact.
const SKY: Vec3 = Vec3::new(-34.0, 40.0, -26.0);
const CHUNK: f32 = 8.0;
/// Attente après la dernière roche, un peu plus longue que sa chute.
const LAST_FALL: f32 = FALL_SECONDS / crate::state::HOUR + 0.1;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Meteors {
    /// Heures avant la première roche, puis avant la suivante.
    hours: f32,
    /// Centre de la zone visée, une fois la pluie annoncée.
    zone: Option<[f32; 2]>,
    /// Roches encore à tomber, plus un temps d'attente pour que la dernière touche le sol.
    left: u32,
}

impl Default for Meteors {
    fn default() -> Self {
        Self { hours: FIRST_SHOWER, zone: None, left: 0 }
    }
}

impl Meteors {
    pub fn label(&self) -> Option<String> {
        self.zone?;
        Some(if self.left > 0 { "PLUIE DE METEORITES".into() } else { format!("METEORITES dans {:.0}h", self.hours.ceil()) })
    }

    /// Où se mettre à l'abri pour un colon trop près de la zone ; il y reste jusqu'à la fin.
    pub fn refuge(&self, here: Vec3) -> Option<Vec3> {
        let zone = Vec2::from_array(self.zone.filter(|_| self.left > 0 || self.hours < CLEAR_OUT)?);
        let away = here.xz() - zone;
        if away.length() > ZONE + 6.0 {
            return None;
        }
        if away.length() > ZONE + 2.5 {
            return Some(here);
        }
        let spot = zone + away.try_normalize().unwrap_or(Vec2::X) * (ZONE + 3.5);
        Some(ground_pos(spot.x.clamp(-MAP_HALF, MAP_HALF), spot.y.clamp(-MAP_HALF, MAP_HALF), 0.0))
    }
}

/// Roche en train de tomber.
#[derive(Component)]
pub struct Meteor {
    target: Vec3,
    left: f32,
}

/// Morceau laissé par une météorite : absent de la carte de départ, il est sauvegardé à part.
#[derive(Component)]
pub struct Fallen;

/// Cercle rouge au sol.
#[derive(Component)]
pub struct ZoneMark([f32; 2]);

fn schedule(mut commands: Commands, time: Res<Time>, mut state: ResMut<ColonyState>, shared: Res<SharedMaterials>, sites: Query<&Transform, With<Building>>) {
    if state.paused {
        return;
    }
    let mut rng = rand::thread_rng();
    let mut next = state.meteors;
    next.hours -= time.delta_secs() * state.speed / crate::state::HOUR;
    match next.zone {
        None if next.hours <= WARNING_HOURS => {
            let camp = sites.iter().map(|t| t.translation.xz()).sum::<Vec2>() / sites.iter().count().max(1) as f32;
            let at = camp + Vec2::from_angle(rng.gen_range(0.0..TAU)) * rng.gen_range(FROM_CAMP);
            next.zone = Some(at.to_array());
            state.log(format!("METEORITES dans {WARNING_HOURS:.0}h ! Ne laissez personne dans le cercle rouge."));
        }
        Some(zone) if next.hours <= 0.0 => {
            if next.left == 0 {
                next.left = (10 + state.day / 2).min(MOST_ROCKS) + 1;
                state.log("Les METEORITES tombent !");
            }
            if next.left == 1 {
                state.meteors = Meteors { hours: rng.gen_range(BETWEEN_SHOWERS), zone: None, left: 0 };
                state.log("La pluie de meteorites est finie : ramassez les morceaux et reparez les degats.");
                return;
            }
            // Le souffle ne dépasse jamais le cercle : dehors, on est vraiment à l'abri
            let at = Vec2::from_array(zone) + Vec2::from_angle(rng.gen_range(0.0..TAU)) * (ZONE - BLAST) * rng.gen::<f32>().sqrt();
            let target = ground_pos(at.x, at.y, 0.0);
            commands
                .spawn((Meteor { target, left: FALL_SECONDS }, Transform::from_translation(target + SKY), Visibility::default()))
                .with_children(|p| {
                    for (mesh, mat, pos) in shared.models.decor("rocher2") {
                        p.spawn((mesh, mat, Transform::from_translation(pos * 0.9).with_scale(Vec3::splat(0.9))));
                    }
                });
            next.left -= 1;
            next.hours = if next.left == 1 { LAST_FALL } else { rng.gen_range(PACE) };
        }
        _ => {}
    }
    state.meteors = next;
}

/// Force de l'impact selon la distance : pleine dessous, nulle au bord.
fn blast(from: Vec3, at: Vec3) -> f32 {
    let d = (from - at).with_y(0.0).length();
    (1.3 * (1.0 - d / BLAST)).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn fall(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    shared: Res<SharedMaterials>,
    mut rocks: Query<(Entity, &mut Meteor, &mut Transform)>,
    sites: Query<(Entity, &Building, &Transform), Without<Meteor>>,
    nodes: Query<&Transform, (With<ResourceNode>, Without<Meteor>)>,
    mut crew: Query<(&mut Colonist, &Transform), Without<Meteor>>,
    mut foes: Query<(Entity, &mut HostileCreature, &Transform), Without<Meteor>>,
    mut damage: EventWriter<DamageBuildingEvent>,
    mut vfx: EventWriter<SpawnVfxEvent>,
) {
    if state.paused {
        return;
    }
    let mut rng = rand::thread_rng();
    let dt = time.delta_secs() * state.speed;
    for (e, mut rock, mut tr) in &mut rocks {
        rock.left -= dt;
        if rock.left > 0.0 {
            tr.translation = rock.target + SKY * (rock.left / FALL_SECONDS);
            tr.rotate_local_x(dt * 5.0);
            vfx.send(SpawnVfxEvent::Trail { pos: tr.translation });
            continue;
        }
        let at = rock.target;
        commands.entity(e).despawn_recursive();
        vfx.send(SpawnVfxEvent::Impact { pos: at });
        for (site, _, t) in sites.iter().filter(|(_, b, _)| b.status == BuildStatus::Built) {
            let force = blast(t.translation, at);
            if force > 0.0 {
                damage.send(DamageBuildingEvent { target: site, amount: 45.0 * force, from: at });
            }
        }
        for (mut c, t) in &mut crew {
            let force = blast(t.translation, at);
            if force > 0.0 && c.is_present() {
                c.health = (c.health - 45.0 * force * c.armor.dmg_mult()).max(0.0);
                if c.body.catch(crate::health::Ailment::Burn) {
                    state.log(format!("{} est brule(e) par une meteorite ! Au lit, et vite un soigneur.", c.name));
                }
            }
        }
        for (foe, mut h, t) in &mut foes {
            h.hp -= 90.0 * blast(t.translation, at);
            if h.hp <= 0.0 {
                bring_down(&mut commands, foe);
            }
        }
        // Un morceau reste, sauf sur un bâtiment ou sur un autre gisement
        let near = |t: &Transform, d: f32| t.translation.xz().distance(at.xz()) < d;
        if !sites.iter().any(|(_, _, t)| near(t, 2.6)) && !nodes.iter().any(|t| near(t, 1.4)) {
            let kind = if rng.gen_bool(0.5) { NodeKind::Crystal } else { NodeKind::Scrap };
            spawn_chunk(&mut commands, &shared, kind, at.xz(), CHUNK, true);
        }
    }
}

pub fn spawn_chunk(commands: &mut Commands, shared: &SharedMaterials, kind: NodeKind, at: Vec2, amount: f32, marked: bool) {
    let name = if kind == NodeKind::Crystal { "cristal1" } else { "ferraille1" };
    let turn = Quat::from_rotation_y(at.x * 7.0 + at.y * 3.0);
    commands
        .spawn((Fallen, ResourceNode { kind, amount, marked }, Transform::from_translation(ground_pos(at.x, at.y, 0.0)), Visibility::default()))
        .with_children(|p| {
            for (mesh, mat, pos) in shared.models.decor(name) {
                p.spawn((mesh, mat, Transform::from_translation(turn * pos * 0.5).with_rotation(turn).with_scale(Vec3::splat(0.5))));
            }
        });
}

/// Anneau qui épouse le relief, de rayon `inner` à `outer`.
fn ring(center: Vec2, inner: f32, outer: f32) -> Mesh {
    const AROUND: u32 = 96;
    let across = ((outer - inner) / 1.2).ceil().max(1.0) as u32;
    let base = ground_pos(center.x, center.y, 0.0);
    let (mut spots, mut tris) = (Vec::new(), Vec::new());
    for i in 0..=AROUND {
        for k in 0..=across {
            let r = inner + (outer - inner) * k as f32 / across as f32;
            let p = center + Vec2::from_angle(i as f32 / AROUND as f32 * TAU) * r;
            spots.push((ground_pos(p.x, p.y, 0.14) - base).to_array());
            if i < AROUND && k < across {
                let (a, b) = (i * (across + 1) + k, (i + 1) * (across + 1) + k);
                tris.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; spots.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, spots)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_indices(Indices::U32(tris))
}

fn mark_zone(
    mut commands: Commands,
    state: Res<ColonyState>,
    marks: Query<(Entity, &ZoneMark)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let wanted = state.meteors.zone;
    for (e, _) in marks.iter().filter(|(_, m)| Some(m.0) != wanted) {
        commands.entity(e).despawn_recursive();
    }
    let Some(zone) = wanted.filter(|z| !marks.iter().any(|(_, m)| m.0 == *z)) else { return };
    let center = Vec2::from_array(zone);
    let mut paint = |alpha: f32| {
        materials.add(StandardMaterial {
            base_color: Color::srgba(0.95, 0.16, 0.08, alpha),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        })
    };
    let (edge, fill) = (paint(0.85), paint(0.16));
    commands
        .spawn((ZoneMark(zone), Transform::from_translation(ground_pos(zone[0], zone[1], 0.0)), Visibility::default()))
        .with_children(|p| {
            p.spawn((Mesh3d(meshes.add(ring(center, ZONE - 0.3, ZONE + 0.1))), MeshMaterial3d(edge), NotShadowCaster));
            p.spawn((Mesh3d(meshes.add(ring(center, 0.0, ZONE - 0.3))), MeshMaterial3d(fill), NotShadowCaster));
        });
}

#[cfg(test)]
impl Meteors {
    pub fn aimed(hours: f32, zone: Vec2) -> Self {
        Self { hours, zone: Some(zone.to_array()), left: 0 }
    }
}
