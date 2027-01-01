use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use rand::Rng;

use crate::state::{ActiveDilemma, AppScreen, ColonyState, SpawnVfxEvent, DILEMMAS};

pub struct VfxPlugin;

impl Plugin for VfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (spawn_vfx_system, update_vfx_items, update_dilemma_timer)
                .run_if(in_state(AppScreen::Playing)),
        );
    }
}

#[derive(Component)]
pub struct VfxItem {
    life: f32,
    max_life: f32,
    vel: Vec3,
    kind: VfxKind,
}

#[derive(Clone, Copy)]
enum VfxKind {
    Laser,
    Spark,
    Arrow,
    MovePing,
    Flame,
    Dust,
}

fn spawn_vfx_system(
    mut commands: Commands,
    mut ev: EventReader<SpawnVfxEvent>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut trail: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
) {
    let mut rng = rand::thread_rng();
    for &e in ev.read() {
        match e {
            SpawnVfxEvent::Laser { from, to, color } => {
                let delta = to - from;
                let len = delta.length().max(0.2);
                let mid = (from + to) * 0.5;
                let dir = delta.normalize_or_zero();
                let rot = Quat::from_rotation_arc(Vec3::Y, if dir.length_squared() > 0.01 { dir } else { Vec3::Y });
                let mat = materials.add(StandardMaterial {
                    base_color: color,
                    emissive: color.into(),
                    unlit: true,
                    ..default()
                });
                commands.spawn((
                    VfxItem { life: 0.16, max_life: 0.16, vel: Vec3::ZERO, kind: VfxKind::Laser },
                    Mesh3d(meshes.add(Cylinder::new(0.055, len))),
                    MeshMaterial3d(mat),
                    Transform::from_translation(mid).with_rotation(rot),
                ));
            }
            SpawnVfxEvent::Arrow { from, to } => {
                let delta = to - from;
                let life = (delta.length() / 38.0).max(0.08);
                let mat = materials.add(StandardMaterial { base_color: Color::srgb(0.42, 0.27, 0.15), ..default() });
                commands.spawn((
                    VfxItem { life, max_life: life, vel: delta / life, kind: VfxKind::Arrow },
                    Mesh3d(meshes.add(Cylinder::new(0.022, 0.85))),
                    MeshMaterial3d(mat),
                    Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Y, delta.try_normalize().unwrap_or(Vec3::Y))),
                ));
            }
            SpawnVfxEvent::Spark { pos, color } => {
                let mat = materials.add(StandardMaterial {
                    base_color: color,
                    emissive: color.into(),
                    unlit: true,
                    ..default()
                });
                let mesh = meshes.add(Cuboid::new(0.14, 0.14, 0.14));
                for _ in 0..5 {
                    let vel = Vec3::new(
                        rng.gen_range(-4.5..4.5),
                        rng.gen_range(2.5..6.0),
                        rng.gen_range(-4.5..4.5),
                    );
                    commands.spawn((
                        VfxItem { life: 0.42, max_life: 0.42, vel, kind: VfxKind::Spark },
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_translation(pos),
                    ));
                }
            }
            SpawnVfxEvent::Trail { pos } => {
                let (mesh, mat) = trail
                    .get_or_insert_with(|| {
                        let glow = StandardMaterial { base_color: Color::linear_rgba(2.6, 0.85, 0.16, 0.5), alpha_mode: AlphaMode::Add, unlit: true, fog_enabled: false, ..default() };
                        (meshes.add(Sphere::new(0.75)), materials.add(glow))
                    })
                    .clone();
                commands.spawn((
                    VfxItem { life: 0.5, max_life: 0.5, vel: Vec3::ZERO, kind: VfxKind::Flame },
                    Mesh3d(mesh),
                    MeshMaterial3d(mat),
                    NotShadowCaster,
                    Transform::from_translation(pos),
                ));
            }
            SpawnVfxEvent::Impact { pos } => {
                let (cube, puff) = (meshes.add(Cuboid::new(0.26, 0.26, 0.26)), meshes.add(Sphere::new(0.5)));
                let ember = materials.add(StandardMaterial { base_color: Color::linear_rgb(4.0, 1.3, 0.2), unlit: true, fog_enabled: false, ..default() });
                let sand = materials.add(StandardMaterial { base_color: Color::srgba(0.80, 0.62, 0.42, 0.20), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, ..default() });
                for i in 0..44 {
                    let out = Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU));
                    let (speed, up) = (rng.gen_range(2.0..8.0), rng.gen_range(3.0..9.0));
                    let dust = i % 2 == 0;
                    let life = if dust { rng.gen_range(0.7..1.3) } else { rng.gen_range(0.5..0.9) };
                    let vel = if dust { Vec3::new(out.x * speed * 0.55, up * 0.45, out.y * speed * 0.55) } else { Vec3::new(out.x * speed, up, out.y * speed) };
                    commands.spawn((
                        VfxItem { life, max_life: life, vel, kind: if dust { VfxKind::Dust } else { VfxKind::Spark } },
                        Mesh3d(if dust { puff.clone() } else { cube.clone() }),
                        MeshMaterial3d(if dust { sand.clone() } else { ember.clone() }),
                        NotShadowCaster,
                        Transform::from_translation(pos + Vec3::Y * 0.4),
                    ));
                }
            }
            SpawnVfxEvent::MovePing { pos } => {
                let mat = materials.add(StandardMaterial {
                    base_color: Color::srgba(0.18, 0.95, 0.96, 0.85),
                    emissive: LinearRgba::new(0.2, 2.2, 2.4, 1.0),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    ..default()
                });
                commands.spawn((
                    VfxItem { life: 0.55, max_life: 0.55, vel: Vec3::ZERO, kind: VfxKind::MovePing },
                    Mesh3d(meshes.add(Torus::new(0.05, 0.55))),
                    MeshMaterial3d(mat),
                    Transform::from_translation(pos + Vec3::Y * 0.16),
                ));
            }
        }
    }
}

fn update_vfx_items(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut VfxItem, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (ent, mut item, mut tr) in &mut q {
        item.life -= dt;
        if item.life <= 0.0 {
            commands.entity(ent).despawn_recursive();
            continue;
        }
        let t = (item.life / item.max_life).clamp(0.0, 1.0);
        match item.kind {
            VfxKind::Laser => {
                tr.scale.x = t;
                tr.scale.z = t;
            }
            VfxKind::Arrow => tr.translation += item.vel * dt,
            VfxKind::Spark => {
                item.vel.y -= 13.0 * dt;
                tr.translation += item.vel * dt;
                tr.scale = Vec3::splat(t);
            }
            VfxKind::Flame => tr.scale = Vec3::splat(t),
            VfxKind::Dust => {
                tr.translation += item.vel * dt;
                tr.scale = Vec3::splat(0.2 + 1.3 * (t * std::f32::consts::PI).sin());
            }
            VfxKind::MovePing => {
                let s = 0.55 + (1.0 - t) * 1.45;
                tr.scale = Vec3::new(s, 1.0, s);
            }
        }
    }
}

fn update_dilemma_timer(
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut dilemma: ResMut<ActiveDilemma>,
) {
    if state.paused || dilemma.current.is_some() {
        return;
    }
    let dt = time.delta_secs().min(0.05) * state.speed;
    // En heures : rien avant le lendemain de l'atterrissage, le temps de découvrir le camp
    dilemma.timer += dt / crate::state::HOUR;
    let threshold = if dilemma.next_index == 0 { 22.0 } else { 12.0 };
    if dilemma.timer >= threshold {
        dilemma.timer = 0.0;
        let idx = dilemma.next_index % DILEMMAS.len();
        dilemma.next_index += 1;
        let choice = DILEMMAS[idx].clone();
        state.log(format!("EVENEMENT : {}", choice.title));
        state.paused = true;
        dilemma.current = Some(choice);
    }
}
