use bevy::core_pipeline::bloom::Bloom;
use bevy::core_pipeline::smaa::Smaa;
use bevy::input::mouse::MouseWheel;
use bevy::pbr::{ScreenSpaceAmbientOcclusion, VolumetricFog};
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal};

use crate::buildings::{spawn_building, Building, snap_barrier};
use crate::colonists::{Away, Colonist, ColonistOrder};
use crate::fauna::PeacefulAnimal;
use crate::state::{BuildingType, 
    ground_pos, height_at, ActiveDilemma, AppScreen, ColonyState, DamageBuildingEvent, SelectedKind, Selection,
    SpawnVfxEvent, TriggerRaidEvent, MAP_HALF,
};
use crate::world::{AlienNest, Monolith, ResourceNode, SharedMaterials};

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (setup_camera, setup_build_ghost))
            .add_systems(Update, orbit_menu_camera.run_if(in_state(AppScreen::MainMenu)))
            .add_systems(Update, toggle_pause_key)
            .add_systems(
                Update,
                (control_camera, update_build_ghost, handle_shortcuts, handle_world_clicks)
                    .run_if(in_state(AppScreen::Playing)),
            );
    }
}

#[derive(Component)]
pub struct RtsCamera {
    pub target: Vec3,
    pub dist: f32,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Component)]
pub struct BuildGhost;

fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Camera { hdr: true, ..default() },
        Msaa::Off,
        ScreenSpaceAmbientOcclusion::default(),
        // Lisse les contours, que l'occlusion ambiante interdit de traiter en MSAA
        Smaa::default(),
        Bloom::NATURAL,
        ColorGrading {
            global: ColorGradingGlobal { post_saturation: 1.06, ..default() },
            ..default()
        },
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
            dist: 42.0,
            yaw: 0.7,
            pitch: 0.85,
        },
        Transform::from_xyz(22.0, 32.0, 26.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn setup_build_ghost(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        BuildGhost,
        Mesh3d(meshes.add(Cylinder::new(1.8, 0.25))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.25, 0.98, 0.65, 0.45),
            emissive: LinearRgba::rgb(0.2, 1.5, 1.0),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
    ));
}

/// Caméra cinématique qui tourne lentement au-dessus du camp sur le Menu Principal.
fn orbit_menu_camera(time: Res<Time>, mut q: Query<(&mut RtsCamera, &mut Transform)>) {
    let Ok((mut cam, mut tr)) = q.get_single_mut() else { return };
    cam.yaw += time.delta_secs() * 0.12;
    let target = Vec3::new(-4.0, height_at(-4.0, 2.0), 2.0);
    let dist = 48.0;
    let pitch = 0.62_f32;
    tr.translation = target
        + Vec3::new(
            cam.yaw.sin() * pitch.cos() * dist,
            pitch.sin() * dist,
            cam.yaw.cos() * pitch.cos() * dist,
        );
    tr.look_at(target, Vec3::Y);
}

fn toggle_pause_key(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<AppScreen>>,
    mut next: ResMut<NextState<AppScreen>>,
    mut sel: ResMut<Selection>,
) {
    if !keys.just_pressed(KeyCode::Escape) { return; }
    match screen.get() {
        AppScreen::Playing => {
            if sel.build_mode.is_some() || sel.selected.is_some() || sel.open_category.is_some() {
                sel.build_mode = None;
                sel.open_category = None;
                sel.selected = None;
            } else {
                next.set(AppScreen::Paused);
            }
        }
        AppScreen::Paused => next.set(AppScreen::Playing),
        AppScreen::MainMenu | AppScreen::Ended => {}
    }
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

fn ray_ground(windows: &Query<&Window>, cams: &Query<(&Camera, &GlobalTransform), With<RtsCamera>>) -> Option<Vec3> {
    let win = windows.get_single().ok()?;
    let cursor = win.cursor_position()?;
    let (cam, cam_tr) = cams.get_single().ok()?;
    let ray = cam.viewport_to_world(cam_tr, cursor).ok()?;
    if ray.direction.y.abs() < 0.001 { return None; }
    let t = (-1.5 - ray.origin.y) / ray.direction.y;
    if t <= 0.0 { return None; }
    let p = ray.origin + ray.direction * t;
    Some(ground_pos(p.x, p.z, 0.0))
}

fn update_build_ghost(
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<RtsCamera>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut sel: ResMut<Selection>,
    buildings: Query<(&Building, &Transform), Without<BuildGhost>>,
    mut ghost: Query<(&mut Transform, &mut Visibility), With<BuildGhost>>,
) {
    sel.cursor_world = ray_ground(&windows, &cams);
    let Ok((mut tr, mut vis)) = ghost.get_single_mut() else { return };
    if let (Some(kind), Some(pos)) = (sel.build_mode, sel.cursor_world) {
        tr.translation = pos + Vec3::Y * 0.15;
        let s = kind.radius() / 1.8;
        tr.scale = Vec3::new(s, 1.0, s);
        tr.rotation = Quat::IDENTITY;
        if kind.is_barrier() {
            if keys.just_pressed(KeyCode::KeyR) {
                sel.build_turn = (sel.build_turn + std::f32::consts::FRAC_PI_4) % std::f32::consts::PI;
            }
            let lines: Vec<(Vec3, f32)> = buildings.iter().filter(|(b, _)| b.kind.is_barrier()).map(|(b, t)| (t.translation, b.turn)).collect();
            // Un portail prend la place et l'orientation de la clôture survolée
            let under = lines.iter().copied().find(|(p, _)| kind == BuildingType::Gate && p.distance(pos) < 1.4);
            let pos = match under {
                Some((spot, turn)) => {
                    sel.build_turn = turn;
                    spot
                }
                None => snap_barrier(pos, sel.build_turn, lines.into_iter()),
            };
            sel.cursor_world = Some(pos);
            tr.translation = pos + Vec3::Y * 0.15;
            tr.scale.z = 0.16;
            tr.rotation = Quat::from_rotation_y(sel.build_turn);
        }
        *vis = Visibility::Visible;
    } else {
        *vis = Visibility::Hidden;
    }
}

fn handle_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<ColonyState>,
    sel: Res<Selection>,
    dilemma: Res<ActiveDilemma>,
    mut dmg_ev: EventWriter<DamageBuildingEvent>,
    mut raid_ev: EventWriter<TriggerRaidEvent>,
    buildings: Query<(Entity, &Transform), With<Building>>,
) {
    // Un dilemme fige le temps tant que le joueur n'a pas choisi
    if dilemma.current.is_some() { return; }
    if keys.just_pressed(KeyCode::Space) { state.paused = !state.paused; }
    if keys.just_pressed(KeyCode::Digit1) { state.paused = false; state.speed = 1.0; }
    if keys.just_pressed(KeyCode::Digit2) { state.paused = false; state.speed = 2.0; }
    if keys.just_pressed(KeyCode::Digit3) { state.paused = false; state.speed = 4.0; }
    if keys.just_pressed(KeyCode::KeyI) {
        let target = match sel.selected {
            Some(SelectedKind::Building(e)) => buildings.get(e).ok(),
            _ => buildings.iter().next(),
        };
        if let Some((ent, tr)) = target {
            dmg_ev.send(DamageBuildingEvent { target: ent, amount: 28.0, from: tr.translation + Vec3::new(3.0, 0.0, 1.0) });
        }
    }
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
    shared: Res<SharedMaterials>,
    mut vfx_ev: EventWriter<SpawnVfxEvent>,
    mut colonists: Query<(Entity, &mut Colonist, &Transform)>,
    buildings: Query<(Entity, &Transform), With<Building>>,
    barriers: Query<(Entity, &Building, &Transform)>,
    mut nodes: Query<(Entity, &mut ResourceNode, &Transform)>,
    nests: Query<(Entity, &Transform), With<AlienNest>>,
    monoliths: Query<(Entity, &Transform), With<Monolith>>,
    mut animals: Query<(Entity, &Transform, &mut PeacefulAnimal)>,
    ui_interactions: Query<&Interaction>,
) {
    if ui_interactions.iter().any(|i| *i != Interaction::None) { return; }
    let Some(hit) = ray_ground(&windows, &cams) else { return };

    // --- CLIC GAUCHE : poser bâtiment OU sélectionner ---
    if mouse.just_pressed(MouseButton::Left) {
        if let Some(kind) = sel.build_mode {
            let spot = sel.cursor_world.unwrap_or(hit);
            let under = barriers
                .iter()
                .find(|(_, b, t)| kind.is_barrier() && b.kind.is_barrier() && b.turn == sel.build_turn && t.translation.distance(spot) < 1.0)
                .map(|(e, b, _)| (e, b.kind));
            if under.is_some_and(|(_, old)| kind != BuildingType::Gate || old == BuildingType::Gate) {
                state.log("Il y a deja un mur ici.");
            } else if state.can_build(kind) {
                state.pay_for(kind);
                if let Some((old, _)) = under {
                    commands.entity(old).despawn_recursive();
                }
                // Un mur se pose là où l'aperçu s'est aligné, puis on enchaîne avec le suivant
                let (spot, turn) = if kind.is_barrier() { (spot, sel.build_turn) } else { (hit, 0.0) };
                let e = spawn_building(&mut commands, &shared, kind, spot.x, spot.z, false);
                commands.entity(e).entry::<Building>().and_modify(move |mut b| b.turn = turn);
                state.log(format!("Chantier {} lance.", kind.name()));
                if !kind.stops_crew() {
                    sel.build_mode = None;
                }
            } else {
                state.log("Ressources insuffisantes pour ce batiment.");
            }
            return;
        }

        if let Some((e, _, _)) = colonists.iter().filter(|(_, c, t)| c.is_present() && t.translation.distance(hit) < 2.6).min_by(|a, b| a.2.translation.distance(hit).total_cmp(&b.2.translation.distance(hit))) {
            sel.selected = Some(SelectedKind::Colonist(e));
        } else if let Some((e, _)) = buildings.iter().filter(|(_, t)| t.translation.distance(hit) < 3.6).min_by(|a, b| a.1.translation.distance(hit).total_cmp(&b.1.translation.distance(hit))) {
            sel.selected = Some(SelectedKind::Building(e));
        } else if let Some((e, _)) = monoliths.iter().filter(|(_, t)| t.translation.distance(hit) < 4.5).min_by(|a, b| a.1.translation.distance(hit).total_cmp(&b.1.translation.distance(hit))) {
            sel.selected = Some(SelectedKind::Monolith(e));
        } else if let Some((e, _)) = nests.iter().filter(|(_, t)| t.translation.distance(hit) < 4.5).min_by(|a, b| a.1.translation.distance(hit).total_cmp(&b.1.translation.distance(hit))) {
            sel.selected = Some(SelectedKind::Nest(e));
        } else if let Some((e, _, _)) = animals.iter().filter(|(_, t, _)| t.translation.distance(hit) < 3.0).min_by(|a, b| a.1.translation.distance(hit).total_cmp(&b.1.translation.distance(hit))) {
            sel.selected = Some(SelectedKind::Animal(e));
        } else if let Some((e, _, _)) = nodes.iter().filter(|(_, _, t)| t.translation.distance(hit) < 3.0).min_by(|a, b| a.2.translation.distance(hit).total_cmp(&b.2.translation.distance(hit))) {
            sel.selected = Some(SelectedKind::Resource(e));
        } else {
            sel.selected = None;
        }
    }

    // --- CLIC DROIT : annuler construction OU donner un ordre au colon sélectionné ---
    if mouse.just_pressed(MouseButton::Right) {
        if sel.build_mode.is_some() {
            sel.build_mode = None;
            return;
        }
        if let Some(SelectedKind::Colonist(c_ent)) = sel.selected {
            if let Ok((_, mut col, _)) = colonists.get_mut(c_ent) {
                if !col.is_alive() {
                    state.log(format!("{} est decede(e) et ne peut plus recevoir d'ordre.", col.name));
                    return;
                }
                if col.away != Away::Here {
                    state.log(format!("{} est en expedition.", col.name));
                    return;
                }
                vfx_ev.send(SpawnVfxEvent::MovePing { pos: hit });
                if let Some((m_ent, _)) = monoliths.iter().find(|(_, t)| t.translation.distance(hit) < 4.5) {
                    col.order = ColonistOrder::ActivateMonolith(m_ent);
                    state.log(format!("{} se dirige vers le Monolithe.", col.name));
                } else if let Some((n_ent, _)) = nests.iter().find(|(_, t)| t.translation.distance(hit) < 4.5) {
                    col.order = ColonistOrder::AttackNest(n_ent);
                    state.log(format!("{} attaque le Nid cristallin !", col.name));
                } else if let Some((r_ent, mut rn, _)) = nodes.iter_mut().find(|(_, _, t)| t.translation.distance(hit) < 3.2) {
                    rn.marked = true;
                    col.order = ColonistOrder::Harvest(r_ent);
                    state.log(format!("{} va recolter ce gisement.", col.name));
                } else if let Some((_, _, mut a)) = animals.iter_mut().find(|(_, t, _)| t.translation.distance(hit) < 2.6) {
                    state.log(a.toggle_hunt());
                } else {
                    col.order = ColonistOrder::MoveTo(hit);
                }
            }
        } else if let Some((_, mut rn, _)) = nodes.iter_mut().find(|(_, _, t)| t.translation.distance(hit) < 3.2) {
            rn.marked = !rn.marked;
            state.log(if rn.marked { "Gisement marque pour recolte." } else { "Recolte annulee." });
        } else if let Some((_, _, mut a)) = animals.iter_mut().find(|(_, t, _)| t.translation.distance(hit) < 2.6) {
            state.log(a.toggle_hunt());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::DILEMMAS;

    fn press_space(with_dilemma: bool) -> bool {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ColonyState>()
            .init_resource::<Selection>()
            .init_resource::<ActiveDilemma>()
            .add_event::<DamageBuildingEvent>()
            .add_event::<TriggerRaidEvent>()
            .add_systems(Update, handle_shortcuts);
        app.world_mut().resource_mut::<ColonyState>().paused = true;
        if with_dilemma {
            app.world_mut().resource_mut::<ActiveDilemma>().current = Some(DILEMMAS[0].clone());
        }
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Space);
        app.update();
        app.world().resource::<ColonyState>().paused
    }

    #[test]
    fn space_resumes_only_without_a_pending_dilemma() {
        assert!(!press_space(false));
        assert!(press_space(true));
    }
}
