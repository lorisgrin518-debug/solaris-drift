//! Vivres : champs à semer et à récolter, plats de la cuisine et gibier.
use bevy::prelude::*;

use crate::buildings::{BuildStatus, Building};
use crate::props::{rock_mesh, tuft_mesh};
use crate::research::{Research, Species};
use crate::state::{AppScreen, ColonyState};
use crate::world::SharedMaterials;

pub struct FoodPlugin;

impl Plugin for FoodPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (grow_fields, sync_field_plants).chain().run_if(in_state(AppScreen::Playing)));
    }
}

// ==================== CHAMPS ====================

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Crop {
    Cactus,
    Gourd,
    Ember,
    Aloe,
    Lily,
}

impl Crop {
    pub const ALL: [Self; 5] = [Self::Cactus, Self::Gourd, Self::Ember, Self::Aloe, Self::Lily];

    /// Espèce à étudier avant de pouvoir la semer.
    fn species(self) -> Option<Species> {
        match self {
            Self::Cactus => None,
            Self::Gourd => Some(Species::Gourd),
            Self::Ember => Some(Species::Ember),
            Self::Aloe => Some(Species::Aloe),
            Self::Lily => Some(Species::Lily),
        }
    }

    pub fn unlocked(self, research: &Research) -> bool {
        self.species().map_or(true, |s| research.knows(s))
    }

    pub fn name(self) -> &'static str {
        self.species().map_or("Cactus d'oasis", |s| s.real_name())
    }

    /// Heures de pousse dans un champ en bon état.
    fn hours(self) -> f32 {
        match self {
            Self::Cactus => 20.0,
            Self::Gourd => 24.0,
            Self::Ember => 30.0,
            Self::Aloe => 40.0,
            Self::Lily => 30.0,
        }
    }

    pub fn yield_label(self) -> &'static str {
        match self {
            Self::Cactus => "9 rations",
            Self::Gourd => "20 eau",
            Self::Ember => "17 rations",
            Self::Aloe => "2 kits medicaux",
            Self::Lily => "-15% Resonance",
        }
    }

    fn harvest(self, state: &mut ColonyState) {
        match self {
            Self::Cactus => state.food += 9.0,
            Self::Gourd => state.water += 20.0,
            Self::Ember => state.food += 17.0,
            Self::Aloe => state.meds += 2,
            Self::Lily => state.resonance = (state.resonance - 15.0).max(0.0),
        }
    }
}

/// Eau versée à chaque semis, et réserve que l'équipage garde pour boire.
const SOW_WATER: f32 = 5.0;
const WATER_RESERVE: f32 = 15.0;

/// Champ : `crop` est la culture voulue, `planted` celle qui pousse vraiment.
#[derive(Component, Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Field {
    pub crop: Crop,
    planted: Option<Crop>,
    growth: f32,
}

impl Default for Field {
    fn default() -> Self {
        Self { crop: Crop::Cactus, planted: None, growth: 0.0 }
    }
}

impl Field {
    pub fn ripe(&self) -> bool {
        self.planted.is_some() && self.growth >= 1.0
    }

    /// Un colon a-t-il quelque chose à y faire ?
    pub fn needs_work(&self, state: &ColonyState) -> bool {
        self.ripe() || (self.planted.is_none() && state.water >= SOW_WATER + WATER_RESERVE)
    }

    /// Récolte le champ mûr, ou le sème s'il est nu.
    pub fn work(&mut self, state: &mut ColonyState) {
        if self.ripe() {
            if let Some(crop) = self.planted.take() {
                crop.harvest(state);
                state.harvested_count += 1;
                state.log(format!("Champ recolte : {} ({}).", crop.name(), crop.yield_label()));
            }
        } else if self.planted.is_none() && self.needs_work(state) {
            state.water -= SOW_WATER;
            self.planted = Some(self.crop);
        }
        self.growth = if self.planted.is_some() { self.growth.min(1.0) } else { 0.0 };
    }

    fn grow(&mut self, hours: f32) {
        if let Some(crop) = self.planted {
            self.growth = (self.growth + hours / crop.hours()).min(1.0);
        }
    }

    pub fn describe(&self) -> String {
        let now = match self.planted {
            None => "A semer (5 eau)".to_string(),
            Some(c) if self.ripe() => format!("{} : mur, a recolter", c.name()),
            Some(c) => format!("{} : pousse {:.0}%", c.name(), self.growth * 100.0),
        };
        format!(
            "\n\n{now}\nSemis choisi : {} ({} en {:.0}h)\nEtudiez d'autres plantes pour les semer ici.",
            self.crop.name(), self.crop.yield_label(), self.crop.hours()
        )
    }
}

fn grow_fields(time: Res<Time>, state: Res<ColonyState>, mut fields: Query<(&mut Field, &Building)>) {
    if state.paused {
        return;
    }
    let hours = time.delta_secs() * state.speed / 10.0;
    for (mut field, b) in &mut fields {
        if b.status == BuildStatus::Ruined {
            (field.planted, field.growth) = (None, 0.0);
        } else {
            field.grow(hours * b.efficiency() * state.research.farm());
        }
    }
}

/// Plant visible dans un champ, dont la taille suit la pousse.
#[derive(Component)]
struct FieldPlant {
    field: Entity,
    crop: Crop,
}

fn sync_field_plants(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    shared: Res<SharedMaterials>,
    fields: Query<(Entity, &Field)>,
    mut plants: Query<(Entity, &FieldPlant, &mut Transform)>,
) {
    let mut shown: Vec<(Entity, Crop)> = Vec::new();
    for (e, plant, mut tr) in &mut plants {
        match fields.get(plant.field) {
            Ok((_, field)) if field.planted == Some(plant.crop) => {
                shown.push((plant.field, plant.crop));
                tr.scale = Vec3::splat(0.2 + 0.8 * field.growth);
            }
            _ => commands.entity(e).despawn_recursive(),
        }
    }
    for (field_ent, field) in &fields {
        let Some(crop) = field.planted.filter(|c| !shown.contains(&(field_ent, *c))) else { continue };
        let parts = crop_parts(crop, &mut meshes, &shared);
        commands.entity(field_ent).with_children(|f| {
            for i in 0..12 {
                let (row, col) = (i / 4, i % 4);
                f.spawn((
                    FieldPlant { field: field_ent, crop },
                    Transform::from_xyz(-1.5 + col as f32, 0.42, -1.15 + row as f32 * 1.15)
                        .with_rotation(Quat::from_rotation_y(i as f32 * 1.9))
                        .with_scale(Vec3::splat(0.2)),
                    Visibility::default(),
                ))
                .with_children(|p| {
                    for (mesh, mat, tr) in &parts {
                        p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), *tr));
                    }
                });
            }
        });
    }
}

type Part = (Handle<Mesh>, Handle<StandardMaterial>, Transform);

fn crop_parts(crop: Crop, meshes: &mut Assets<Mesh>, s: &SharedMaterials) -> Vec<Part> {
    let at = Transform::from_xyz;
    match crop {
        Crop::Cactus => vec![
            (meshes.add(Capsule3d::new(0.16, 0.6)), s.cactus.clone(), at(0.0, 0.4, 0.0)),
            (meshes.add(Capsule3d::new(0.09, 0.25)), s.cactus.clone(), at(0.24, 0.55, 0.0)),
            (meshes.add(Sphere::new(0.08)), s.red.clone(), at(0.0, 0.88, 0.0)),
        ],
        Crop::Gourd => vec![
            (meshes.add(Sphere::new(0.28)), s.gourd.clone(), at(0.0, 0.22, 0.0)),
            (meshes.add(tuft_mesh(7, 0.36, 0.3, 3)), s.plant.clone(), at(0.0, 0.42, 0.0)),
        ],
        Crop::Ember => {
            let mut parts = vec![(meshes.add(rock_mesh(0.32, 5)), s.palm_leaf.clone(), at(0.0, 0.3, 0.0))];
            let berry = meshes.add(Sphere::new(0.07));
            parts.extend((0..6).map(|i| {
                let a = i as f32 * 1.05;
                (berry.clone(), s.berry.clone(), at(a.cos() * 0.3, 0.32 + (i % 3) as f32 * 0.1, a.sin() * 0.3))
            }));
            parts
        }
        Crop::Aloe => {
            let leaf = meshes.add(Cone::new(0.07, 0.6));
            (0..8)
                .map(|i| {
                    let rot = Quat::from_rotation_y(i as f32 * 0.8) * Quat::from_rotation_z(if i < 5 { -0.9 } else { -0.35 });
                    (leaf.clone(), s.aloe.clone(), Transform::from_translation(rot * Vec3::Y * 0.3).with_rotation(rot))
                })
                .collect()
        }
        Crop::Lily => {
            let petal = meshes.add(Cone::new(0.09, 0.4));
            let mut parts = vec![(meshes.add(Cylinder::new(0.03, 0.7)), s.plant.clone(), at(0.0, 0.35, 0.0))];
            parts.extend((0..6).map(|i| {
                let rot = Quat::from_rotation_y(i as f32 * 1.047) * Quat::from_rotation_z(-0.95);
                (petal.clone(), s.petal.clone(), Transform::from_translation(Vec3::Y * 0.7 + rot * Vec3::Y * 0.2).with_rotation(rot))
            }));
            parts
        }
    }
}

// ==================== CUISINE ====================

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Dish {
    Flatbread,
    Grill,
    Soup,
    Stew,
}

impl Dish {
    pub const ALL: [Self; 4] = [Self::Flatbread, Self::Grill, Self::Soup, Self::Stew];

    pub fn name(self) -> &'static str {
        match self {
            Self::Flatbread => "Galette de cactus",
            Self::Grill => "Grillade",
            Self::Soup => "Soupe fraiche",
            Self::Stew => "Ragout des dunes",
        }
    }

    pub fn recipe_label(self) -> &'static str {
        match self {
            Self::Flatbread => "4 rations : moral +5",
            Self::Grill => "2 viandes : moral +6",
            Self::Soup => "3 rations, 4 eau : moral +5, soif",
            Self::Stew => "4 rations, 3 viandes (x2) : moral +9",
        }
    }

    /// Ingrédients (rations, viande, eau) et nombre de parts.
    fn recipe(self) -> ((f32, f32, f32), u32) {
        match self {
            Self::Flatbread => ((4.0, 0.0, 0.0), 1),
            Self::Grill => ((0.0, 2.0, 0.0), 1),
            Self::Soup => ((3.0, 0.0, 4.0), 1),
            Self::Stew => ((4.0, 3.0, 0.0), 2),
        }
    }

    /// Faim et soif calmées par une part.
    pub fn nutrition(self) -> (f32, f32) {
        match self {
            Self::Flatbread => (80.0, 0.0),
            Self::Grill => (75.0, 0.0),
            Self::Soup => (65.0, 35.0),
            Self::Stew => (95.0, 0.0),
        }
    }

    /// Moral gagné : moitié moins si l'on remange la même chose.
    pub fn morale(self, last: Option<Dish>) -> f32 {
        let full = match self {
            Self::Flatbread | Self::Soup => 5.0,
            Self::Grill => 6.0,
            Self::Stew => 9.0,
        };
        if last == Some(self) { full * 0.5 } else { full }
    }
}

/// Quantité maximale réglable pour chaque plat.
const MAX_GOAL: u32 = 12;

/// Repas prêts et quantité de chaque plat que l'équipage doit garder en stock.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pantry {
    ready: [u32; 4],
    goals: [u32; 4],
}

impl Default for Pantry {
    fn default() -> Self {
        Self { ready: [4, 0, 0, 0], goals: [2, 2, 2, 4] }
    }
}

impl Pantry {
    #[cfg(test)]
    pub fn empty() -> Self {
        Self { ready: [0; 4], ..default() }
    }

    pub fn total(&self) -> u32 {
        self.ready.iter().sum()
    }

    pub fn ready(&self, dish: Dish) -> u32 {
        self.ready[dish as usize]
    }

    pub fn goal(&self, dish: Dish) -> u32 {
        self.goals[dish as usize]
    }

    pub fn add(&mut self, dish: Dish, count: u32) {
        self.ready[dish as usize] += count;
    }

    pub fn change_goal(&mut self, dish: Dish, more: bool) {
        let goal = &mut self.goals[dish as usize];
        *goal = if more { (*goal + 1).min(MAX_GOAL) } else { goal.saturating_sub(1) };
    }

    /// Sert le plat qui fait le plus plaisir à ce colon.
    pub fn serve(&mut self, last: Option<Dish>) -> Option<Dish> {
        let dish = Dish::ALL
            .into_iter()
            .filter(|d| self.ready(*d) > 0)
            .max_by(|a, b| a.morale(last).total_cmp(&b.morale(last)))?;
        self.ready[dish as usize] -= 1;
        Some(dish)
    }
}

/// Plat à cuisiner : le plus en retard sur son objectif parmi ceux dont on a les ingrédients.
pub fn next_dish(state: &ColonyState) -> Option<Dish> {
    let p = &state.pantry;
    Dish::ALL
        .into_iter()
        .filter(|d| {
            let ((food, meat, water), _) = d.recipe();
            let water_ok = water == 0.0 || state.water >= water + WATER_RESERVE;
            p.ready(*d) < p.goal(*d) && state.food >= food && state.meat >= meat && water_ok
        })
        .min_by(|a, b| {
            let ratio = |d: &Dish| p.ready(*d) as f32 / p.goal(*d) as f32;
            ratio(a).total_cmp(&ratio(b))
        })
}

pub fn cook(state: &mut ColonyState) -> Option<Dish> {
    let dish = next_dish(state)?;
    let ((food, meat, water), portions) = dish.recipe();
    state.food -= food;
    state.meat -= meat;
    state.water -= water;
    state.pantry.add(dish, portions);
    Some(dish)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::research::research_knowing;

    #[test]
    fn a_field_is_sown_grows_and_is_harvested() {
        let mut state = ColonyState { water: 25.0, food: 0.0, ..default() };
        let mut f = Field::default();
        assert!(f.needs_work(&state) && !f.ripe());
        f.work(&mut state);
        assert_eq!(state.water, 20.0);
        assert!(!f.needs_work(&state), "rien a faire pendant la pousse");
        f.grow(10.0);
        assert!(!f.ripe());
        // Changer de semis ne détruit pas la culture en place
        f.crop = Crop::Gourd;
        f.grow(10.5);
        assert!(f.ripe());
        f.work(&mut state);
        assert_eq!((state.food, state.water), (9.0, 20.0));
        f.work(&mut state);
        assert_eq!(f.planted, Some(Crop::Gourd));
        assert_eq!(f.growth, 0.0);
        // L'eau à boire est gardée
        state.water = 16.0;
        assert!(!Field::default().needs_work(&state));
    }

    #[test]
    fn only_studied_plants_can_be_sown() {
        let r = research_knowing(&[Species::Aloe]);
        let usable: Vec<_> = Crop::ALL.into_iter().filter(|c| c.unlocked(&r)).collect();
        assert_eq!(usable, [Crop::Cactus, Crop::Aloe]);
    }

    #[test]
    fn the_kitchen_fills_the_goals_with_what_it_has() {
        let mut state = ColonyState { food: 11.0, meat: 3.0, water: 10.0, pantry: Pantry::empty(), ..default() };
        state.pantry.goals = [1, 0, 3, 2];
        assert_eq!(cook(&mut state), Some(Dish::Flatbread));
        assert_eq!(cook(&mut state), Some(Dish::Stew), "la soupe attend que l'eau remonte");
        assert_eq!((state.food, state.meat, state.pantry.total()), (3.0, 0.0, 3));
        assert_eq!(cook(&mut state), None);
        state.water = 40.0;
        assert_eq!(cook(&mut state), Some(Dish::Soup));
        assert_eq!((state.food, state.water), (0.0, 36.0));
    }

    #[test]
    fn a_varied_menu_pleases_more() {
        let mut p = Pantry::empty();
        p.add(Dish::Flatbread, 1);
        p.add(Dish::Stew, 2);
        assert_eq!(p.serve(None), Some(Dish::Stew));
        assert_eq!(p.serve(Some(Dish::Stew)), Some(Dish::Flatbread), "le ragout deux fois de suite lasse");
        assert_eq!(p.serve(Some(Dish::Flatbread)), Some(Dish::Stew));
        assert_eq!(p.serve(None), None);
        assert_eq!(Dish::Stew.morale(Some(Dish::Stew)), 4.5);
    }
}
