use bevy::core_pipeline::bloom::Bloom;
use bevy::core_pipeline::smaa::Smaa;
use bevy::input::mouse::{AccumulatedMouseMotion, MouseWheel};
use bevy::pbr::{ScreenSpaceAmbientOcclusion, VolumetricFog};
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal};

use crate::buildings::{spawn_building, BuildStatus, Building, snap_barrier};
use crate::colonists::{Away, Colonist, ColonistOrder};
use crate::fauna::PeacefulAnimal;
use crate::skills::Job;
use crate::state::{BuildingType, 
    ground_pos, height_at, ActiveDilemma, AppScreen, ColonyState, DamageBuildingEvent, SelectedKind, Selection,
    SpawnVfxEvent, TriggerRaidEvent, MAP_HALF,
};
use crate::world::{AlienNest, Monolith, ResourceNode, SharedMaterials};

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drag>()
            .add_systems(Startup, (setup_camera, setup_build_ghost))
            .add_systems(Update, orbit_menu_camera.run_if(in_state(AppScreen::MainMenu)))
            .add_systems(Update, toggle_pause_key)
            .add_systems(
                Update,
                (control_camera, update_build_ghost, handle_shortcuts, handle_world_clicks)
                    .chain()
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

/// Geste de souris en cours : un clic, ou un glissement qui déplace la vue.
#[derive(Resource, Default)]
struct Drag {
    /// Bouton enfoncé sur le terrain, et non sur l'interface.
    held: Option<MouseButton>,
    /// Pixels parcourus depuis l'appui.
    travel: f32,
}

/// En dessous, la main a juste tremblé : c'est un clic.
const CLICK_SLACK: f32 = 6.0;
/// Bande au bord de la fenêtre où la souris pousse la vue, en pixels.
const EDGE: f32 = 12.0;

impl Drag {
    fn is_pulling(&self) -> bool {
        self.travel > CLICK_SLACK
    }

    /// Bouton relâché sans avoir déplacé la vue.
    fn clicked(&self, mouse: &ButtonInput<MouseButton>, button: MouseButton) -> bool {
        self.held == Some(button) && mouse.just_released(button) && !self.is_pulling()
    }
}

/// Direction poussée par une souris au bord de la fenêtre : x vers la droite, y vers le haut.
fn edge_push(cursor: Vec2, size: Vec2) -> Vec2 {
    let push = |at: f32, end: f32| if at < EDGE { -1.0 } else if at > end - EDGE { 1.0 } else { 0.0 };
    Vec2::new(push(cursor.x, size.x), -push(cursor.y, size.y))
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
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    windows: Query<&Window>,
    ui: Query<&Interaction>,
    sel: Res<Selection>,
    mut drag: ResMut<Drag>,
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

    let on_ui = ui.iter().any(|i| *i != Interaction::None);
    let buttons = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];
    if let Some(button) = buttons.into_iter().find(|b| mouse.just_pressed(*b)) {
        *drag = Drag { held: Some(button).filter(|_| !on_ui), travel: 0.0 };
    }
    let height = windows.get_single().map_or(840.0, |w| w.height());
    if let Some(button) = drag.held.filter(|b| mouse.pressed(*b)) {
        // Clic gauche en pleine construction : on pose, on ne tire pas la vue
        if button != MouseButton::Left || sel.build_mode.is_none() {
            drag.travel += motion.delta.length();
        }
        if drag.is_pulling() && button == MouseButton::Right {
            cam.yaw -= motion.delta.x * 0.006;
            cam.pitch = (cam.pitch + motion.delta.y * 0.004).clamp(0.35, 1.35);
        } else if drag.is_pulling() {
            // Le sol suit la main : un pixel à l'écran vaut cette distance au centre de la vue
            let step = cam.dist * 2.0 * (std::f32::consts::FRAC_PI_8).tan() / height;
            let forward = motion.delta.y * step / cam.pitch.sin();
            cam.target += fwd * forward - right * motion.delta.x * step;
        }
    } else if let Some(w) = windows.get_single().ok().filter(|w| w.focused && !on_ui) {
        if let Some(cursor) = w.cursor_position() {
            let push = edge_push(cursor, Vec2::new(w.width(), w.height()));
            mv += right * push.x + fwd * push.y;
        }
    }

    for ev in scroll.read() {
        cam.dist = (cam.dist * if ev.y > 0.0 { 0.9 } else { 1.1 }).clamp(12.0, 120.0);
    }

    if mv.length_squared() > 0.0 {
        let speed = cam.dist * 0.85 * dt;
        cam.target += mv.normalize() * speed;
    }
    cam.target.x = cam.target.x.clamp(-MAP_HALF, MAP_HALF);
    cam.target.z = cam.target.z.clamp(-MAP_HALF, MAP_HALF);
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
    mut colonists: Query<&mut Colonist>,
) {
    // Un dilemme fige le temps tant que le joueur n'a pas choisi
    if dilemma.current.is_some() { return; }
    if keys.just_pressed(KeyCode::Space) { state.paused = !state.paused; }
    if keys.just_pressed(KeyCode::Digit1) { state.paused = false; state.speed = 1.0; }
    if keys.just_pressed(KeyCode::Digit2) { state.paused = false; state.speed = 2.0; }
    if keys.just_pressed(KeyCode::Digit3) { state.paused = false; state.speed = 4.0; }
    // Pendant la pose d'une clôture, R la fait tourner
    if let (true, None, Some(SelectedKind::Colonist(e))) = (keys.just_pressed(KeyCode::KeyR), sel.build_mode, sel.selected) {
        if let Ok(mut c) = colonists.get_mut(e) {
            let told = c.toggle_control();
            state.log(told);
        }
    }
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

/// Ce qu'un colon envoyé sur ce bâtiment peut y faire.
fn work_at(b: &Building) -> Option<fn(Entity) -> ColonistOrder> {
    use BuildingType::*;
    Some(match b.status {
        BuildStatus::Blueprint => |e| ColonistOrder::Work(Job::Build, e),
        BuildStatus::Built if b.hp_ratio() < 0.92 => |e| ColonistOrder::Work(Job::Repair, e),
        BuildStatus::Built => match b.kind {
            Lab => |e| ColonistOrder::Work(Job::Study, e),
            Kitchen => |e| ColonistOrder::Work(Job::Cook, e),
            Field => |e| ColonistOrder::Work(Job::Gather, e),
            Workshop | Furnace | Bench => |e| ColonistOrder::Work(Job::Craft, e),
            Shelter | Room => |_| ColonistOrder::Sleep,
            _ => return None,
        },
        _ => return None,
    })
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
    buildings: Query<(Entity, &Building, &Transform)>,
    mut nodes: Query<(Entity, &mut ResourceNode, &Transform)>,
    nests: Query<(Entity, &Transform), With<AlienNest>>,
    monoliths: Query<(Entity, &Transform), With<Monolith>>,
    mut animals: Query<(Entity, &Transform, &mut PeacefulAnimal)>,
    ui_interactions: Query<&Interaction>,
    mut drag: ResMut<Drag>,
) {
    if ui_interactions.iter().any(|i| *i != Interaction::None) { return; }
    let Some(hit) = ray_ground(&windows, &cams) else { return };

    // --- CLIC GAUCHE : poser bâtiment OU sélectionner ---
    if let Some(kind) = sel.build_mode {
        if mouse.just_pressed(MouseButton::Left) {
            // Relâcher ce clic ne doit rien sélectionner
            drag.held = None;
            let spot = sel.cursor_world.unwrap_or(hit);
            let under = buildings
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
    } else if drag.clicked(&mouse, MouseButton::Left) {
        if let Some((e, _, _)) = colonists.iter().filter(|(_, c, t)| c.is_present() && t.translation.distance(hit) < 2.6).min_by(|a, b| a.2.translation.distance(hit).total_cmp(&b.2.translation.distance(hit))) {
            sel.selected = Some(SelectedKind::Colonist(e));
        } else if let Some((e, _)) = buildings.iter().map(|(e, _, t)| (e, t)).filter(|(_, t)| t.translation.distance(hit) < 3.6).min_by(|a, b| a.1.translation.distance(hit).total_cmp(&b.1.translation.distance(hit))) {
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
    if drag.clicked(&mouse, MouseButton::Right) {
        if sel.build_mode.is_some() {
            sel.build_mode = None;
            return;
        }
        if let Some(SelectedKind::Colonist(c_ent)) = sel.selected {
            let patient = colonists
                .iter()
                .find(|(e, c, t)| *e != c_ent && c.is_present() && c.needs_care() && t.translation.distance(hit) < 2.2)
                .map(|(e, ..)| e);
            let site = buildings
                .iter()
                .filter(|(_, b, t)| t.translation.with_y(0.0).distance(hit.with_y(0.0)) < b.kind.radius() + 0.4)
                .min_by(|a, b| a.2.translation.distance(hit).total_cmp(&b.2.translation.distance(hit)))
                .and_then(|(e, b, _)| work_at(b).map(|order| order(e)));
            if let Ok((_, mut col, _)) = colonists.get_mut(c_ent) {
                if !col.is_alive() {
                    state.log(format!("{} est decede(e) et ne peut plus recevoir d'ordre.", col.name));
                    return;
                }
                if col.away != Away::Here {
                    state.log(format!("{} est en expedition.", col.name));
                    return;
                }
                if col.mood.crisis().is_some() {
                    state.log(format!("{} est en crise et n'ecoute personne.", col.name));
                    return;
                }
                vfx_ev.send(SpawnVfxEvent::MovePing { pos: hit });
                // Une tâche dont il est incapable est refusée, sans interrompre ce qu'il fait
                let task = patient.map(|e| ColonistOrder::Work(Job::Heal, e)).or(site);
                if let Some(ColonistOrder::Work(job, _)) = task.filter(|t| matches!(t, ColonistOrder::Work(job, _) if !col.skills.can(job.skill()))) {
                    state.log(format!("{} en est incapable ({}).", col.name, job.skill().name()));
                    return;
                }
                if let Some((m_ent, _)) = monoliths.iter().find(|(_, t)| t.translation.distance(hit) < 4.5) {
                    col.obey(ColonistOrder::ActivateMonolith(m_ent));
                    state.log(format!("{} se dirige vers le Monolithe.", col.name));
                } else if let Some((n_ent, _)) = nests.iter().find(|(_, t)| t.translation.distance(hit) < 4.5) {
                    col.obey(ColonistOrder::AttackNest(n_ent));
                    state.log(format!("{} attaque le Nid cristallin !", col.name));
                } else if let Some(order) = task {
                    col.obey(order);
                } else if let Some((r_ent, mut rn, _)) = nodes.iter_mut().find(|(_, _, t)| t.translation.distance(hit) < 3.2) {
                    rn.marked = true;
                    col.obey(ColonistOrder::Harvest(r_ent));
                    state.log(format!("{} va recolter ce gisement.", col.name));
                } else if let Some((a_ent, _, mut a)) = animals.iter_mut().find(|(_, t, _)| t.translation.distance(hit) < 2.6) {
                    if !a.hunted {
                        state.log(a.toggle_hunt());
                    }
                    if a.hunted && col.skills.can(Job::Hunt.skill()) {
                        col.obey(ColonistOrder::Work(Job::Hunt, a_ent));
                    }
                } else {
                    col.obey(ColonistOrder::MoveTo(hit));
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

    #[test]
    fn the_mouse_pushes_the_view_only_at_the_very_edge() {
        let size = Vec2::new(1440.0, 840.0);
        assert_eq!(edge_push(size / 2.0, size), Vec2::ZERO);
        assert_eq!(edge_push(Vec2::new(3.0, 400.0), size), -Vec2::X);
        assert_eq!(edge_push(Vec2::new(1437.0, 2.0), size), Vec2::ONE);
        assert_eq!(edge_push(Vec2::new(700.0, 838.0), size), -Vec2::Y);
    }

    /// Appuie, bouge la souris image après image, relâche. Renvoie la caméra et si c'était un clic.
    fn gesture(button: MouseButton, moves: &[Vec2], building: bool) -> (Vec3, f32, bool) {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Drag>()
            .init_resource::<Selection>()
            .add_event::<MouseWheel>()
            .add_systems(Update, control_camera);
        if building {
            app.world_mut().resource_mut::<Selection>().build_mode = Some(BuildingType::Solar);
        }
        app.world_mut().spawn((RtsCamera { target: Vec3::ZERO, dist: 40.0, yaw: 0.0, pitch: 0.8 }, Transform::default()));
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(button);
        for m in moves {
            app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = *m;
            app.update();
            app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
        }
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(button);
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
        app.update();
        let clicked = app.world().resource::<Drag>().clicked(app.world().resource::<ButtonInput<MouseButton>>(), button);
        let cam = app.world_mut().query::<&RtsCamera>().single(app.world());
        (cam.target.with_y(0.0), cam.yaw, clicked)
    }

    #[test]
    fn dragging_moves_or_turns_the_view_but_a_click_stays_a_click() {
        let pull = [Vec2::new(40.0, 0.0); 3];
        let (at, yaw, clicked) = gesture(MouseButton::Left, &pull, false);
        assert!(at.x < -1.0 && at.z.abs() < 0.01 && yaw == 0.0 && !clicked, "le sol suit la main : {at}");
        let (at, _, _) = gesture(MouseButton::Middle, &[Vec2::new(0.0, 40.0); 3], false);
        assert!(at.z < -1.0 && at.x.abs() < 0.01, "{at}");
        let (at, yaw, clicked) = gesture(MouseButton::Right, &pull, false);
        assert!(at == Vec3::ZERO && yaw != 0.0 && !clicked);
        for b in [MouseButton::Left, MouseButton::Right] {
            assert_eq!(gesture(b, &[Vec2::new(1.0, 1.0); 2], false), (Vec3::ZERO, 0.0, true), "main qui tremble");
        }
        assert_eq!(gesture(MouseButton::Left, &pull, true).0, Vec3::ZERO, "on pose un batiment");
    }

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
