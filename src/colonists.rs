use bevy::prelude::*;

use crate::buildings::{BuildStatus, Building, BuildingPart};
use crate::state::{ground_pos, height_at, ColonyState};
use crate::world::{NodeKind, ResourceNode, SharedMaterials};

pub struct ColonistsPlugin;

impl Plugin for ColonistsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn_colonists)
            .add_systems(Update, update_colonists);
    }
}

#[derive(Component)]
pub struct Colonist {
    pub name: &'static str,
    pub role: &'static str,
    pub health: f32,
    pub water: f32,
    pub food: f32,
    pub rest: f32,
    pub morale: f32,
    pub post: Vec3,
    pub work_timer: f32,
    pub walk_phase: f32,
}

fn spawn_colonists(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    shared: Res<SharedMaterials>,
) {
    let crew = [
        ("Ayla Varn", "Ingenieure", Color::srgb(0.94, 0.62, 0.18)),
        ("Teo Marsh", "Eclaireur", Color::srgb(0.25, 0.62, 0.94)),
        ("Iris Kalo", "Botaniste", Color::srgb(0.38, 0.82, 0.44)),
        ("Dr. Senn", "Medecin", Color::srgb(0.88, 0.32, 0.38)),
    ];
    let head_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.92, 0.88, 0.82),
        perceptual_roughness: 0.4,
        ..default()
    });
    let dark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.16, 0.18),
        ..default()
    });

    for (i, (name, role, col)) in crew.iter().enumerate() {
        let a = i as f32 * 1.57;
        let pos = ground_pos(a.cos() * 3.5, a.sin() * 3.5 - 2.5, 0.0);
        let suit = materials.add(StandardMaterial {
            base_color: *col,
            perceptual_roughness: 0.6,
            ..default()
        });
        commands
            .spawn((
                Colonist {
                    name,
                    role,
                    health: 100.0,
                    water: 82.0,
                    food: 82.0,
                    rest: 90.0,
                    morale: 75.0,
                    post: pos,
                    work_timer: 0.0,
                    walk_phase: i as f32,
                },
                Transform::from_translation(pos),
                Visibility::default(),
            ))
            .with_children(|p| {
                // Jambes + Torse + Casque + Visière lumineuse + Sac à dos
                p.spawn((Mesh3d(meshes.add(Cylinder::new(0.10, 0.62))), MeshMaterial3d(dark.clone()), Transform::from_xyz(-0.14, 0.31, 0.0)));
                p.spawn((Mesh3d(meshes.add(Cylinder::new(0.10, 0.62))), MeshMaterial3d(dark.clone()), Transform::from_xyz(0.14, 0.31, 0.0)));
                p.spawn((Mesh3d(meshes.add(Cuboid::new(0.48, 0.62, 0.30))), MeshMaterial3d(suit.clone()), Transform::from_xyz(0.0, 0.92, 0.0)));
                p.spawn((Mesh3d(meshes.add(Sphere::new(0.24))), MeshMaterial3d(head_mat.clone()), Transform::from_xyz(0.0, 1.48, 0.0)));
                p.spawn((Mesh3d(meshes.add(Cuboid::new(0.32, 0.11, 0.10))), MeshMaterial3d(shared.crystal.clone()), Transform::from_xyz(0.0, 1.50, 0.19)));
                p.spawn((Mesh3d(meshes.add(Cuboid::new(0.34, 0.42, 0.22))), MeshMaterial3d(shared.scrap.clone()), Transform::from_xyz(0.0, 0.96, -0.24)));
            });
    }
}

fn update_colonists(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut colonists: Query<(&mut Colonist, &mut Transform)>,
    mut buildings: Query<(Entity, &mut Building, &Transform), Without<Colonist>>,
    mut parts: Query<(&mut BuildingPart, &mut Visibility)>,
    mut nodes: Query<(Entity, &mut ResourceNode, &Transform), (Without<Colonist>, Without<Building>)>,
) {
    let dt = if state.paused { 0.0 } else { time.delta_secs() * state.speed };
    if dt <= 0.0 { return; }
    let hours = dt / 10.0;

    for (mut c, mut tr) in &mut colonists {
        if c.health <= 0.0 { continue; }
        // Besoins vitaux
        let heat = if state.temp_c > 35.0 { 1.6 } else { 1.0 };
        c.water = (c.water - 3.8 * heat * hours).max(0.0);
        c.food = (c.food - 2.8 * hours).max(0.0);
        c.rest = (c.rest - 3.5 * hours).max(0.0);

        if c.water < 30.0 && state.water >= 4.0 {
            state.water -= 4.0;
            c.water = (c.water + 60.0).min(100.0);
        }
        if c.food < 30.0 && (state.meals > 0 || state.food >= 4.0) {
            if state.meals > 0 { state.meals -= 1; c.food = (c.food + 80.0).min(100.0); c.morale = (c.morale + 10.0).min(100.0); }
            else { state.food -= 4.0; c.food = (c.food + 60.0).min(100.0); }
        }
        if c.rest < 20.0 {
            c.rest = (c.rest + 18.0 * hours).min(100.0);
            continue;
        }

        // Mode Alerte 1 clic : retour au poste défensif
        if state.alert {
            move_toward(&mut tr, c.post, 3.6 * dt, &mut c.walk_phase);
            continue;
        }

        // IA à regroupement spatial : 1) Construire chantier proche, 2) Auto-réparer bâtiment abîmé, 3) Récolter nœud marqué
        let mut target_b: Option<(Entity, Vec3, bool)> = None;
        let mut best_d = f32::MAX;
        for (ent, b, btr) in &buildings {
            let needs_build = b.status == BuildStatus::Blueprint;
            let needs_repair = b.status == BuildStatus::Built && b.hp_ratio() < 0.92 && (time.elapsed_secs() - b.last_hit) > 4.0 && state.scrap >= 1.0;
            if needs_build || needs_repair {
                let d = tr.translation.distance(btr.translation);
                if d < best_d {
                    best_d = d;
                    target_b = Some((ent, btr.translation, needs_build));
                }
            }
        }

        if let Some((b_ent, b_pos, is_build)) = target_b {
            if tr.translation.distance(b_pos) > 2.5 {
                move_toward(&mut tr, b_pos, 3.2 * dt, &mut c.walk_phase);
            } else if let Ok((_, mut b, _)) = buildings.get_mut(b_ent) {
                if is_build {
                    b.progress = (b.progress + dt * 0.22).min(1.0);
                    b.hp = (b.max_hp * b.progress).max(1.0);
                    if b.progress >= 1.0 {
                        b.status = BuildStatus::Built;
                        b.hp = b.max_hp;
                        state.log(format!("{} termine !", b.kind.name()));
                    }
                } else {
                    let amt = dt * 12.0;
                    b.hp = (b.hp + amt).min(b.max_hp);
                    b.tilt *= 0.92;
                    state.scrap = (state.scrap - amt / 25.0).max(0.0);
                    for (mut part, mut vis) in &mut parts {
                        if part.parent_building == b_ent && !part.attached {
                            part.dmg = (part.dmg - dt * 0.35).max(0.0);
                            if part.dmg < 0.55 {
                                part.attached = true;
                                *vis = Visibility::Inherited;
                            }
                        }
                    }
                }
            }
            continue;
        }

        // Récolte du nœud marqué le plus proche
        let mut best_node: Option<(Entity, Vec3)> = None;
        let mut nd = f32::MAX;
        for (ent, n, ntr) in &nodes {
            if n.marked && n.amount > 0.0 {
                let d = tr.translation.distance(ntr.translation);
                if d < nd {
                    nd = d;
                    best_node = Some((ent, ntr.translation));
                }
            }
        }
        if let Some((n_ent, n_pos)) = best_node {
            if tr.translation.distance(n_pos) > 2.2 {
                move_toward(&mut tr, n_pos, 3.0 * dt, &mut c.walk_phase);
            } else {
                c.work_timer += dt;
                if c.work_timer >= 4.0 {
                    c.work_timer = 0.0;
                    if let Ok((_, mut n, _)) = nodes.get_mut(n_ent) {
                        let take = n.amount.min(5.0);
                        n.amount -= take;
                        match n.kind {
                            NodeKind::Scrap => { state.scrap += take; state.resonance += 0.4; }
                            NodeKind::Stone => { state.stone += take; state.resonance += 0.35; }
                            NodeKind::Crystal => { state.crystal += take; state.resonance += 1.2; }
                            NodeKind::Cactus => { state.water += 3.0; state.food += 3.0; }
                        }
                        state.resonance = state.resonance.min(100.0);
                        if n.amount <= 0.0 {
                            commands.entity(n_ent).despawn();
                        }
                    }
                }
            }
        }
    }
}

fn move_toward(tr: &mut Transform, goal: Vec3, step: f32, phase: &mut f32) {
    let dir = (goal - tr.translation).with_y(0.0);
    let dist = dir.length();
    if dist > 0.1 {
        let d = dir / dist;
        tr.translation += d * dist.min(step);
        *phase += step * 3.0;
        tr.translation.y = height_at(tr.translation.x, tr.translation.z) + phase.sin().abs() * 0.06;
        let look = tr.translation + d;
        tr.look_at(Vec3::new(look.x, tr.translation.y, look.z), Vec3::Y);
    }
}
