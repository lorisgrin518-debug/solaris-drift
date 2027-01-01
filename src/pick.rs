//! Ce que vise la souris, et le contour lumineux de ce qui est visé ou sélectionné.
use bevy::ecs::system::SystemParam;
use bevy::math::Affine3A;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::render::primitives::Aabb;
use bevy::render::render_resource::Face;
use bevy::utils::{HashMap, HashSet};

use crate::buildings::Building;
use crate::camera::RtsCamera;
use crate::colonists::{Colonist, ColonistRing};
use crate::fauna::PeacefulAnimal;
use crate::state::{ground_pos, height_at, AppScreen, SelectedKind, Selection};
use crate::world::{AlienNest, Monolith, ResourceNode};

pub struct PickPlugin;

impl Plugin for PickPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Aim>()
            .add_systems(Startup, make_looks)
            // Après Update : une pièce détruite dans l'image n'est plus là pour recevoir un contour
            .add_systems(PostUpdate, outline.before(TransformSystem::TransformPropagate));
    }
}

/// Sous la souris : le point du terrain, et l'objet du jeu s'il y en a un.
#[derive(Resource, Default)]
pub struct Aim {
    pub ground: Option<Vec3>,
    pub target: Option<SelectedKind>,
}

/// Marge autour des objets, pour qu'une tige ou un barreau reste facile à viser.
const MARGIN: f32 = 0.12;
/// Demi-largeur et hauteur d'un colon, puis d'un animal : leur corps articulé n'a pas de boîte fiable.
const PERSON: (f32, f32) = (0.42, 1.9);
const BEAST: (f32, f32) = (0.7, 1.3);
/// Au pied d'une plante, le sol compte encore comme la plante.
const PLANT_FOOT: f32 = 0.8;

#[derive(SystemParam)]
pub struct Targets<'w, 's> {
    parts: Query<'w, 's, (Entity, &'static Aabb, &'static GlobalTransform, &'static InheritedVisibility), (With<Mesh3d>, Without<SkinnedMesh>, Without<Outline>, Without<ColonistRing>)>,
    parents: Query<'w, 's, &'static Parent>,
    kinds: Query<'w, 's, (Option<&'static Colonist>, Has<Building>, Has<ResourceNode>, Has<AlienNest>, Has<Monolith>, Has<PeacefulAnimal>)>,
    crew: Query<'w, 's, (Entity, &'static Colonist, &'static Transform)>,
    animals: Query<'w, 's, (Entity, &'static Transform), With<PeacefulAnimal>>,
    buildings: Query<'w, 's, (Entity, &'static Building, &'static Transform)>,
    nodes: Query<'w, 's, (Entity, &'static Transform), With<ResourceNode>>,
}

impl Targets<'_, '_> {
    /// Objet du jeu auquel appartient cette pièce de modèle.
    fn owner(&self, part: Entity) -> Option<SelectedKind> {
        std::iter::once(part).chain(self.parents.iter_ancestors(part)).find_map(|e| {
            let (colonist, building, node, nest, monolith, animal) = self.kinds.get(e).ok()?;
            Some(match (building, node, nest, monolith, animal) {
                _ if colonist.is_some_and(|c| c.is_present()) => SelectedKind::Colonist(e),
                (true, ..) => SelectedKind::Building(e),
                (_, true, ..) => SelectedKind::Resource(e),
                (_, _, true, ..) => SelectedKind::Nest(e),
                (_, _, _, true, _) => SelectedKind::Monolith(e),
                (.., true) => SelectedKind::Animal(e),
                _ => return None,
            })
        })
    }

    /// Le premier objet touché par le rayon ; sinon celui dont l'emprise au sol contient le point visé.
    pub fn under(&self, ray: Ray3d, ground: Option<Vec3>) -> Option<SelectedKind> {
        let body = |at: Vec3, (half, tall): (f32, f32)| {
            ray_box(ray, &Affine3A::from_translation(at), Vec3::Y * tall / 2.0, Vec3::new(half, tall / 2.0, half))
        };
        let crew = self.crew.iter().filter(|(_, c, _)| c.is_present()).filter_map(|(e, _, t)| Some((body(t.translation, PERSON)?, SelectedKind::Colonist(e))));
        let animals = self.animals.iter().filter_map(|(e, t)| Some((body(t.translation, BEAST)?, SelectedKind::Animal(e))));
        let parts = self.parts.iter().filter(|(.., seen)| seen.get()).filter_map(|(e, aabb, tr, _)| {
            let t = ray_box(ray, &tr.affine(), aabb.center.into(), aabb.half_extents.into())?;
            Some((t, self.owner(e)?))
        });
        // Une dune cache ce qui est derrière elle
        let limit = ground.map_or(f32::MAX, |g| g.distance(ray.origin) + 1.0);
        let hit = crew.chain(animals).chain(parts).filter(|(t, _)| *t < limit).min_by(|a, b| a.0.total_cmp(&b.0));
        hit.map(|(_, kind)| kind).or_else(|| {
            let spot = ground?.xz();
            let sites = self.buildings.iter().map(|(e, b, t)| (t.translation.xz().distance(spot) - b.kind.radius(), SelectedKind::Building(e)));
            let plants = self.nodes.iter().map(|(e, t)| (t.translation.xz().distance(spot) - PLANT_FOOT, SelectedKind::Resource(e)));
            sites.chain(plants).filter(|(d, _)| *d < 0.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, kind)| kind)
        })
    }
}

/// Distance à laquelle le rayon entre dans une boîte orientée, élargie de `MARGIN`.
fn ray_box(ray: Ray3d, place: &Affine3A, center: Vec3, half: Vec3) -> Option<f32> {
    let scale = place.to_scale_rotation_translation().0.abs().max(Vec3::splat(1e-4));
    let inverse = place.inverse();
    let from = inverse.transform_point3(ray.origin) - center;
    let dir = inverse.transform_vector3(*ray.direction);
    let half = half + MARGIN / scale;
    let (a, b) = ((-half - from) / dir, (half - from) / dir);
    let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
    (near <= far && far > 0.0).then_some(near.max(0.0))
}

/// Point du vrai relief touché par le rayon.
pub fn ray_terrain(ray: Ray3d) -> Option<Vec3> {
    let above = |t: f32| {
        let p = ray.get_point(t);
        p.y - height_at(p.x, p.z)
    };
    let mut t = 0.0;
    while t < 400.0 {
        let gap = above(t);
        if gap <= 0.0 {
            let (mut low, mut high) = ((t - 2.0_f32).max(0.0), t);
            // Le pas précédent était au-dessus du sol : on resserre entre les deux
            while above(low) <= 0.0 && low > 0.0 {
                low = (low - 2.0).max(0.0);
            }
            for _ in 0..16 {
                let mid = (low + high) / 2.0;
                if above(mid) > 0.0 { low = mid } else { high = mid }
            }
            let p = ray.get_point(high);
            return Some(ground_pos(p.x, p.z, 0.0));
        }
        t += (gap * 0.5).clamp(0.2, 20.0);
    }
    None
}

pub fn take_aim(
    windows: Query<&Window>,
    cams: Query<(&Camera, &Transform), With<RtsCamera>>,
    ui: Query<&Interaction>,
    targets: Targets,
    sel: Res<Selection>,
    mut aim: ResMut<Aim>,
) {
    *aim = Aim::default();
    let (Ok(win), Ok((cam, tr))) = (windows.get_single(), cams.get_single()) else { return };
    let Some(ray) = win.cursor_position().and_then(|c| cam.viewport_to_world(&GlobalTransform::from(*tr), c).ok()) else { return };
    aim.ground = ray_terrain(ray);
    if sel.build_mode.is_none() && ui.iter().all(|i| *i == Interaction::None) {
        aim.target = targets.under(ray, aim.ground);
    }
}

// --- Contour lumineux ---

/// Coque un peu plus grande que la pièce, dont on ne voit que le bord.
#[derive(Component)]
pub struct Outline {
    root: Entity,
    part: Entity,
    chosen: bool,
}

#[derive(Resource)]
struct Looks {
    chosen: Handle<StandardMaterial>,
    hovered: Handle<StandardMaterial>,
}

/// Épaisseur du contour, en mètres ; plus fine sur un colon, qu'elle recouvrirait.
const THICK: f32 = 0.09;
const THIN: f32 = 0.03;

fn make_looks(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut look = |color: LinearRgba| {
        materials.add(StandardMaterial { base_color: color.into(), unlit: true, fog_enabled: false, cull_mode: Some(Face::Front), ..default() })
    };
    let (chosen, hovered) = (look(LinearRgba::rgb(0.0, 7.0, 9.0)), look(LinearRgba::rgb(5.0, 5.0, 5.0)));
    commands.insert_resource(Looks { chosen, hovered });
}

/// Gonfle un maillage. Les sommets confondus partent ensemble, sinon les arêtes vives s'ouvriraient.
fn swell(mesh: &Mesh, by: f32) -> Option<Mesh> {
    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let normals = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
    let key = |p: &[f32; 3]| p.map(|v| (v + 0.0).to_bits());
    let mut out: HashMap<[u32; 3], Vec3> = HashMap::new();
    for (p, n) in points.iter().zip(normals) {
        *out.entry(key(p)).or_default() += Vec3::from(*n);
    }
    let grown: Vec<[f32; 3]> = points
        .iter()
        .zip(normals)
        .map(|(p, n)| (Vec3::from(*p) + out[&key(p)].try_normalize().unwrap_or(Vec3::from(*n)) * by).to_array())
        .collect();
    Some(mesh.clone().with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, grown))
}

/// Attache un contour à ce qu'il entoure, qui a pu disparaître dans la même image (rocher épuisé, bête tuée).
fn attach(world: &mut World, part: Entity, hull: Entity) {
    if world.get_entity(part).is_ok() {
        world.entity_mut(part).add_child(hull);
    } else {
        world.despawn(hull);
    }
}

fn outline(
    mut commands: Commands,
    aim: Res<Aim>,
    sel: Res<Selection>,
    screen: Res<State<AppScreen>>,
    looks: Res<Looks>,
    binds: Res<Assets<SkinnedMeshInverseBindposes>>,
    mut meshes: ResMut<Assets<Mesh>>,
    drawn: Query<(Entity, &Outline)>,
    children: Query<&Children>,
    parts: Query<(&Mesh3d, &GlobalTransform, Option<&SkinnedMesh>), (Without<Outline>, Without<ColonistRing>)>,
    places: Query<&GlobalTransform>,
    people: Query<(), With<Colonist>>,
    mut grown: Local<HashMap<(AssetId<Mesh>, u32), Handle<Mesh>>>,
) {
    let mut wanted = Vec::new();
    if *screen.get() != AppScreen::MainMenu {
        wanted.extend(sel.selected.map(|k| (k.entity(), true)));
        wanted.extend(aim.target.filter(|k| Some(*k) != sel.selected).map(|k| (k.entity(), false)));
    }
    let mut done = HashSet::new();
    for (e, o) in &drawn {
        if wanted.contains(&(o.root, o.chosen)) {
            done.insert(o.part);
        } else {
            commands.entity(e).despawn();
        }
    }
    for (root, chosen) in wanted {
        for part in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((mesh, place, skin)) = parts.get(part) else { continue };
            if done.contains(&part) {
                continue;
            }
            // Un corps articulé suit ses os, pas sa propre position
            let place = skin
                .and_then(|s| Some(places.get(*s.joints.first()?).ok()?.affine() * Affine3A::from_mat4(*binds.get(&s.inverse_bindposes)?.first()?)))
                .unwrap_or(place.affine());
            let scale = place.to_scale_rotation_translation().0.abs().max_element().max(1e-4);
            let by = if people.contains(root) { THIN } else { THICK } / scale;
            let key = (mesh.id(), by.to_bits());
            if !grown.contains_key(&key) {
                let Some(hull) = meshes.get(mesh.id()).and_then(|m| swell(m, by)) else { continue };
                grown.insert(key, meshes.add(hull));
            }
            let look = if chosen { &looks.chosen } else { &looks.hovered };
            let mut hull = commands.spawn((Outline { root, part, chosen }, Mesh3d(grown[&key].clone()), MeshMaterial3d(look.clone()), NotShadowCaster));
            if let Some(s) = skin {
                hull.insert(s.clone());
            }
            let hull = hull.id();
            commands.queue(move |world: &mut World| attach(world, part, hull));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::BuildingType;

    fn looking_at(from: Vec3, to: Vec3) -> Ray3d {
        Ray3d::new(from, Dir3::new(to - from).unwrap())
    }

    #[test]
    fn an_outline_survives_the_loss_of_what_it_surrounds() {
        let mut world = World::new();
        let (rock, hull, late) = (world.spawn_empty().id(), world.spawn_empty().id(), world.spawn_empty().id());
        attach(&mut world, rock, hull);
        assert_eq!(world.get::<Parent>(hull).map(|p| p.get()), Some(rock));
        world.entity_mut(rock).despawn_recursive();
        attach(&mut world, rock, late);
        assert!(world.get_entity(late).is_err());
    }

    /// Renvoie ce que vise une caméra posée en hauteur, sur la tête, le corps et à côté d'un colon.
    #[test]
    fn a_click_lands_on_what_is_drawn_under_the_mouse() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let feet = ground_pos(6.0, 9.0, 0.0);
        let teo = world.spawn((Colonist::new("Teo", "Eclaireur", feet), Transform::from_translation(feet))).id();
        // Un mur juste derrière lui : c'est le sol plat d'autrefois que touchait le rayon
        let back = ground_pos(6.0, 7.0, 0.0);
        let wall = world.spawn((Building::built(BuildingType::Wall), Transform::from_translation(back))).id();
        world
            .spawn((Mesh3d::default(), Aabb::from_min_max(Vec3::new(-1.6, 0.0, -0.2), Vec3::new(1.6, 2.0, 0.2)), GlobalTransform::from_translation(back), InheritedVisibility::VISIBLE))
            .set_parent(wall);
        let eye = feet + Vec3::new(0.0, 22.0, 22.0);
        let mut aim = |at: Vec3| {
            let ray = looking_at(eye, at);
            world.run_system_once(move |t: Targets| t.under(ray, ray_terrain(ray))).unwrap()
        };
        for height in [0.2, 0.9, 1.7] {
            assert_eq!(aim(feet + Vec3::Y * height), Some(SelectedKind::Colonist(teo)), "hauteur {height}");
        }
        assert_eq!(aim(feet + Vec3::new(1.2, 0.9, 0.0)), Some(SelectedKind::Building(wall)), "a cote de lui, le mur");
        assert_eq!(aim(feet + Vec3::new(0.0, 0.0, 1.5)), None, "sous ses pieds, le sable");
    }

    #[test]
    fn the_ray_stops_on_the_real_ground() {
        for (x, z) in [(0.0, 0.0), (25.0, -18.0), (-40.0, 33.0)] {
            let spot = ground_pos(x, z, 0.0);
            let hit = ray_terrain(looking_at(spot + Vec3::new(4.0, 30.0, 12.0), spot)).unwrap();
            assert!(hit.distance(spot) < 0.05, "{hit} au lieu de {spot}");
        }
        assert!(ray_terrain(Ray3d::new(Vec3::Y * 20.0, Dir3::Y)).is_none());
    }

    #[test]
    fn a_swollen_box_stays_closed() {
        let hull = swell(&Cuboid::new(2.0, 2.0, 2.0).into(), 0.3).unwrap();
        let points = hull.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let corners: HashSet<_> = points.iter().map(|p| p.map(|v| (v * 1000.0).round() as i32)).collect();
        assert_eq!(corners.len(), 8, "les trois faces d'un coin restent jointes");
        assert!(points.iter().all(|p| p.iter().all(|v| v.abs() > 1.1)));
    }
}
