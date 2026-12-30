use bevy::core_pipeline::bloom::Bloom;
use bevy::input::mouse::MouseWheel;
use bevy::pbr::{ScreenSpaceAmbientOcclusion, VolumetricFog};
use bevy::prelude::*;

use crate::buildings::{spawn_building, Building};
use crate::state::{height_at, ColonyState, DamageBuildingEvent, Selection, TriggerRaidEvent, MAP_HALF};
use crate::world::SharedMaterials;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_camera)
            .add_systems(Update, (control_camera, handle_shortcuts, handle_world_clicks));
    }
}

#[derive(Component)]
pub struct RtsCamera {
    pub target: Vec3,
    pub dist: f32,
    pub yaw: f32,
    pub pitch: f32,
}

fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Camera { hdr: true, ..default() },
        Msaa::Off, // Requis par ScreenSpaceAmbientOcclusion dans Bevy 0.15
        ScreenSpaceAmbientOcclusion::default(),
        Bloom::NATURAL,
        VolumetricFog {
            ambient_intensity: 0.08,
            step_count: 48,
            ..default()
        },
        DistanceFog {
            color: Color::srgb(0.86, 0.66, 0.48),
            falloff: FogFalloff::Exponential { density: 0.0042 },
            ..default()
        },
        RtsCamera {
            target: Vec3::ZERO,
            dist: 44.0,
            yaw: 0.7,
            pitch: 0.92,
        },
        Transform::from_xyz(22.0, 34.0, 26.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn control_camera(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut scroll: EventReader<MouseWheel>,
    mut q: Query<(&mut RtsCamera, &mut Transform)>,
) {
    let Ok((mut cam, mut tr)) = q.get_single_mut() else { return };
    let dt = time.delta_secs();
    let fwd = Vec3::new(-cam.yaw.sin(), 0.0, -cam.yaw.cos());
    let right = Vec3::new(-fwd.z, 0.0, fwd.x);
    let mut mv = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::KeyZ) || keys.pressed(KeyCode::ArrowUp) { mv += fwd; }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) { mv -= fwd; }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) { mv += right; }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::KeyQ) || keys.pressed(KeyCode::ArrowLeft) { mv -= right; }
    if keys.pressed(KeyCode::KeyE) { cam.yaw -= dt * 1.4; }
    if keys.pressed(KeyCode::KeyC) { cam.yaw += dt * 1.4; }

    for ev in scroll.read() {
        cam.dist = (cam.dist * if ev.y > 0.0 { 0.9 } else { 1.1 }).clamp(12.0, 120.0);
    }

    if mv.length_squared() > 0.0 {
        let speed = cam.dist * 0.85 * dt;
        cam.target += mv.normalize() * speed;
        cam.target.x = cam.target.x.clamp(-MAP_HALF, MAP_HALF);
        cam.target.z = cam.target.z.clamp(-MAP_HALF, MAP_HALF);
    }
    cam.target.y = height_at(cam.target.x, cam.target.z);

    let offset = Vec3::new(
        cam.yaw.sin() * cam.pitch.cos() * cam.dist,
        cam.pitch.sin() * cam.dist,
        cam.yaw.cos() * cam.pitch.cos() * cam.dist,
    );
    tr.translation = cam.target + offset;
    tr.look_at(cam.target, Vec3::Y);
}

fn handle_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<ColonyState>,
    mut sel: ResMut<Selection>,
    mut dmg_ev: EventWriter<DamageBuildingEvent>,
    mut raid_ev: EventWriter<TriggerRaidEvent>,
    buildings: Query<(Entity, &Transform), With<Building>>,
) {
    if keys.just_pressed(KeyCode::Space) { state.paused = !state.paused; }
    if keys.just_pressed(KeyCode::Digit1) { state.paused = false; state.speed = 1.0; }
    if keys.just_pressed(KeyCode::Digit2) { state.paused = false; state.speed = 2.0; }
    if keys.just_pressed(KeyCode::Digit3) { state.paused = false; state.speed = 4.0; }
    if keys.just_pressed(KeyCode::Escape) { sel.build_mode = None; sel.selected = None; }
    // Touche I : simule un impact dynamique sur le bâtiment sélectionné (ou le plus proche du centre)
    if keys.just_pressed(KeyCode::KeyI) {
        let target = sel.selected
            .and_then(|e| buildings.get(e).ok())
            .or_else(|| buildings.iter().next());
        if let Some((ent, tr)) = target {
            dmg_ev.send(DamageBuildingEvent { target: ent, amount: 28.0, from: tr.translation + Vec3::new(3.0, 0.0, 1.0) });
        }
    }
    // Touche K : déclenche un assaut de test depuis le nid le plus proche
    if keys.just_pressed(KeyCode::KeyK) {
        raid_ev.send(TriggerRaidEvent { size: 4, label: "ASSAUT TEST".into() });
    }
}

fn handle_world_clicks(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<RtsCamera>>,
    mut state: ResMut<ColonyState>,
    mut sel: ResMut<Selection>,
    mut meshes: ResMut<Assets<Mesh>>,
    shared: Res<SharedMaterials>,
    buildings: Query<(Entity, &Transform), With<Building>>,
    ui_interactions: Query<&Interaction>,
) {
    if !mouse.just_pressed(MouseButton::Left) { return; }
    // Ignore le clic si la souris survole un bouton du HUD
    if ui_interactions.iter().any(|i| *i != Interaction::None) { return; }

    let Ok(win) = windows.get_single() else { return };
    let Some(cursor) = win.cursor_position() else { return };
    let Ok((cam, cam_tr)) = cams.get_single() else { return };
    let Ok(ray) = cam.viewport_to_world(cam_tr, cursor) else { return };

    // Intersection approximative avec le plan moyen y = -1.5 puis projection sur height_at
    if ray.direction.y.abs() < 0.001 { return; }
    let t = (-1.5 - ray.origin.y) / ray.direction.y;
    if t <= 0.0 { return; }
    let hit = ray.origin + ray.direction * t;

    if let Some(kind) = sel.build_mode {
        let cost = kind.cost();
        if state.can_afford(cost) {
            state.pay(cost);
            spawn_building(&mut commands, &mut meshes, &shared, kind, hit.x, hit.z, false);
            state.log(format!("Chantier {} lance.", kind.name()));
            sel.build_mode = None;
        }
        return;
    }

    // Sélection du bâtiment le plus proche du clic
    sel.selected = buildings
        .iter()
        .filter(|(_, tr)| tr.translation.distance(hit) < 4.5)
        .min_by(|(_, a), (_, b)| a.translation.distance(hit).total_cmp(&b.translation.distance(hit)))
        .map(|(e, _)| e);
}
