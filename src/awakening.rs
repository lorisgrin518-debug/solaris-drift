//! Le Réveil de Khepri : la jauge de Vie, et le désert qui verdit autour du camp et de l'oasis.
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::VertexAttributeValues;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::buildings::{BuildStatus, Building};
use crate::colonists::Colonist;
use crate::food::Field;
use crate::map::MapLayout;
use crate::models::BuildingModels;
use crate::mood::Cause;
use crate::state::{ground_pos, AppScreen, BuildingType, ColonyState, TriggerRaidEvent, MAP_HALF};
use crate::world::{spawn_node, AlienNest, GroundDeco, ResourceNode, Scenery, SharedMaterials};

pub struct AwakeningPlugin;

impl Plugin for AwakeningPlugin {
    fn build(&self, app: &mut App) {
        let playing = (gain_life, stage_raid, regrow_plants, cheer_crew).chain().run_if(in_state(AppScreen::Playing));
        app.add_systems(Update, (playing, show_life).chain());
    }
}

/// Palier du Réveil : Vie à atteindre, annonce, bonus et taille de l'assaut qu'il provoque.
struct Stage {
    life: f32,
    news: &'static str,
    bonus: &'static str,
    raid: usize,
}

const STAGES: [Stage; 4] = [
    Stage { life: 25.0, news: "Khepri s'eveille : les plantes sauvages repoussent.", bonus: "A 25% : les plantes repoussent", raid: 6 },
    Stage { life: 50.0, news: "Khepri respire : champs plus rapides, troupeaux plus grands.", bonus: "A 50% : champs et troupeaux", raid: 9 },
    Stage { life: 75.0, news: "Khepri refleurit : moins de chaleur, meilleur moral.", bonus: "A 75% : fraicheur et moral", raid: 12 },
    Stage { life: 100.0, news: "Khepri est vivante : la vallee est verte.", bonus: "A 100% : la vallee verte", raid: 16 },
];
/// Heures laissées au joueur pour se préparer à un assaut de palier.
const RAID_WARNING_HOURS: f32 = 4.0;
/// Heures entre deux repousses de plantes sauvages.
const REGROW_HOURS: f32 = 6.0;

/// Les champs poussent plus vite dès 50 % de Vie.
pub fn field_bonus(life: f32) -> f32 {
    if life >= STAGES[1].life { 1.3 } else { 1.0 }
}

/// Animaux supplémentaires dès 50 % de Vie.
pub fn herd_bonus(life: f32) -> usize {
    if life >= STAGES[1].life { 3 } else { 0 }
}

/// Degrés perdus en pleine journée à partir de 75 % de Vie : par ciel dégagé, on ne souffre plus de la chaleur.
pub fn cooling(life: f32) -> f32 {
    if life >= STAGES[2].life { 9.0 } else { 0.0 }
}

/// Ce que le prochain palier apportera.
pub fn next_bonus(life: f32) -> &'static str {
    STAGES.iter().find(|s| life < s.life).map_or("La vallee est verte", |s| s.bonus)
}
/// Vie perdue par unité de plante sauvage arrachée.
pub const WILD_PLANT_COST: f32 = 0.012;
/// Le sol reste mort autour d'un nid actif.
const NEST_BLIGHT: f32 = 13.0;
const SPROUTS: usize = 2600;

/// Vie gagnée par heure de jeu, en points de pourcentage.
fn life_rate(condensers: f32, crops: f32, monoliths: u32, nests: usize) -> f32 {
    condensers * 0.05 + crops * 0.08 + monoliths as f32 * 0.10 - nests as f32 * 0.015
}

fn gain_life(time: Res<Time>, mut state: ResMut<ColonyState>, buildings: Query<(&Building, Option<&Field>)>, nests: Query<&AlienNest>) {
    if state.paused {
        return;
    }
    let (mut condensers, mut crops) = (0.0, 0.0);
    for (b, field) in &buildings {
        if b.status != BuildStatus::Built {
            continue;
        }
        match b.kind {
            BuildingType::Condenser => condensers += b.efficiency(),
            BuildingType::Farm => crops += 0.5 * b.efficiency(),
            _ if field.is_some_and(Field::planted) => crops += b.efficiency(),
            _ => {}
        }
    }
    let rate = life_rate(condensers, crops, state.monoliths_active, nests.iter().filter(|n| n.alive).count());
    state.life_rate = rate;
    state.life = (state.life + rate * time.delta_secs() * state.speed / 10.0).clamp(0.0, 100.0);
    if let Some(stage) = STAGES.get(state.life_stage).filter(|s| state.life >= s.life) {
        state.life_stage += 1;
        state.log(stage.news);
        // Chaque palier n'est attaqué qu'une fois, même si la Vie redescend ; sans nid, personne ne vient
        if nests.iter().any(|n| n.alive) {
            state.stage_raid = Some((RAID_WARNING_HOURS, stage.raid));
            state.log(format!("Les nids s'agitent : gros assaut dans {RAID_WARNING_HOURS:.0}h !"));
        }
    }
}

/// Déclenche l'assaut de palier annoncé, s'il reste un nid pour l'envoyer.
fn stage_raid(time: Res<Time>, mut state: ResMut<ColonyState>, nests: Query<&AlienNest>, mut raids: EventWriter<TriggerRaidEvent>) {
    let Some((hours, size)) = state.stage_raid.filter(|_| !state.paused) else { return };
    if nests.iter().all(|n| !n.alive) {
        state.stage_raid = None;
        state.log("Plus un nid actif : l'assaut n'aura pas lieu.");
        return;
    }
    let left = hours - time.delta_secs() * state.speed / 10.0;
    state.stage_raid = (left > 0.0).then_some((left, size));
    if left <= 0.0 {
        raids.send(TriggerRaidEvent { size, label: "ASSAUT DU REVEIL".into() });
    }
}

/// Dès 25 % de Vie, les plantes cueillies repoussent une à une là où elles vivaient.
fn regrow_plants(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    shared: Res<SharedMaterials>,
    layout: Res<MapLayout>,
    nodes: Query<&Transform, With<ResourceNode>>,
    sites: Query<&Transform, With<Building>>,
) {
    if state.paused || state.life < STAGES[0].life {
        return;
    }
    state.regrow_timer += time.delta_secs() * state.speed / 10.0;
    if state.regrow_timer < REGROW_HOURS {
        return;
    }
    state.regrow_timer = 0.0;
    let near = |t: &Transform, at: Vec2, d: f32| t.translation.xz().distance(at) < d;
    let bare: Vec<usize> = layout
        .deposits
        .iter()
        .enumerate()
        .filter(|(_, d)| d.kind.is_plant() && !nodes.iter().any(|t| near(t, d.pos, 0.1)) && !sites.iter().any(|t| near(t, d.pos, 3.2)))
        .map(|(i, _)| i)
        .collect();
    if !bare.is_empty() {
        // Non marquée : c'est au joueur de décider de la cueillir à nouveau
        spawn_node(&mut commands, &shared.models, &layout, bare[rand::thread_rng().gen_range(0..bare.len())], false);
    }
}

/// Dès 75 % de Vie, la verdure réjouit tout l'équipage.
fn cheer_crew(time: Res<Time>, state: Res<ColonyState>, mut wait: Local<f32>, mut crew: Query<&mut Colonist>) {
    if state.paused || state.life < STAGES[2].life {
        return;
    }
    *wait -= time.delta_secs() * state.speed / 10.0;
    if *wait <= 0.0 {
        *wait = 1.0;
        for mut c in &mut crew {
            c.mood.remember(Cause::GreenValley);
        }
    }
}

/// Le ciel se dégage pendant la seconde moitié du Réveil (0 : poussière, 1 : ciel clair).
pub fn clear_sky(life: f32) -> f32 {
    ((life - 45.0) / 45.0).clamp(0.0, 1.0)
}

/// L'oasis grandit à partir de 45 % : 0 au départ, 1 quand sa cuvette est pleine.
pub fn oasis_growth(life: f32) -> f32 {
    ((life - 45.0) / 35.0).clamp(0.0, 1.0)
}

/// Distance que la verdure doit parcourir depuis le camp ou l'oasis, avec une lisière irrégulière.
fn remoteness(at: Vec2, oasis: Vec2) -> f32 {
    let wave = (at.x * 0.11 + at.y * 0.07).sin() + (at.y * 0.13 - at.x * 0.05 + 1.7).sin() + 0.6 * (at.x * 0.31 + 0.9).sin() * (at.y * 0.27).cos();
    at.length().min(at.distance(oasis) - 3.0) + wave * 3.2
}

/// Avancée de la verdure pour une Vie donnée.
fn reach(life: f32) -> f32 {
    life * 1.26 - 6.0
}

/// 0 : sable nu, 1 : prairie.
fn greenness(remote: f32, life: f32) -> f32 {
    ((reach(life) - remote) / 14.0).clamp(0.0, 1.0)
}

/// Vie nécessaire pour qu'une plante sorte de terre à cet endroit.
fn life_needed(remote: f32, delay: f32) -> f32 {
    ((remote + 13.0) / 1.26 + delay).clamp(4.0, 95.0)
}

/// Terrain : couleurs du désert et éloignement de chaque sommet.
#[derive(Component)]
pub struct Ground {
    desert: Vec<[f32; 4]>,
    remote: Vec<f32>,
    /// Les pentes raides restent rocheuses.
    soil: Vec<f32>,
}

impl Ground {
    pub fn new(mesh: &Mesh, oasis: Vec2) -> Option<Self> {
        let (Some(VertexAttributeValues::Float32x4(colors)), Some(VertexAttributeValues::Float32x3(at)), Some(VertexAttributeValues::Float32x3(normals))) =
            (mesh.attribute(Mesh::ATTRIBUTE_COLOR), mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_NORMAL))
        else {
            return None;
        };
        Some(Self {
            desert: colors.clone(),
            remote: at.iter().map(|p| remoteness(Vec2::new(p[0], p[2]), oasis)).collect(),
            soil: normals.iter().map(|n| 1.0 - ((1.0 - n[1] - 0.05) * 7.0).clamp(0.0, 0.8)).collect(),
        })
    }
}

/// Plante du Réveil : elle sort de terre quand la Vie atteint `need`.
#[derive(Component)]
pub struct Sprout {
    need: f32,
    size: f32,
}

/// Touffe sèche qui verdit quand la prairie l'atteint.
#[derive(Component)]
pub struct DryTuft {
    pub dry: (Mesh3d, MeshMaterial3d<StandardMaterial>),
    pub green: (Mesh3d, MeshMaterial3d<StandardMaterial>),
}

/// Prépare toutes les plantes du Réveil, invisibles tant que la Vie est trop basse.
pub fn plant_sprouts(commands: &mut Commands, models: &BuildingModels, layout: &MapLayout) {
    let mut rng = StdRng::seed_from_u64(layout.seed ^ 77_177);
    let oasis = layout.relief.oasis;
    for i in 0..SPROUTS {
        let at = Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU)) * (MAP_HALF - 8.0) * rng.gen_range(0.04f32..1.0).powf(0.62);
        // Modèle, retard sur l'herbe, taille
        let (name, delay, size) = match i % 25 {
            0 => ("palmier2", 24.0, rng.gen_range(0.32..0.62)),
            1 | 2 => ("buisson1", 12.0, rng.gen_range(0.7..1.3)),
            3..=5 => ("fleurs1", 20.0, rng.gen_range(0.8..1.3)),
            6 | 7 => ("fleurs2", 22.0, rng.gen_range(0.8..1.3)),
            8..=11 => ("herbe2", 3.0, rng.gen_range(0.8..1.4)),
            _ => ("prairie1", 0.0, rng.gen_range(0.9..1.7)),
        };
        let blocked = at.distance(oasis) < 8.4
            || at.distance(layout.wreck) < 6.0
            || layout.mesas.iter().any(|m| m.pos.distance(at) < m.radius + 1.0)
            || layout.monoliths.iter().any(|(_, p)| p.distance(at) < 3.6)
            || layout.deposits.iter().any(|d| d.pos.distance(at) < 1.6);
        if blocked {
            continue;
        }
        let sprout = Sprout { need: life_needed(remoteness(at, oasis), delay), size };
        let place = Transform::from_translation(ground_pos(at.x, at.y, -0.03)).with_rotation(Quat::from_rotation_y(rng.gen_range(0.0..6.28)));
        for (mesh, mat, _) in models.decor(name) {
            let mut plant = commands.spawn((Scenery, GroundDeco, Sprout { ..sprout }, mesh, mat, place, Visibility::Hidden));
            if delay < 10.0 {
                plant.insert(NotShadowCaster);
            }
        }
    }
}

/// Dernier état affiché : Vie, et nids actifs.
#[derive(Default)]
struct Shown(Option<(f32, usize)>);

/// Accorde le sol et les plantes à la Vie, par petits pas pour ne pas tout recalculer à chaque image.
#[allow(clippy::type_complexity)]
fn show_life(
    state: Res<ColonyState>,
    mut shown: Local<Shown>,
    mut meshes: ResMut<Assets<Mesh>>,
    layout: Res<MapLayout>,
    fresh: Query<(), Or<(Added<Ground>, Added<Building>)>>,
    grounds: Query<(&Mesh3d, &Ground), Without<DryTuft>>,
    nests: Query<(&AlienNest, &Transform), Without<Sprout>>,
    sites: Query<&Transform, (With<Building>, Without<Sprout>)>,
    mut sprouts: Query<(&Sprout, &mut Transform, &mut Visibility)>,
    mut tufts: Query<(&DryTuft, &Transform, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>), Without<Sprout>>,
) {
    let life = state.life;
    let active: Vec<Vec2> = nests.iter().filter(|(n, _)| n.alive).map(|(_, t)| t.translation.xz()).collect();
    let same = shown.0.is_some_and(|(l, n)| (l - life).abs() < 0.4 && n == active.len());
    if same && fresh.is_empty() {
        return;
    }
    shown.0 = Some((life, active.len()));
    let healthy = |at: Vec2| active.iter().map(|n| ((n.distance(at) - 5.0) / (NEST_BLIGHT - 5.0)).clamp(0.0, 1.0)).fold(1.0, f32::min);

    for (mesh, ground) in &grounds {
        let Some(mesh) = meshes.get_mut(&mesh.0) else { continue };
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { continue };
        let (earth, meadow, bright) = (Vec3::new(0.40, 0.27, 0.13), Vec3::new(0.07, 0.19, 0.035), Vec3::new(0.17, 0.30, 0.06));
        let colors: Vec<[f32; 4]> = at
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let desert = ground.desert[i];
                let g = greenness(ground.remote[i], life);
                if g <= 0.0 {
                    return desert;
                }
                let g = g * healthy(Vec2::new(p[0], p[2])) * ground.soil[i];
                let patch = 0.5 + 0.5 * ((p[0] * 0.37).sin() * (p[2] * 0.41 + 0.8).sin());
                let c = Vec3::new(desert[0], desert[1], desert[2])
                    .lerp(earth, (g * 2.0).min(1.0) * 0.65)
                    .lerp(meadow.lerp(bright, patch), (g * 1.6 - 0.6).max(0.0) * 0.88);
                [c.x, c.y, c.z, desert[3]]
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }

    for (sprout, mut tr, mut vis) in &mut sprouts {
        let at = tr.translation.xz();
        let grown = ((life - sprout.need) / 5.0).clamp(0.0, 1.0);
        let free = grown > 0.0 && healthy(at) > 0.5 && sites.iter().all(|s| s.translation.xz().distance(at) >= 2.9);
        vis.set_if_neq(if free { Visibility::Inherited } else { Visibility::Hidden });
        if free {
            tr.scale = Vec3::splat(sprout.size * (0.25 + 0.75 * grown));
        }
    }

    for (tuft, tr, mut mesh, mut mat) in &mut tufts {
        let at = tr.translation.xz();
        let green = greenness(remoteness(at, layout.relief.oasis), life) * healthy(at) > 0.4;
        let look = if green { &tuft.green } else { &tuft.dry };
        if mesh.0 != look.0 .0 {
            (*mesh, *mat) = look.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_farming_colony_wakes_the_planet_and_a_camp_alone_does_not() {
        // Points de Vie par jour de 24 h
        let day = |c: f32, f: f32, m: u32, n: usize| life_rate(c, f, m, n) * 24.0;
        assert!(day(1.0, 0.0, 0, 3) < 1.0);
        assert!(day(0.0, 0.0, 0, 3) < 0.0);
        let village = day(4.0, 4.0, 1, 3);
        assert!((10.0..20.0).contains(&village), "{village}");
    }

    #[test]
    fn green_spreads_from_the_camp_and_covers_the_valley_at_the_end() {
        let oasis = Vec2::new(22.0, 0.0);
        let green = |x: f32, z: f32, life: f32| greenness(remoteness(Vec2::new(x, z), oasis), life);
        for (x, z) in [(0.0, 0.0), (22.0, 0.0), (-40.0, 30.0), (0.0, -95.0)] {
            assert_eq!(green(x, z, 0.0), 0.0);
            assert!(green(x, z, 100.0) > 0.5, "{x} {z}");
        }
        assert!(green(0.0, 4.0, 25.0) > 0.5);
        assert_eq!(green(0.0, -70.0, 25.0), 0.0);
        assert!(life_needed(200.0, 30.0) < 100.0);
    }
}
