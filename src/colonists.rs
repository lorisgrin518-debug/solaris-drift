use bevy::prelude::*;

use crate::armory::{fill_order, next_order, trim_orders, Gear};
use crate::industry::{make, next_good, search_wreck, Good};
use crate::buildings::{BuildStatus, Building, BuildingPart, PERCH};
use crate::fauna::{bring_down, HostileCreature, HostileKind, PeacefulAnimal};
use crate::food::{cook, next_dish, Dish, Field};
use crate::nav::{Nav, Route};
use crate::haul::{Cargo, Load, UNLOAD};
use crate::health::{slip_risk, Ailment, Body, Repose};
use crate::heatwave::gives_shade;
use crate::mood::{Cause, Crisis, Mood, MoodEvent};
use crate::research::{Topic, SPECIES_SCIENCE};
use crate::schedule::{Schedule, Slot};
use crate::session::NewGameSet;
use crate::skills::{Interest, Job, Priorities, Priority, Skill, Skills, Trait, TraitMods};
use crate::state::{
    ground_pos, height_at, AppScreen, ArmorKind, BuildingType, ColonyState, DamageBuildingEvent, SelectedKind,
    Selection, SpawnVfxEvent, TriggerRaidEvent, WeaponKind,
};
use crate::awakening::WILD_PLANT_COST;
use crate::world::{AlienNest, Monolith, NodeKind, ResourceNode};

pub struct ColonistsPlugin;

impl Plugin for ColonistsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn_colonists)
            .add_systems(OnExit(AppScreen::MainMenu), spawn_colonists.in_set(NewGameSet::Spawn))
            .add_systems(Update, update_selection_rings)
            .add_systems(
                Update,
                (update_colonists, separate_colonists, colonist_combat).chain().run_if(in_state(AppScreen::Playing)),
            );
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum ColonistOrder {
    #[default]
    Auto,
    MoveTo(Vec3),
    Harvest(Entity),
    AttackNest(Entity),
    ActivateMonolith(Entity),
    /// Une tâche précise : ce chantier, cette cuisine, ce blessé, cet animal...
    Work(Job, Entity),
    /// Dormir jusqu'à être reposé.
    Sleep,
}

/// Présence sur la carte, pour les expéditions.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Away {
    Here,
    /// Marche vers le bord de la zone.
    Leaving(#[serde(with = "crate::save::vec3")] Vec3),
    Gone,
    /// Revient à son poste.
    Returning,
}

#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub struct Colonist {
    // Les champs ignorés sont retrouvés par `recall_identity` ou recalculés
    #[serde(skip)]
    pub name: &'static str,
    #[serde(skip)]
    pub role: &'static str,
    pub health: f32,
    pub water: f32,
    pub food: f32,
    pub rest: f32,
    pub resting: bool,
    pub morale: f32,
    #[serde(with = "crate::save::vec3")]
    pub post: Vec3,
    #[serde(skip)]
    pub order: ColonistOrder,
    /// Sous le contrôle du joueur : il attend ses ordres au lieu de choisir son travail.
    #[serde(default)]
    pub drafted: bool,
    #[serde(skip)]
    pub status: &'static str,
    pub weapon: WeaponKind,
    pub armor: ArmorKind,
    #[serde(default)]
    pub body: Body,
    pub deprived: bool,
    pub fire_cd: f32,
    pub work_timer: f32,
    /// Avancement de la tâche en cours (0 à 1), affiché au-dessus du colon.
    pub progress: f32,
    pub walk_phase: f32,
    pub skills: Skills,
    #[serde(skip)]
    pub traits: &'static [Trait],
    pub priorities: Priorities,
    /// Tâche choisie automatiquement ; en changer remet le travail en cours à zéro.
    #[serde(skip)]
    pub job: Option<Job>,
    pub schedule: Schedule,
    pub last_dish: Option<Dish>,
    pub mood: Mood,
    /// Chambre privée attribuée à ce colon.
    #[serde(skip)]
    pub room: Option<Entity>,
    /// Lit attitré dans un abri (abri, numéro), quand il n'a pas de chambre.
    #[serde(skip)]
    pub bed: Option<(Entity, usize)>,
    /// Éveillé la nuit loin de tout feu.
    in_the_dark: bool,
    /// Bureau, four ou établi occupé : un seul colon par poste.
    #[serde(skip)]
    station: Option<Entity>,
    /// En haut d'une tour de guet.
    #[serde(skip)]
    on_watch: bool,
    #[serde(skip)]
    route: Route,
    /// Coup de soleil accumulé pendant une vague de chaleur, de 0 à 100.
    #[serde(default)]
    pub sun: f32,
    /// Se repose à l'ombre jusqu'à avoir refroidi.
    #[serde(default)]
    cooling: bool,
    /// Récolte en main, pas encore dans la réserve.
    #[serde(default)]
    pub load: Load,
    /// Secondes qui restent pour sortir du lit.
    #[serde(skip)]
    rising: f32,
    pub away: Away,
    /// Numéro du portrait.
    pub face: usize,
}

/// Un colon épuisé s'endort sous ce seuil...
const REST_SLEEP_BELOW: f32 = 18.0;
/// ... et ne reprend le travail qu'une fois vraiment reposé.
const REST_WAKE_AT: f32 = 80.0;
/// Pendant ses heures de travail, une sieste d'épuisement est plus courte.
const REST_NAP_UNTIL: f32 = 45.0;
/// Aux heures de sommeil, un colon va au lit sous ce seuil et récupère entièrement.
const REST_BEDTIME: f32 = 90.0;
/// Six heures au soleil d'une canicule mènent au coup de chaleur ; un colon libre s'arrête avant.
const SUN_PER_HOUR: f32 = 16.0;
const SHADE_PER_HOUR: f32 = 28.0;
const TOO_HOT: f32 = 60.0;
/// Trop fatigué, un colon perd le moral.
const REST_WEARY: f32 = 30.0;
/// Sous ce moral, le temps libre sert à se détendre.
const MORALE_LOW: f32 = 50.0;
/// Quantités mangées en une fois, faute de plat cuisiné.
const RATION: f32 = 4.0;
const RAW_MEAT: f32 = 3.0;
/// Secondes pour se redresser et quitter son lit.
const RISING: f32 = 1.8;

impl Colonist {
    /// Colon en bonne santé, sans trait, de niveau moyen partout.
    pub fn new(name: &'static str, role: &'static str, post: Vec3) -> Self {
        Self {
            name,
            role,
            health: 100.0,
            water: 82.0,
            food: 82.0,
            rest: 90.0,
            resting: false,
            morale: 75.0,
            post,
            order: ColonistOrder::Auto,
            drafted: false,
            status: "Pret",
            weapon: WeaponKind::Knife,
            armor: ArmorKind::Suit,
            body: Body::default(),
            deprived: false,
            fire_cd: 0.0,
            work_timer: 0.0,
            progress: 0.0,
            walk_phase: 0.0,
            skills: Skills::new([4; 7], [Interest::Neutral; 7]),
            traits: &[],
            priorities: Priorities([Priority::Normal; 9]),
            job: None,
            schedule: Schedule::default(),
            last_dish: None,
            mood: Mood::new(),
            room: None,
            bed: None,
            in_the_dark: false,
            station: None,
            on_watch: false,
            route: Route::default(),
            sun: 0.0,
            cooling: false,
            load: Load::default(),
            rising: 0.0,
            away: Away::Here,
            face: 0,
        }
    }

    pub fn mods(&self) -> TraitMods {
        Trait::combined(self.traits)
    }

    /// Retrouve ce que la sauvegarde n'écrit pas : nom, rôle, talents et statut.
    pub fn recall_identity(&mut self) {
        if let Some(p) = profiles().get(self.face) {
            (self.name, self.role, self.traits) = (p.name, p.role, p.traits);
        }
        self.status = if self.is_alive() { "Pret" } else { "Decede" };
    }

    /// Vivant et visible sur la carte.
    pub fn is_present(&self) -> bool {
        self.is_alive() && self.away != Away::Gone
    }

    pub fn depart(&mut self, trailhead: Vec3) {
        self.away = Away::Leaving(trailhead);
        self.order = ColonistOrder::Auto;
        self.drafted = false;
        self.resting = false;
        self.set_job(None);
    }

    /// Reçoit un ordre du joueur, et reste ensuite à sa disposition.
    pub fn obey(&mut self, order: ColonistOrder) {
        self.order = order;
        self.drafted = true;
        self.resting = false;
    }

    /// Le joueur peut l'envoyer au lit : malade ou blessé, et pas déjà en attente de soins.
    pub fn wants_care(&self) -> bool {
        self.is_present() && !self.body.asked && (self.body.is_ill() || self.health < 95.0)
    }

    /// Va au lit et attend un soigneur, en reprenant son autonomie.
    pub fn ask_care(&mut self) {
        self.body.asked = true;
        self.drafted = false;
        self.order = ColonistOrder::Auto;
    }

    /// Le joueur prend le contrôle, ou rend au colon son autonomie. Renvoie le message à afficher.
    pub fn toggle_control(&mut self) -> String {
        if !self.is_alive() || self.away != Away::Here || self.mood.crisis().is_some() {
            return format!("{} ne peut pas recevoir d'ordre.", self.name);
        }
        self.drafted = !self.drafted;
        self.order = ColonistOrder::Auto;
        if self.drafted {
            format!("{} attend vos ordres : clic droit pour agir, R pour lui rendre son autonomie.", self.name)
        } else {
            format!("{} choisit de nouveau son travail.", self.name)
        }
    }

    /// Les vivres emportés ont tenu, mais la route fatigue.
    pub fn come_back(&mut self, hours: f32) {
        self.away = Away::Returning;
        (self.food, self.water) = (50.0, 50.0);
        self.rest = (self.rest - hours * 3.0).max(20.0);
    }

    /// Mange le meilleur plat prêt, sinon des rations, sinon de la viande crue.
    fn eat(&mut self, state: &mut ColonyState, place: Cause) {
        let (food, water, taste) = if let Some(dish) = state.pantry.serve(self.last_dish) {
            let (food, water) = dish.nutrition();
            let again = self.last_dish == Some(dish);
            self.last_dish = Some(dish);
            (food, water, if again { Cause::SameDish(dish) } else { Cause::Dish(dish) })
        } else if state.food >= RATION {
            state.food -= RATION;
            self.last_dish = None;
            (60.0, 0.0, Cause::ColdRations)
        } else if state.meat >= RAW_MEAT {
            state.meat -= RAW_MEAT;
            self.last_dish = None;
            if rand::random::<f32>() < 0.3 && self.body.catch(Ailment::Poisoning) {
                state.log(format!("{} a une intoxication : la viande crue ne passe pas.", self.name));
            }
            (45.0, 0.0, Cause::RawMeat)
        } else {
            return;
        };
        self.food = (self.food + food).min(100.0);
        self.water = (self.water + water).min(100.0);
        self.mood.remember(taste);
        self.mood.remember(place);
    }

    /// Tout ce qui pèse en ce moment sur le moral, avec sa valeur.
    pub fn causes(&self) -> Vec<(&'static str, f32)> {
        let need = |value: f32, low: &'static str, none: &'static str| match value {
            v if v <= 0.0 => Some((none, -20.0)),
            v if v < 25.0 => Some((low, -6.0)),
            _ => None,
        };
        let state = [
            need(self.food, "A faim", "Affame"),
            need(self.water, "A soif", "Assoiffe"),
            (self.sun > TOO_HOT).then_some(("A trop chaud", -8.0)),
            (self.rest < REST_WEARY).then_some(("Epuise", -10.0)),
            self.in_the_dark.then_some(("Seul dans le noir", -6.0)),
        ];
        let loss = self.mods().morale_loss;
        state
            .into_iter()
            .flatten()
            .chain(self.body.pains())
            .chain(self.mood.causes().map(|c| (c.label(), c.value())))
            .map(|(label, v)| (label, if v < 0.0 { v * loss } else { v }))
            .collect()
    }

    /// Moral vers lequel ce colon tend.
    pub fn mood_target(&self) -> f32 {
        (50.0 + self.causes().iter().map(|(_, v)| v).sum::<f32>()).clamp(0.0, 100.0)
    }

    /// Façon dont ce colon craque, selon son caractère.
    fn temper(&self) -> Crisis {
        if self.traits.contains(&Trait::BigEater) {
            Crisis::Binge
        } else if self.skills.interest(Skill::Combat) == Interest::Likes {
            Crisis::Rage
        } else {
            Crisis::Withdraw
        }
    }

    fn set_job(&mut self, job: Option<Job>) {
        if self.job != job {
            self.job = job;
            self.work_timer = 0.0;
        }
    }

    /// Travaille pendant `work` secondes : renvoie le travail utile selon la compétence, qui progresse.
    pub fn practice(&mut self, skill: Skill, work: f32, state: &mut ColonyState) -> f32 {
        let mods = self.mods();
        let useful = work * self.skills.factor(skill) * mods.work[skill as usize];
        match self.skills.interest(skill) {
            Interest::Likes => self.mood.remember(Cause::LikedWork),
            Interest::Dislikes => self.mood.remember(Cause::HatedWork),
            _ => {}
        }
        if let Some(level) = self.skills.gain(skill, work) {
            state.log(format!("{} progresse : {} niveau {level}.", self.name, skill.name()));
        }
        useful
    }

    /// Capable de défendre la base : ni gravement atteint, ni inapte au combat.
    fn fit_to_fight(&self) -> bool {
        self.health >= 40.0 && self.can_fight()
    }

    pub fn can_fight(&self) -> bool {
        self.skills.can(Skill::Combat)
    }

    pub fn combat_level(&self) -> i32 {
        self.skills.level(Skill::Combat).into()
    }

    pub fn on_watch(&self) -> bool {
        self.on_watch
    }

    pub fn attack_range(&self) -> f32 {
        let sight = if self.weapon.is_melee() { 1.0 } else { self.mods().range };
        self.weapon.range() * sight * if self.on_watch { WATCH_SIGHT } else { 1.0 }
    }

    pub fn attack_damage(&self) -> f32 {
        self.weapon.dmg() * self.mods().damage * self.skills.factor(Skill::Combat)
    }

    fn heals(&self) -> bool {
        self.skills.can(Skill::Medicine) && self.priorities.0[Job::Heal as usize] != Priority::Never
    }

    pub fn needs_care(&self) -> bool {
        self.is_present() && (self.body.needs_care() || self.health < 50.0)
    }

    pub fn station(&self) -> Option<Entity> {
        self.station
    }

    fn repose(&self) -> Repose {
        match self.status {
            "Alite (soins)" => Repose::Nursed,
            s if s.starts_with("Alite") || s.starts_with("Dort") => Repose::Lying,
            _ => Repose::Up,
        }
    }

    /// Le mal évolue ; bien nourri et couché, on reprend des forces.
    fn convalesce(&mut self, hours: f32) -> Option<&'static str> {
        let repose = self.repose();
        let (loss, news) = self.body.pass(hours, repose, rand::random());
        let gain = match repose {
            _ if loss > 0.0 || self.water <= 0.0 || self.food <= 0.0 => 0.0,
            Repose::Up => 0.0,
            Repose::Lying => 1.0,
            Repose::Nursed => 6.0,
        };
        self.health = (self.health - loss + gain * hours).clamp(0.0, 100.0);
        let drain = self.body.drain() * hours;
        self.water = (self.water - drain).max(0.0);
        self.food = (self.food - drain).max(0.0);
        news
    }

    pub fn is_alive(&self) -> bool {
        self.health > 0.0
    }

    /// Fait évoluer la fatigue. Renvoie `true` tant que le colon dort.
    /// `available` est faux si une alerte ou un ordre direct le tient éveillé.
    /// `recovery` est le repos regagné par heure de sommeil.
    fn update_rest(&mut self, hours: f32, available: bool, recovery: f32, slot: Slot) -> bool {
        self.rest = (self.rest - 3.2 * self.mods().fatigue * hours).max(0.0);
        let (bedtime, wake_at) = match slot {
            Slot::Sleep => (REST_BEDTIME, 100.0),
            Slot::Work => (REST_SLEEP_BELOW, REST_NAP_UNTIL),
            Slot::Free | Slot::Relax => (REST_SLEEP_BELOW, REST_WAKE_AT),
        };
        if !available {
            self.resting = false;
        } else if self.rest < bedtime {
            self.resting = true;
        }
        if self.resting {
            self.rest = (self.rest + recovery * hours).min(100.0);
            if self.rest >= wake_at {
                self.resting = false;
            }
        }
        self.resting
    }

    /// Grande chaleur : au soleil, le colon chauffe, a soif et s'épuise ; à l'ombre ou la nuit, il refroidit.
    /// Renvoie `true` quand il attrape un coup de chaleur.
    fn bake(&mut self, hours: f32, in_the_sun: bool) -> bool {
        let before = self.sun;
        if in_the_sun {
            self.sun = (self.sun + SUN_PER_HOUR * hours).min(100.0);
            self.water = (self.water - 4.0 * hours).max(0.0);
            self.rest = (self.rest - 3.0 * hours).max(0.0);
        } else {
            self.sun = (self.sun - SHADE_PER_HOUR * hours).max(0.0);
        }
        if self.sun >= 100.0 {
            self.health = (self.health - 5.0 * hours).max(0.0);
        }
        self.cooling = self.sun > if self.cooling { 15.0 } else { TOO_HOT };
        before < 100.0 && self.sun >= 100.0
    }

    /// Soif et faim à zéro : le colon perd de la santé. Renvoie `true` au moment où cela commence.
    fn suffer_deprivation(&mut self, hours: f32) -> bool {
        let mut loss = 0.0;
        if self.water <= 0.0 { loss += 6.0; }
        if self.food <= 0.0 { loss += 3.0; }
        self.health = (self.health - loss * hours).max(0.0);
        let starts = loss > 0.0 && !self.deprived;
        self.deprived = loss > 0.0;
        starts
    }

    /// Vitesse de travail selon le moral : 60 % au plus bas, 120 % au plus haut.
    pub fn work_speed(&self) -> f32 {
        0.6 + 0.6 * self.morale / 100.0
    }

    /// Reçoit des soins ; `slip` dit que le geste a raté. Renvoie `true` si la plaie s'infecte.
    fn treat(&mut self, amount: f32, slip: bool) -> bool {
        self.health = (self.health + amount).min(100.0);
        self.body.treat(slip)
    }
}

#[derive(Component)]
pub struct ColonistRing(pub Entity);

/// Identité et aptitudes d'un colon.
pub struct Profile {
    pub name: &'static str,
    role: &'static str,
    pub suit: Color,
    skills: Skills,
    traits: &'static [Trait],
    priorities: [Priority; 9],
}

/// Les quatre premiers forment l'équipage de départ, les autres sont perdus dans le désert.
pub fn profiles() -> Vec<Profile> {
    use Interest::{Dislikes, Incapable, Likes, Neutral};
    use Priority::{High, Low, Never, Normal};
    // Niveaux et goûts : Construction, Extraction, Botanique, Medecine, Combat, Science, Cuisine
    // Priorités : Soigner, Construire, Reparer, Cuisiner, Chasser, Cultiver, Extraire, Etudier
    vec![
        Profile {
            name: "Ayla Varn",
            role: "Ingenieure",
            suit: Color::srgb(0.94, 0.62, 0.18),
            skills: Skills::new([7, 4, 2, 2, 3, 4, 2], [Likes, Neutral, Dislikes, Neutral, Neutral, Neutral, Neutral]),
            traits: &[Trait::MasterBuilder, Trait::Tireless, Trait::BigEater],
            priorities: [Low, High, High, Low, Low, Never, Normal, Low, Normal],
        },
        Profile {
            name: "Teo Marsh",
            role: "Eclaireur",
            suit: Color::srgb(0.25, 0.62, 0.94),
            skills: Skills::new([3, 6, 3, 0, 7, 1, 5], [Neutral, Likes, Neutral, Incapable, Likes, Dislikes, Likes]),
            traits: &[Trait::Scavenger, Trait::SharpEye, Trait::HeavySleeper],
            priorities: [Never, Normal, Normal, High, High, Normal, High, Never, Normal],
        },
        Profile {
            name: "Iris Kalo",
            role: "Botaniste",
            suit: Color::srgb(0.38, 0.82, 0.44),
            skills: Skills::new([2, 3, 8, 4, 2, 5, 4], [Dislikes, Neutral, Likes, Likes, Neutral, Neutral, Neutral]),
            traits: &[Trait::GreenThumb, Trait::Frugal, Trait::Fragile],
            priorities: [Normal, Low, Never, Normal, Never, High, Low, Normal, Low],
        },
        Profile {
            name: "Dr. Senn",
            role: "Medecin",
            suit: Color::srgb(0.88, 0.32, 0.38),
            skills: Skills::new([2, 2, 4, 8, 3, 6, 1], [Neutral, Dislikes, Neutral, Likes, Dislikes, Likes, Dislikes]),
            traits: &[Trait::Surgeon, Trait::Optimist, Trait::Pacifist],
            priorities: [High, Normal, Low, Never, Never, Normal, Never, High, Low],
        },
        Profile {
            name: "Mira Solen",
            role: "Geologue",
            suit: Color::srgb(0.66, 0.46, 0.88),
            skills: Skills::new([4, 8, 1, 2, 3, 5, 2], [Neutral, Likes, Dislikes, Neutral, Neutral, Likes, Neutral]),
            traits: &[Trait::Tireless, Trait::Frugal],
            priorities: [Low, Normal, Normal, Never, Never, Never, High, Normal, Normal],
        },
        Profile {
            name: "Joran Pike",
            role: "Cuisinier",
            suit: Color::srgb(0.20, 0.74, 0.72),
            skills: Skills::new([3, 2, 6, 3, 2, 0, 8], [Neutral, Dislikes, Likes, Neutral, Neutral, Incapable, Likes]),
            traits: &[Trait::GreenThumb, Trait::BigEater, Trait::Optimist],
            priorities: [Low, Low, Low, High, Low, High, Never, Never, Low],
        },
        Profile {
            name: "Sana Reyes",
            role: "Garde",
            suit: Color::srgb(0.90, 0.84, 0.36),
            skills: Skills::new([5, 4, 1, 3, 8, 1, 2], [Neutral, Neutral, Dislikes, Neutral, Likes, Dislikes, Neutral]),
            traits: &[Trait::SharpEye, Trait::BigEater],
            priorities: [Low, Normal, High, Never, High, Never, Normal, Never, Low],
        },
        Profile {
            name: "Eli Brandt",
            role: "Chercheur",
            suit: Color::srgb(0.84, 0.86, 0.90),
            skills: Skills::new([4, 1, 3, 5, 0, 8, 2], [Neutral, Dislikes, Neutral, Neutral, Incapable, Likes, Neutral]),
            traits: &[Trait::Frugal, Trait::Fragile],
            priorities: [Normal, Normal, Low, Low, Never, Low, Never, High, Normal],
        },
    ]
}

/// D'en haut, on tire plus loin.
const WATCH_SIGHT: f32 = 1.4;
/// Distance à laquelle un tireur rejoint une tour libre.
const WATCH_WALK: f32 = 30.0;

/// Lits d'un abri.
pub const SHELTER_BEDS: usize = 2;

/// Taille de l'équipage au début d'une partie.
const STARTING_CREW: usize = 4;

fn spawn_colonists(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let best = (0..STARTING_CREW).max_by_key(|i| profiles()[*i].skills.level(Skill::Combat)).unwrap_or(0);
    for (i, profile) in profiles().into_iter().take(STARTING_CREW).enumerate() {
        let a = i as f32 * 1.57;
        let pos = ground_pos(a.cos() * 3.5, a.sin() * 3.5 - 2.5, 0.0);
        // Un seul pistolet a survécu au crash : il va à qui sait s'en servir
        let armed = i == best;
        let e = spawn_colonist(&mut commands, &mut meshes, &mut materials, profile, i, pos);
        if armed {
            commands.entity(e).entry::<Colonist>().and_modify(|mut c| c.weapon = WeaponKind::LaserPistol);
        }
    }
}

pub fn spawn_colonist(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    profile: Profile,
    face: usize,
    pos: Vec3,
) -> Entity {
    let ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.96, 0.91),
        emissive: LinearRgba::rgb(0.6, 3.0, 2.8),
        unlit: true,
        ..default()
    });
    let c_ent = commands
        .spawn((
            Colonist {
                walk_phase: face as f32,
                skills: profile.skills,
                traits: profile.traits,
                priorities: Priorities(profile.priorities),
                face,
                ..Colonist::new(profile.name, profile.role, pos)
            },
            Transform::from_translation(pos),
            Visibility::default(),
        ))
        .id();

    commands.entity(c_ent).with_children(|p| {
        // Anneau de sélection 3D lumineux au pied du colon
        p.spawn((
            ColonistRing(c_ent),
            Mesh3d(meshes.add(Torus::new(0.55, 0.68))),
            MeshMaterial3d(ring_mat.clone()),
            Transform::from_xyz(0.0, 0.08, 0.0),
            Visibility::Hidden,
        ));
    });
    c_ent
}

fn update_selection_rings(
    sel: Res<Selection>,
    mut rings: Query<(&ColonistRing, &mut Visibility)>,
) {
    for (ring, mut vis) in &mut rings {
        let is_sel = sel.selected == Some(SelectedKind::Colonist(ring.0));
        *vis = if is_sel { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// Soins donnés par `healer` : de 35 à 85 points selon son niveau ; mal équipé et peu doué, il peut les rater.
fn care(patient: Entity, healer: &Colonist, kit: bool, state: &ColonyState) -> (Entity, f32, bool, bool) {
    let level = healer.skills.level(Skill::Medicine);
    let slip = kit && rand::random::<f32>() < slip_risk(level);
    (patient, 35.0 + 5.0 * level as f32 + state.research.medkit_bonus(), slip, kit)
}

/// Distance d'un bâtiment à laquelle une créature met la base en danger.
const BASE_WATCH: f32 = 24.0;
/// Distance à laquelle un colon isolé réagit pour lui-même.
const SELF_WATCH: f32 = 15.0;
const FLEE_WITHIN: f32 = 12.0;
/// Eau prise dans la réserve à chaque fois qu'un colon boit, et ce qu'elle lui rend.
const DRINK: f32 = 4.0;
const DRINK_GIVES: f32 = 60.0;
const THIRSTY: f32 = 30.0;
/// Allure de marche, par rapport à la course.
const STROLL: f32 = 0.65;
/// Repos sous lequel un colon dirigé par le joueur réclame un lit.
const EXHAUSTED: f32 = 20.0;
/// En dessous, boire passe avant les ordres et la défense.
const PARCHED: f32 = 10.0;
/// Distance au centre de l'oasis où l'on s'agenouille pour boire.
const SHORE: f32 = 7.9;
/// Une plante doit être nettement plus près que l'oasis pour qu'on l'entame.
const SPARE_PLANTS: f32 = 6.0;

/// Point d'eau naturel le plus proche : la rive de l'oasis, ou une plante (avec son entité).
fn wild_water(here: Vec3, plants: impl Iterator<Item = (Entity, Vec3)>, open: impl Fn(Vec3) -> bool) -> Option<(Option<Entity>, Vec3)> {
    let lake = crate::map::oasis();
    let shore = lake + (here.xz() - lake).try_normalize().unwrap_or(Vec2::X) * SHORE;
    plants
        .map(|(e, p)| (Some(e), p, p.distance(here) + SPARE_PLANTS))
        .chain([(None, ground_pos(shore.x, shore.y, 0.0), here.xz().distance(shore))])
        .filter(|(_, p, _)| open(*p))
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(e, p, _)| (e, p))
}

fn update_colonists(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut raid_ev: EventWriter<TriggerRaidEvent>,
    mut vfx_ev: EventWriter<SpawnVfxEvent>,
    mut colonists: Query<(Entity, &mut Colonist, &mut Transform)>,
    mut buildings: Query<(Entity, &mut Building, &Transform), Without<Colonist>>,
    mut parts: Query<(&mut BuildingPart, &mut Visibility)>,
    mut nodes: Query<(Entity, &mut ResourceNode, &Transform), (Without<Colonist>, Without<Building>)>,
    mut nests: Query<(&mut AlienNest, &Transform), (Without<Colonist>, Without<Building>, Without<ResourceNode>)>,
    mut monoliths: Query<(&mut Monolith, &Transform), (Without<Colonist>, Without<Building>, Without<ResourceNode>, Without<AlienNest>)>,
    mut dmg_ev: EventWriter<DamageBuildingEvent>,
    mut fields: Query<&mut Field>,
    mut animals: Query<(Entity, &mut PeacefulAnimal, &Transform), Without<Colonist>>,
    hostiles: Query<(&HostileCreature, &Transform), Without<Colonist>>,
    nav: Res<Nav>,
) {
    let dt = if state.paused { 0.0 } else { time.delta_secs() * state.speed };
    if dt <= 0.0 { return; }
    let hours = dt / crate::state::HOUR;

    let medbays: Vec<(Entity, Vec3)> = buildings
        .iter()
        .filter(|(_, b, _)| b.kind == BuildingType::Medbay && b.efficiency() > 0.2)
        .map(|(e, _, t)| (e, t.translation))
        .collect();

    let usable = |kind: BuildingType| -> Vec<Vec3> {
        buildings.iter().filter(|(_, b, _)| b.kind == kind && b.efficiency() > 0.0).map(|(_, _, t)| t.translation).collect()
    };
    let stocks = usable(BuildingType::Depot);
    let shelters: Vec<(Entity, Vec3)> = buildings
        .iter()
        .filter(|(_, b, _)| b.kind == BuildingType::Shelter && b.efficiency() > 0.0)
        .map(|(e, _, t)| (e, t.translation))
        .collect();
    let shades: Vec<Vec3> = buildings
        .iter()
        .filter(|(_, b, _)| b.status == BuildStatus::Built && gives_shade(b.kind))
        .map(|(_, _, t)| t.translation)
        .collect();
    let scorching = state.heat_wave.scorches(state.temp_c);
    let shelter_spots: Vec<Vec3> = shelters.iter().map(|(_, p)| *p).collect();
    let campfires = usable(BuildingType::Campfire);
    let tables = usable(BuildingType::Table);
    let games = usable(BuildingType::Leisure);
    let rooms: Vec<(Entity, Vec3)> = buildings
        .iter()
        .filter(|(_, b, _)| b.kind == BuildingType::Room && b.efficiency() > 0.0)
        .map(|(e, _, t)| (e, t.translation))
        .collect();
    let night = state.is_night();
    // Créatures assez proches d'un bâtiment debout pour que tout l'équipage réagisse
    // La dernière valeur dit si la clôture ne suffit pas : elle s'en prend à un bâtiment resté dehors, ou tire par-dessus
    let foes: Vec<(Vec3, bool, bool)> = hostiles
        .iter()
        .map(|(creature, h)| {
            let at_the_gates = buildings
                .iter()
                .any(|(_, b, t)| b.status != BuildStatus::Ruined && t.translation.distance(h.translation) < BASE_WATCH);
            let loose = creature.kind == HostileKind::Spitter
                || buildings.iter().any(|(_, b, t)| {
                    b.status != BuildStatus::Ruined
                        && !b.kind.is_barrier()
                        && t.translation.distance(h.translation) < 5.0
                        && !nav.between(h.translation, t.translation)
                });
            (h.translation, at_the_gates, loose)
        })
        .collect();
    let mut deaths = 0;

    // On soigne un patient couché, ou debout si un ordre l'empêche de se coucher ; l'infirmerie épargne les kits
    let can_care = !medbays.is_empty() || state.meds > 0;
    let patients: Vec<(Entity, Vec3, bool, bool)> = colonists
        .iter()
        .filter(|(_, c, _)| c.needs_care() && (c.repose() != Repose::Up || state.alert || c.drafted || c.order != ColonistOrder::Auto))
        .map(|(e, c, t)| (e, t.translation, c.repose() == Repose::Nursed, c.body.is_urgent() || c.health < 25.0))
        .collect();
    let keeps_bed = |c: &Colonist| c.body.bedridden() || (can_care && c.health < 50.0);
    let who = |fit: &dyn Fn(&Colonist) -> bool| -> Vec<Entity> {
        colonists.iter().filter(|(_, c, _)| c.is_present() && !c.drafted && c.heals() && fit(c)).map(|(e, ..)| e).collect()
    };
    let mut healers = who(&|c| !keeps_bed(c));
    if healers.is_empty() {
        // Un soigneur convalescent se lève pour les autres
        healers = who(&|c| !c.needs_care());
    }
    // Une urgence réveille le meilleur soigneur
    let on_call = colonists
        .iter()
        .filter(|(e, ..)| healers.contains(e) && patients.iter().any(|(_, _, nursed, grave)| *grave && (*nursed || state.meds > 0)))
        .max_by_key(|(_, c, _)| c.skills.level(Skill::Medicine))
        .map(|(e, ..)| e);
    // Personne ne peut soigner et tout le monde est couché : le plus vaillant reste debout
    let fittest = colonists
        .iter()
        .filter(|(_, c, _)| c.is_present())
        .max_by(|a, b| a.1.health.total_cmp(&b.1.health))
        .filter(|_| !can_care && colonists.iter().all(|(_, c, _)| !c.is_present() || keeps_bed(c)))
        .map(|(e, ..)| e);
    // (patient, santé rendue, soins ratés, prend un kit)
    let mut treated: Vec<(Entity, f32, bool, bool)> = Vec::new();
    let mut forged: Vec<Gear> = Vec::new();
    trim_orders(&mut state, colonists.iter().map(|(_, c, _)| c));
    let towers: Vec<(Entity, Vec3)> = buildings
        .iter()
        .filter(|(_, b, _)| b.kind == BuildingType::Watchtower && b.efficiency() > 0.0)
        .map(|(e, _, t)| (e, t.translation))
        .collect();

    // Une chambre par colon : la sienne tant qu'elle tient debout, sinon la première libre
    let mut free: Vec<Entity> = rooms.iter().map(|(e, _)| *e).collect();
    for (_, mut c, _) in &mut colonists {
        let kept = c.room.filter(|r| c.is_alive() && free.contains(r));
        if c.room != kept {
            c.room = kept;
        }
        free.retain(|r| Some(*r) != kept);
    }
    for (_, mut c, _) in &mut colonists {
        if c.room.is_none() && c.is_alive() && !free.is_empty() {
            c.room = Some(free.remove(0));
            state.log(format!("{} s'installe dans sa chambre.", c.name));
        }
    }

    // Sans chambre, chacun garde son lit dans un abri ; les suivants prennent les lits libres
    let mut free: Vec<(Entity, usize)> = (0..SHELTER_BEDS).flat_map(|i| shelters.iter().map(move |(e, _)| (*e, i))).collect();
    for (_, mut c, _) in &mut colonists {
        let kept = c.bed.filter(|b| c.is_alive() && c.room.is_none() && free.contains(b));
        if c.bed != kept {
            c.bed = kept;
        }
        free.retain(|b| Some(*b) != kept);
    }
    for (_, mut c, _) in &mut colonists {
        if c.bed.is_none() && c.room.is_none() && c.is_alive() && !free.is_empty() {
            c.bed = Some(free.remove(0));
        }
    }

    let mut stations: Vec<(Entity, Entity)> = colonists.iter().filter_map(|(e, c, _)| c.station.map(|s| (s, e))).collect();
    for (ent, mut c, mut tr) in &mut colonists {
        c.station = None;
        if c.on_watch {
            c.on_watch = false;
            tr.translation.y = height_at(tr.translation.x, tr.translation.z);
        }
        if !c.is_alive() {
            if c.status != "Decede" {
                c.status = "Decede";
                c.resting = false;
                deaths += 1;
                state.log(format!("{} est mort(e). Le moral de l'equipage s'effondre.", c.name));
            }
            continue;
        }

        // Voyageurs : hors de la carte, ils vivent sur leurs provisions
        let stage = match c.away {
            Away::Here => None,
            Away::Leaving(goal) => Some(("S'en va", goal, Away::Gone)),
            Away::Returning => Some(("Rentre", c.post, Away::Here)),
            Away::Gone => {
                c.status = "En voyage";
                continue;
            }
        };
        if let Some((status, goal, next)) = stage {
            c.status = status;
            c.progress = 0.0;
            move_toward(&mut tr, goal, 4.2 * dt, &mut c, &nav);
            if goal.with_y(0.0).distance(tr.translation.with_y(0.0)) < 1.5 {
                c.away = next;
            }
            continue;
        }
        c.progress = 0.0;
        if let Some(news) = c.convalesce(hours) {
            state.log(format!("{} {news}.", c.name));
        }
        if !can_care {
            c.body.asked = false;
        }
        // Au calme on marche ; on ne court qu'en danger
        let hurry = state.alert || foes.iter().any(|(p, at_the_gates, _)| *at_the_gates || p.distance(tr.translation) < SELF_WATCH);
        let spd_mult = c.body.pace() * if hurry { 1.0 } else { STROLL };
        // En dixièmes d'heure
        let work = hours * 10.0 * c.work_speed() * c.body.pace();
        let mods = c.mods();

        // Besoins vitaux
        let heat = if state.temp_c > 35.0 { 1.6 * c.armor.dmg_mult() } else { 1.0 };
        c.water = (c.water - 3.6 * heat * mods.thirst * hours).max(0.0);
        c.food = (c.food - 2.6 * mods.hunger * hours).max(0.0);

        if c.water < THIRSTY && state.water >= DRINK {
            state.water -= DRINK;
            c.water = (c.water + DRINK_GIVES).min(100.0);
        }
        let shaded = shades.iter().any(|p| p.with_y(0.0).distance(tr.translation.with_y(0.0)) < 3.5);
        if c.bake(hours, scorching && !shaded) {
            state.log(format!("Coup de chaleur : {} perd de la sante, mettez ce colon a l'ombre !", c.name));
        }
        if c.suffer_deprivation(hours) {
            state.log(format!("{} manque d'eau ou de nourriture et perd de la sante !", c.name));
        }
        let near_fire = campfires.iter().any(|p| p.distance(tr.translation) < 14.0);
        c.in_the_dark = night && !near_fire && !c.resting;
        let slot = c.schedule.at(state.hour);
        let available = !state.alert && !c.drafted && c.order == ColonistOrder::Auto;
        let relaxing = available
            && !c.resting
            && (slot == Slot::Relax || (slot == Slot::Free && c.morale < MORALE_LOW));
        let (target, temper) = (c.mood_target(), c.temper());
        let Colonist { mood, morale, .. } = &mut *c;
        match mood.update(morale, target, hours, temper) {
            Some(MoodEvent::Warning) => state.log(format!("{} est a bout et risque de craquer !", c.name)),
            Some(MoodEvent::Breaks) => state.log(format!("CRISE : {} {} !", c.name, temper.announce())),
            Some(MoodEvent::Recovers) => state.log(format!("{} se calme et reprend le travail.", c.name)),
            None => {}
        }

        // Réserve vide : boire à l'oasis ou à une plante, même en crise ; l'ordre en cours reprend ensuite
        let here = tr.translation;
        let calm = available && !foes.iter().any(|(_, at_the_gates, _)| *at_the_gates);
        let exposed = foes.iter().any(|(p, _, _)| p.distance(here) < FLEE_WITHIN) || state.meteors.refuge(here).is_some();
        if state.water < DRINK && c.water < if calm { THIRSTY } else { PARCHED } && !exposed {
            let plants = nodes.iter().filter(|(_, n, _)| n.amount > 0.0 && n.kind.juice(&state.research) > 0.0).map(|(e, _, t)| (e, t.translation));
            if let Some((plant, spot)) = wild_water(here, plants, |p| state.meteors.refuge(p).is_none()) {
                c.set_job(None);
                c.resting = false;
                if spot.xz().distance(here.xz()) > if plant.is_some() { 2.2 } else { 0.5 } {
                    c.status = "Va boire";
                    c.work_timer = 0.0;
                    move_toward(&mut tr, spot, 3.6 * spd_mult * dt, &mut c, &nav);
                    continue;
                }
                c.status = "Boit";
                c.work_timer += dt;
                c.progress = c.work_timer / 3.5;
                if c.work_timer < 3.5 { continue; }
                c.work_timer = 0.0;
                let from = match plant.and_then(|p| nodes.get_mut(p).ok()) {
                    Some((e, mut n, _)) => {
                        let take = n.amount.min(5.0);
                        n.amount -= take;
                        c.water = (c.water + take * n.kind.juice(&state.research) / DRINK * DRINK_GIVES).min(100.0);
                        if n.amount <= 0.0 {
                            commands.entity(e).despawn_recursive();
                        }
                        if n.kind == NodeKind::Cactus { "a un cactus" } else { "a une gourde" }
                    }
                    None => {
                        c.water = 100.0;
                        "a l'oasis"
                    }
                };
                state.log(format!("Reserve d'eau vide : {} a bu {from}.", c.name));
                continue;
            }
        }

        // Un colon en crise n'écoute plus personne
        if let Some(crisis) = c.mood.crisis() {
            c.order = ColonistOrder::Auto;
            c.drafted = false;
            c.resting = false;
            c.set_job(None);
            let here = tr.translation;
            let nearest = |kinds: &[BuildingType]| {
                buildings
                    .iter()
                    .filter(|(_, b, _)| b.status == BuildStatus::Built && (kinds.is_empty() || kinds.contains(&b.kind)))
                    .map(|(e, _, t)| (e, t.translation))
                    .min_by(|a, b| a.1.distance(here).total_cmp(&b.1.distance(here)))
            };
            let goal = match crisis {
                Crisis::Withdraw => {
                    c.status = "S'isole";
                    let away = here.with_y(0.0).try_normalize().unwrap_or(Vec3::X) * 26.0;
                    (here.with_y(0.0).length() < 25.0).then_some((None, away))
                }
                Crisis::Binge => {
                    c.status = "Devore tout";
                    nearest(&[BuildingType::Kitchen, BuildingType::Depot]).map(|(e, p)| (Some(e), p))
                }
                Crisis::Rage => {
                    c.status = "Casse tout";
                    nearest(&[]).map(|(e, p)| (Some(e), p))
                }
            };
            let Some((victim, goal)) = goal else { continue };
            if here.with_y(0.0).distance(goal.with_y(0.0)) > 2.4 {
                move_toward(&mut tr, goal, 3.8 * spd_mult * dt, &mut c, &nav);
                continue;
            }
            c.work_timer += dt;
            if c.work_timer < 2.5 { continue; }
            c.work_timer = 0.0;
            match (crisis, victim) {
                (Crisis::Binge, _) => {
                    state.food = (state.food - 3.0).max(0.0);
                    c.food = 100.0;
                }
                (Crisis::Rage, Some(target)) => {
                    dmg_ev.send(DamageBuildingEvent { target, amount: 6.0, from: here });
                }
                _ => {}
            }
            continue;
        }

        // Danger : créature la plus proche parmi celles qui menacent la base ou ce colon
        let here = tr.translation;
        let foe = foes
            .iter()
            .filter(|(p, at_the_gates, _)| available && (*at_the_gates || p.distance(here) < SELF_WATCH))
            .map(|(p, _, loose)| (*p, *loose))
            .min_by(|a, b| a.0.distance(here).total_cmp(&b.0.distance(here)));
        let (foe, loose) = (foe.map(|f| f.0), foe.is_some_and(|f| f.1));

        // Météorites : quitter la zone, puis attendre à côté que la pluie passe
        if let Some(refuge) = state.meteors.refuge(here).filter(|_| available && foe.is_none()) {
            c.status = "S'abrite";
            c.set_job(None);
            c.resting = false;
            move_toward(&mut tr, refuge, 4.2 * spd_mult * dt, &mut c, &nav);
            continue;
        }

        // Repas : à table si possible, sur place si la faim presse
        if c.food < 30.0 && has_food(&state) {
            let table = nearest_of(&tables, tr.translation).filter(|_| available && foe.is_none() && c.food > 12.0);
            match table {
                Some(_) if c.resting => {}
                Some(goal) if goal.distance(tr.translation) > 2.6 => {
                    c.status = "Va manger";
                    c.set_job(None);
                    move_toward(&mut tr, goal, 3.6 * spd_mult * dt, &mut c, &nav);
                    continue;
                }
                Some(_) => c.eat(&mut state, Cause::AtTable),
                None => c.eat(&mut state, Cause::OnTheGo),
            }
        }

        // Un tireur monte dans la tour libre la plus proche d'où il peut toucher la créature, ou qu'il doit garder en alerte
        let on_guard = state.alert && !c.drafted && c.order == ColonistOrder::Auto;
        if (foe.is_some() || on_guard) && c.fit_to_fight() && !c.weapon.is_melee() {
            let sight = c.weapon.range() * c.mods().range * WATCH_SIGHT;
            let tower = towers
                .iter()
                .filter(|(e, p)| {
                    p.distance(here) < WATCH_WALK
                        && (on_guard || foe.is_some_and(|f| f.distance(*p) < sight))
                        && !stations.iter().any(|(s, who)| s == e && *who != ent)
                })
                .min_by(|a, b| a.1.distance(here).total_cmp(&b.1.distance(here)));
            if let Some(&(tower, spot)) = tower {
                c.station = Some(tower);
                stations.push((tower, ent));
                c.set_job(None);
                c.resting = false;
                if spot.with_y(0.0).distance(tr.translation.with_y(0.0)) > 0.9 {
                    c.status = "Rejoint la tour";
                    move_toward(&mut tr, spot, 3.8 * spd_mult * dt, &mut c, &nav);
                } else {
                    c.status = "Fait le guet";
                    c.on_watch = true;
                    tr.translation = spot + Vec3::Y * PERCH;
                }
                continue;
            }
        }

        if let Some(foe) = foe {
            let gap = foe.distance(here);
            if c.fit_to_fight() {
                c.status = "Defend la base";
                c.set_job(None);
                c.resting = false;
                // `colonist_combat` tire dès que la créature est à portée
                let shelter = nav.shelter_from(here, foe).filter(|_| !loose);
                if let Some(spot) = shelter {
                    // Derrière la clôture : on frappe à travers, sans sortir
                    c.status = "Garde la cloture";
                    if gap > c.attack_range() * 0.8 && spot.distance(here) > 0.4 {
                        move_toward(&mut tr, spot, 3.8 * spd_mult * dt, &mut c, &nav);
                    }
                } else if gap > c.attack_range() * 0.8 {
                    move_toward(&mut tr, foe, 3.8 * spd_mult * dt, &mut c, &nav);
                }
                continue;
            }
            if gap < FLEE_WITHIN {
                c.status = "Fuit";
                c.set_job(None);
                c.resting = false;
                // Le plus loin possible, sans se jeter contre une clôture
                let away = (0..8)
                    .map(|k| here + Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_4) * (Vec3::X * 6.0))
                    .filter(|p| !nav.between(here, *p))
                    .max_by(|a, b| a.distance(foe).total_cmp(&b.distance(foe)))
                    .unwrap_or(here);
                move_toward(&mut tr, away, 3.8 * spd_mult * dt, &mut c, &nav);
                continue;
            }
        }

        let room = c.room.and_then(|r| rooms.iter().find(|(e, _)| *e == r)).map(|(_, p)| *p);
        let own_bed = c.bed.and_then(|(s, _)| shelters.iter().find(|(e, _)| *e == s)).map(|(_, p)| *p);
        let bed = room.or(own_bed).or_else(|| nearest_of(&shelter_spots, tr.translation));

        // Blessé ou malade : au lit, celui de l'infirmerie d'abord ; un ordre ou une alerte le relève
        if available && keeps_bed(&c) && fittest != Some(ent) && on_call != Some(ent) {
            let medbay = medbays
                .iter()
                .filter(|(e, _)| !stations.iter().any(|(s, who)| s == e && *who != ent))
                .min_by(|a, b| a.1.distance(here).total_cmp(&b.1.distance(here)));
            c.resting = false;
            if let Some((site, _)) = medbay {
                c.station = Some(*site);
                stations.push((*site, ent));
            }
            if let Some(goal) = medbay.map(|(_, p)| *p).or(bed).filter(|p| p.distance(tr.translation) > 2.6) {
                c.set_job(None);
                c.status = "Va s'aliter";
                move_toward(&mut tr, goal, 3.4 * spd_mult * dt, &mut c, &nav);
                continue;
            }
            c.status = match (medbay, room, bed) {
                (Some(_), ..) => "Alite (soins)",
                (_, Some(_), _) => "Alite (chambre)",
                (.., Some(_)) => "Alite (abri)",
                _ => "Alite par terre",
            };
            c.rest = (c.rest + 14.0 * hours).min(100.0);
            // Seul soigneur valable : il se soigne lui-même, plus lentement
            let kit = medbay.is_none();
            let supplied = !kit || state.meds as usize > treated.iter().filter(|t| t.3).count();
            if c.needs_care() && healers.is_empty() && c.heals() && supplied {
                c.set_job(Some(Job::Heal));
                c.work_timer += c.practice(Skill::Medicine, work, &mut state);
                c.progress = c.work_timer / 8.0;
                if c.work_timer >= 8.0 {
                    c.work_timer = 0.0;
                    treated.push(care(ent, &c, kit, &state));
                }
            } else {
                c.set_job(None);
            }
            continue;
        }

        // Trop chaud : une pause à l'ombre, sauf ordre du joueur ou alerte
        if let Some(shade) = nearest_of(&shades, tr.translation).filter(|_| available && c.cooling) {
            c.status = "A l'ombre";
            c.set_job(None);
            c.resting = false;
            if shade.distance(tr.translation) > 2.6 {
                move_toward(&mut tr, shade, 3.6 * spd_mult * dt, &mut c, &nav);
            }
            continue;
        }

        // Sommeil : dans l'abri le plus proche si possible, sinon à même le sable (plus lent)
        let bed_far = bed.filter(|p| p.distance(tr.translation) > 2.6);
        let recovery = if bed_far.is_some() { 0.0 } else if room.is_some() { 32.0 } else if bed.is_some() { 28.0 } else { 14.0 };
        let sent_to_bed = c.order == ColonistOrder::Sleep;
        c.resting |= sent_to_bed;
        let alert_before = c.rest >= EXHAUSTED;
        let slot = if sent_to_bed { Slot::Sleep } else { slot };
        let asleep = c.update_rest(hours, sent_to_bed || (available && on_call != Some(ent)), recovery, slot);
        if c.drafted && alert_before && c.rest < EXHAUSTED {
            state.log(format!("{} tombe de sommeil : clic droit sur un abri, ou R pour lui rendre son autonomie.", c.name));
        }
        if asleep {
            c.progress = c.rest / 100.0;
            if let Some(goal) = bed_far {
                c.status = "Va dormir";
                move_toward(&mut tr, goal, 3.4 * spd_mult * dt, &mut c, &nav);
            } else {
                c.status = if room.is_some() { "Dort (chambre)" } else if bed.is_some() { "Dort (abri)" } else { "Dort dehors" };
                if room.is_some() {
                    c.mood.remember(Cause::OwnRoom);
                } else if bed.is_none() {
                    c.mood.remember(Cause::BareGround);
                }
            }
            continue;
        }

        // Le temps de se lever, sauf en cas d'alerte
        if c.status.starts_with("Dort") || c.status.starts_with("Alite") {
            c.status = "Se leve";
            c.rising = RISING;
        }
        if c.status == "Se leve" && c.rising > 0.0 && !state.alert {
            c.set_job(None);
            c.rising -= dt;
            continue;
        }

        // Mode Alerte 1 clic : retour immédiat au poste défensif
        if state.alert && !c.drafted {
            c.status = "Poste defensif";
            move_toward(&mut tr, c.post, 3.8 * spd_mult * dt, &mut c, &nav);
            continue;
        }

        // La récolte en main va d'abord au stock le plus proche ; un autre ordre du joueur passe avant
        if !matches!(c.order, ColonistOrder::Auto | ColonistOrder::Harvest(_) | ColonistOrder::Work(..)) {
            c.load.due = false;
        } else if c.load.due {
            c.set_job(None);
            let stock = nearest_of(&stocks, tr.translation);
            if let Some(stock) = stock.filter(|s| s.distance(tr.translation) > 2.6) {
                c.status = "Rapporte";
                c.load.unloading = 0.0;
                move_toward(&mut tr, stock, 3.1 * spd_mult * dt, &mut c, &nav);
                continue;
            }
            c.status = "Depose";
            c.load.unloading += dt;
            if stock.is_none() || c.load.unloading >= UNLOAD {
                c.load.put_away(&mut state);
            }
            continue;
        }

        // --- Ordres directs du joueur (clic droit) ---
        if !matches!(c.order, ColonistOrder::Auto | ColonistOrder::Work(..)) {
            c.set_job(None);
        }
        match c.order {
            ColonistOrder::MoveTo(goal) => {
                c.status = "En deplacement";
                if tr.translation.distance(goal) > 0.7 {
                    move_toward(&mut tr, goal, 3.8 * spd_mult * dt, &mut c, &nav);
                } else {
                    c.order = ColonistOrder::Auto;
                    c.status = "Pret";
                }
                continue;
            }
            ColonistOrder::Harvest(n_ent) => {
                if let Ok((_, mut n, ntr)) = nodes.get_mut(n_ent) {
                    let skill = node_job(n.kind).skill();
                    if !c.skills.can(skill) {
                        state.log(format!("{} en est incapable ({}).", c.name, skill.name()));
                        c.order = ColonistOrder::Auto;
                        continue;
                    }
                    if n.kind.species().is_some_and(|s| !state.research.worth_picking(s)) {
                        state.log("Usage inconnu : etudiez d'abord l'echantillon au Bureau de recherche.");
                        c.order = ColonistOrder::Auto;
                        continue;
                    }
                    n.marked = true;
                    c.status = "Recolte (ordre)";
                    let n_pos = ntr.translation;
                    if tr.translation.distance(n_pos) > 2.3 {
                        move_toward(&mut tr, n_pos, 3.4 * spd_mult * dt, &mut c, &nav);
                    } else {
                        c.work_timer += c.practice(skill, work, &mut state);
                        c.progress = c.work_timer / 3.5;
                        if c.work_timer >= 3.5 {
                            c.work_timer = 0.0;
                            let take = n.amount.min(6.0);
                            n.amount -= take;
                            state.harvested_count += 1;
                            collect(&mut c, &mut state, n.kind, take, n.amount <= 0.0);
                            if n.amount <= 0.0 {
                                commands.entity(n_ent).despawn_recursive();
                                c.order = ColonistOrder::Auto;
                            }
                        }
                    }
                } else {
                    c.order = ColonistOrder::Auto;
                }
                continue;
            }
            ColonistOrder::AttackNest(nest_ent) => {
                if let Ok((mut nest, ntr)) = nests.get_mut(nest_ent) {
                    if !nest.alive {
                        c.order = ColonistOrder::Auto;
                        continue;
                    }
                    c.status = "Attaque nid";
                    if tr.translation.distance(ntr.translation) > c.attack_range() {
                        move_toward(&mut tr, ntr.translation, 3.4 * spd_mult * dt, &mut c, &nav);
                    } else {
                        c.work_timer += dt;
                        if c.work_timer >= 1.0 {
                            c.work_timer = 0.0;
                            vfx_ev.send_batch(c.weapon.effects(tr.translation + Vec3::Y * 1.15, ntr.translation + Vec3::Y * 1.2));
                            nest.hp = (nest.hp - c.attack_damage()).max(0.0);
                            c.practice(Skill::Combat, 2.0, &mut state);
                            if nest.hp <= 0.0 {
                                nest.alive = false;
                                state.resonance = (state.resonance - 25.0).max(0.0);
                                state.crystal += 25.0;
                                state.log("Nid detruit ! Secteur pacifie (+25 cristaux)");
                                c.order = ColonistOrder::Auto;
                            }
                        }
                    }
                } else {
                    c.order = ColonistOrder::Auto;
                }
                continue;
            }
            ColonistOrder::ActivateMonolith(m_ent) => {
                if let Ok((mut mono, mtr)) = monoliths.get_mut(m_ent) {
                    if mono.active {
                        c.order = ColonistOrder::Auto;
                        continue;
                    }
                    c.status = "Active monolithe";
                    if tr.translation.distance(mtr.translation) > 3.5 {
                        move_toward(&mut tr, mtr.translation, 3.4 * spd_mult * dt, &mut c, &nav);
                    } else {
                        mono.progress = (mono.progress + dt / crate::state::HOUR).min(1.0);
                        c.progress = mono.progress;
                        if mono.progress >= 1.0 {
                            mono.active = true;
                            state.monoliths_active += 1;
                            state.resonance = (state.resonance + 25.0).min(100.0);
                            let active_count = state.monoliths_active;
                            state.log(format!("{} active ({}/3) !", mono.name, active_count));
                            raid_ev.send(TriggerRaidEvent {
                                size: 3 + state.monoliths_active as usize * 2,
                                label: format!("EVEIL {}", mono.name.to_uppercase()),
                            });
                            c.order = ColonistOrder::Auto;
                        }
                    }
                } else {
                    c.order = ColonistOrder::Auto;
                }
                continue;
            }
            ColonistOrder::Sleep => c.order = ColonistOrder::Auto,
            ColonistOrder::Auto | ColonistOrder::Work(..) => {}
        }
        let wanted = match c.order {
            ColonistOrder::Work(job, target) => Some((job, target)),
            _ => None,
        };
        if c.drafted && wanted.is_none() {
            c.status = "A vos ordres";
            c.set_job(None);
            continue;
        }

        // --- IA autonome à regroupement spatial ---
        // Pour chaque tâche, la cible la plus proche ; puis la priorité du colon décide
        let mut targets: [Option<(Entity, Vec3, f32)>; 9] = [None; 9];
        let here = tr.translation;
        let mut offer = |job: Job, target: Entity, pos: Vec3| {
            if wanted.is_some_and(|w| w != (job, target)) {
                return;
            }
            let d = here.distance(pos);
            let slot = &mut targets[job as usize];
            if slot.map_or(true, |(_, _, best)| d < best) {
                *slot = Some((target, pos, d));
            }
        };
        let spare_kit = state.meds as usize > treated.iter().filter(|t| t.3).count();
        let mut urgent = false;
        for (p_ent, p_pos, nursed, grave) in patients.iter().filter(|(p, ..)| *p != ent && !treated.iter().any(|t| t.0 == *p)) {
            if *nursed || spare_kit {
                urgent |= *grave;
                offer(Job::Heal, *p_ent, *p_pos);
            }
        }
        for (b_ent, b, btr) in &buildings {
            let free = !stations.iter().any(|(s, who)| *s == b_ent && *who != ent);
            if free && b.kind == BuildingType::Lab && b.efficiency() > 0.0 && state.research.topic().is_some() {
                offer(Job::Study, b_ent, btr.translation);
            }
            if b.kind == BuildingType::Kitchen && b.efficiency() > 0.0 && next_dish(&state).is_some() {
                offer(Job::Cook, b_ent, btr.translation);
            }
            let ordered = b.kind == BuildingType::Workshop && next_order(&state).is_some();
            if free && b.efficiency() > 0.0 && (ordered || next_good(&state, b.kind).is_some()) {
                offer(Job::Craft, b_ent, btr.translation);
            }
            let needs_build = b.status == BuildStatus::Blueprint;
            let needs_repair = b.status == BuildStatus::Built && b.hp_ratio() < 0.92 && (time.elapsed_secs() - b.last_hit) > 4.0 && state.scrap >= 1.0;
            if needs_build {
                offer(Job::Build, b_ent, btr.translation);
            } else if needs_repair {
                offer(Job::Repair, b_ent, btr.translation);
            }
        }
        for (a_ent, a, atr) in &animals {
            if a.hunted && a.hp > 0.0 {
                offer(Job::Hunt, a_ent, atr.translation);
            }
        }
        for (n_ent, n, ntr) in &nodes {
            if n.marked && n.amount > 0.0 && n.kind.species().map_or(true, |s| state.research.worth_picking(s)) {
                offer(node_job(n.kind), n_ent, ntr.translation);
            }
        }

        // Un champ qui attend passe avant la cueillette sauvage
        let field = buildings
            .iter()
            .filter(|(e, b, _)| b.efficiency() > 0.0 && wanted.is_none_or(|w| w == (Job::Gather, *e)) && fields.get(*e).is_ok_and(|f| f.needs_work(&state)))
            .map(|(e, _, t)| (e, t.translation, here.distance(t.translation)))
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if field.is_some() {
            targets[Job::Gather as usize] = field;
        }

        let job = c.priorities.pick(|j| targets[j as usize].is_some() && c.skills.can(j.skill()) && (!relaxing || j == Job::Heal));
        // Quelqu'un se vide de son sang : les soins passent avant le reste
        let job = if urgent && c.heals() && wanted.is_none() { Some(Job::Heal) } else { job };
        // L'ordre du joueur passe avant les priorités ; une fois la tâche finie, le colon attend le suivant
        let job = match wanted {
            Some((job, _)) => Some(job).filter(|j| targets[*j as usize].is_some()),
            None => job,
        };
        if wanted.is_some() && job.is_none() {
            c.order = ColonistOrder::Auto;
            c.set_job(None);
            c.load.due = !c.load.is_empty();
            state.log(format!("{} n'a plus rien a faire ici et attend vos ordres.", c.name));
            continue;
        }
        // Plus rien à récolter : on rapporte ce qu'on a avant de passer à autre chose
        if !c.load.is_empty() && !matches!(job, Some(Job::Mine | Job::Gather | Job::Heal)) {
            c.load.due = true;
            continue;
        }
        c.set_job(job);
        let Some((job, (target, target_pos, _))) = job.and_then(|j| targets[j as usize].map(|t| (j, t))) else {
            c.status = "En veille";
            // Sans travail la nuit, on rejoint le feu de camp le plus proche
            let fire = campfires.iter().min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)));
            if relaxing {
                c.status = "Se detend";
                let fun = nearest_of(&games, here);
                if let Some(goal) = fun.or(fire.copied()) {
                    if goal.distance(here) > if fun.is_some() { 2.4 } else { 3.5 } {
                        move_toward(&mut tr, goal, 3.1 * spd_mult * dt, &mut c, &nav);
                    } else {
                        c.mood.remember(if fun.is_some() { Cause::Fun } else { Cause::Fireside });
                    }
                }
            } else if let Some(fire) = fire.filter(|_| night && !near_fire) {
                c.status = "Rejoint le feu";
                move_toward(&mut tr, *fire, 3.1 * spd_mult * dt, &mut c, &nav);
            }
            continue;
        };

        if matches!(job, Job::Study | Job::Craft) {
            c.station = Some(target);
            stations.push((target, ent));
        }
        if job == Job::Heal {
            c.status = "Soigne";
            if tr.translation.distance(target_pos) > 1.8 {
                move_toward(&mut tr, target_pos, 3.8 * spd_mult * dt, &mut c, &nav);
            } else {
                c.work_timer += c.practice(Skill::Medicine, work, &mut state);
                c.progress = c.work_timer / 4.0;
                if c.work_timer >= 4.0 {
                    c.work_timer = 0.0;
                    let nursed = patients.iter().any(|(p, _, nursed, _)| *p == target && *nursed);
                    treated.push(care(target, &c, !nursed, &state));
                }
            }
        } else if job == Job::Cook {
            c.status = "Cuisine";
            if tr.translation.distance(target_pos) > 2.2 {
                move_toward(&mut tr, target_pos, 3.3 * spd_mult * dt, &mut c, &nav);
            } else {
                c.work_timer += c.practice(Skill::Cooking, work, &mut state);
                c.progress = c.work_timer / 5.0;
                if c.work_timer >= 5.0 {
                    c.work_timer = 0.0;
                    if let Some(dish) = cook(&mut state) {
                        state.log(format!("{} a cuisine : {}.", c.name, dish.name()));
                    }
                }
            }
        } else if job == Job::Craft {
            c.status = "Fabrique";
            let station = buildings.get(target).map(|(_, b, _)| b.kind);
            if tr.translation.distance(target_pos) > 2.4 {
                move_toward(&mut tr, target_pos, 3.3 * spd_mult * dt, &mut c, &nav);
            } else if let Some(gear) = next_order(&state).filter(|_| station == Ok(BuildingType::Workshop)) {
                c.work_timer += c.practice(Skill::Construction, work, &mut state);
                c.progress = (c.work_timer / gear.work()).min(1.0);
                if c.work_timer >= gear.work() {
                    c.work_timer = 0.0;
                    if let Some(gear) = fill_order(&mut state) {
                        state.log(format!("{} a fabrique : {}.", c.name, gear.name()));
                        forged.push(gear);
                    }
                }
            } else if let Some((kind, good)) = station.ok().and_then(|k| next_good(&state, k).map(|g| (k, g))) {
                c.work_timer += c.practice(Skill::Construction, work, &mut state);
                c.progress = (c.work_timer / good.work()).min(1.0);
                if c.work_timer >= good.work() {
                    c.work_timer = 0.0;
                    if let Some(made) = make(&mut state, kind).filter(|g| *g != Good::Alloy) {
                        state.log(format!("{} a fabrique : {}.", c.name, made.name()));
                    }
                }
            }
        } else if job == Job::Hunt {
            c.status = "Chasse";
            if tr.translation.distance(target_pos) > c.attack_range() * 0.8 {
                move_toward(&mut tr, target_pos, 3.8 * spd_mult * dt, &mut c, &nav);
            } else {
                c.work_timer += dt;
                if c.work_timer >= 1.0 {
                    c.work_timer = 0.0;
                    // Un autre chasseur a pu l'abattre au même instant
                    if let Some((_, mut a, _)) = animals.get_mut(target).ok().filter(|(_, a, _)| a.hp > 0.0) {
                        vfx_ev.send_batch(c.weapon.effects(tr.translation + Vec3::Y * 1.15, target_pos + Vec3::Y * 0.7));
                        let damage = c.attack_damage() * state.research.damage_against(a.species);
                        a.hit(damage, target_pos, tr.translation);
                        c.practice(Skill::Combat, 2.0, &mut state);
                        if a.hp <= 0.0 {
                            c.load.meat += a.meat();
                            c.load.stow(Cargo::Meat, a.meat(), true);
                            state.log(format!("{} a abattu la bete et rapporte {:.0} viandes.", c.name, a.meat()));
                            state.collect_sample(a.species);
                            bring_down(&mut commands, target);
                        }
                    }
                }
            }
        } else if job == Job::Study {
            c.status = "Etudie";
            if tr.translation.distance(target_pos) > 2.4 {
                move_toward(&mut tr, target_pos, 3.3 * spd_mult * dt, &mut c, &nav);
            } else if let (Some(topic), Ok((_, lab, _))) = (state.research.topic(), buildings.get(target)) {
                let useful = c.practice(Skill::Science, work, &mut state) * lab.efficiency();
                let finished = state.research.advance(useful);
                c.progress = state.research.ratio(topic);
                match finished {
                    Some(Topic::Species(s)) => {
                        state.science += SPECIES_SCIENCE;
                        state.log(format!("{} identifie : {} ! {}.", c.name, s.real_name(), s.finding()));
                    }
                    Some(Topic::Project(p)) => state.log(format!("Projet termine : {}. {}.", p.name(), p.effect())),
                    Some(Topic::Tech(t)) => {
                        state.log(format!("Technologie acquise : {}. Permet : {}.", t.name(), t.grants()));
                    }
                    None => {}
                }
            }
        } else if matches!(job, Job::Build | Job::Repair) {
            let (b_ent, b_pos, is_build) = (target, target_pos, job == Job::Build);
            c.status = if is_build { "Construit" } else { "Repare" };
            if tr.translation.distance(b_pos) > 2.5 {
                move_toward(&mut tr, b_pos, 3.3 * spd_mult * dt, &mut c, &nav);
            } else if let Ok((_, mut b, _)) = buildings.get_mut(b_ent) {
                let work = c.practice(Skill::Construction, work, &mut state);
                if is_build {
                    b.progress = (b.progress + work / b.kind.build_work()).min(1.0);
                    b.hp = (b.max_hp * b.progress).max(1.0);
                    c.progress = b.progress;
                    if b.progress >= 1.0 {
                        b.status = BuildStatus::Built;
                        b.hp = b.max_hp;
                        state.built_count += 1;
                        state.log(format!("{} termine !", b.kind.name()));
                    }
                } else {
                    let amt = work * 14.0;
                    b.hp = (b.hp + amt).min(b.max_hp);
                    b.tilt *= 0.92;
                    c.progress = b.hp_ratio();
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
        } else if let Ok(mut field) = fields.get_mut(target) {
            c.status = if field.ripe() { "Recolte le champ" } else { "Seme" };
            if tr.translation.distance(target_pos) > 2.4 {
                move_toward(&mut tr, target_pos, 3.3 * spd_mult * dt, &mut c, &nav);
            } else {
                c.work_timer += c.practice(Skill::Botany, work, &mut state);
                c.progress = c.work_timer / 4.0;
                if c.work_timer >= 4.0 {
                    c.work_timer = 0.0;
                    field.work(&mut state);
                }
            }
        } else {
            let (n_ent, n_pos) = (target, target_pos);
            c.status = if job == Job::Gather { "Cueille" } else { "Extrait" };
            if tr.translation.distance(n_pos) > 2.2 {
                move_toward(&mut tr, n_pos, 3.1 * spd_mult * dt, &mut c, &nav);
            } else {
                c.work_timer += c.practice(job.skill(), work, &mut state);
                c.progress = c.work_timer / 3.8;
                if c.work_timer >= 3.8 {
                    c.work_timer = 0.0;
                    if let Ok((_, mut n, _)) = nodes.get_mut(n_ent) {
                        let take = n.amount.min(5.0);
                        n.amount -= take;
                        state.harvested_count += 1;
                        collect(&mut c, &mut state, n.kind, take, n.amount <= 0.0);
                        if n.amount <= 0.0 {
                            commands.entity(n_ent).despawn_recursive();
                        }
                    }
                }
            }
        }
    }

    for gear in forged {
        if let Some(name) = gear.give(colonists.iter_mut().map(|(_, c, _)| c)) {
            state.log(format!("{name} recoit : {}.", gear.name()));
        }
    }
    for (patient, amount, slip, kit) in treated {
        let Ok((_, mut c, _)) = colonists.get_mut(patient) else { continue };
        if !c.is_alive() || (kit && state.meds == 0) {
            continue;
        }
        if kit {
            state.meds -= 1;
        }
        let used = if kit { " (1 kit utilise)" } else { " a l'infirmerie" };
        if c.treat(amount, slip) {
            state.log(format!("Soins rates : la plaie de {} s'infecte. Il faut recommencer.", c.name));
        } else {
            state.log(format!("{} a ete soigne(e){used}.", c.name));
        }
    }

    if deaths > 0 {
        for (_, mut c, _) in &mut colonists {
            c.morale = (c.morale - 10.0 * deaths as f32).max(0.0);
            c.mood.remember(Cause::Grief);
        }
    }
}

fn nearest_of(places: &[Vec3], here: Vec3) -> Option<Vec3> {
    places.iter().copied().min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)))
}

fn has_food(state: &ColonyState) -> bool {
    state.pantry.total() > 0 || state.food >= RATION || state.meat >= RAW_MEAT
}

fn node_job(kind: NodeKind) -> Job {
    if kind.is_plant() { Job::Gather } else { Job::Mine }
}

/// Ce que rapporte une récolte de `take` unités ; `last` quand le gisement est épuisé.
fn collect(c: &mut Colonist, state: &mut ColonyState, kind: NodeKind, take: f32, last: bool) {
    if kind.is_plant() {
        state.life = (state.life - take * WILD_PLANT_COST).max(0.0);
    }
    // Tant que l'espèce n'est pas étudiée, on en rapporte surtout un échantillon
    let units = take;
    let mut take = take;
    if let Some(species) = kind.species() {
        state.collect_sample(species);
        take *= state.research.plant_yield(species);
        if !state.research.knows(species) && matches!(kind, NodeKind::Aloe | NodeKind::Lily) {
            return;
        }
    }
    match kind {
        NodeKind::Scrap => {
            c.load.scrap += take * c.mods().scrap;
            state.resonance += 0.4;
            if last {
                search_wreck(state, rand::random());
            }
        }
        NodeKind::Stone => { c.load.stone += take; state.resonance += 0.35; }
        NodeKind::Crystal => { c.load.crystal += take; state.resonance += 1.2; }
        NodeKind::Cactus => { c.load.water += take * 0.6; c.load.food += take * 0.6; }
        NodeKind::Gourd => c.load.water += take * 1.4,
        NodeKind::Ember => { c.load.food += take * 1.2; c.mood.remember(Cause::Berries); }
        NodeKind::Lily => state.resonance -= take * 0.8,
        NodeKind::Aloe => if last {
            c.load.meds += 1;
            state.log(format!("{} prepare un kit medical avec l'aloes de verre.", c.name));
        },
    }
    state.resonance = state.resonance.clamp(0.0, 100.0);
    c.load.stow(kind.into(), units, last);
}

/// Écarte doucement les colons qui se superposent.
fn separate_colonists(time: Res<Time>, state: Res<ColonyState>, nav: Res<Nav>, mut q: Query<(&Colonist, &mut Transform)>) {
    if state.paused { return; }
    let step = (time.delta_secs() * state.speed * 2.0).min(0.2);
    let mut pairs = q.iter_combinations_mut();
    while let Some([(ca, mut a), (cb, mut b)]) = pairs.fetch_next() {
        if !ca.is_present() || !cb.is_present() { continue; }
        let gap = (a.translation - b.translation).with_y(0.0);
        let dist = gap.length();
        if dist >= 1.0 { continue; }
        // Superposition parfaite : direction arbitraire mais propre à chaque colon
        let dir = if dist > 0.01 { gap / dist } else { Vec3::new(ca.walk_phase.cos(), 0.0, ca.walk_phase.sin()) };
        let push = dir * step.min((1.0 - dist) * 0.5);
        for (tr, delta) in [(&mut a, push), (&mut b, -push)] {
            // Jamais à travers une clôture
            if nav.climbs(tr.translation.xz(), (tr.translation + delta).xz()) {
                continue;
            }
            tr.translation += delta;
            tr.translation.y = height_at(tr.translation.x, tr.translation.z);
        }
    }
}

/// Avance d'un pas vers `goal`, en passant par les portails s'il y a des clôtures sur la route.
fn move_toward(tr: &mut Transform, goal: Vec3, step: f32, c: &mut Colonist, nav: &Nav) {
    let (goal, pace) = nav.next(&mut c.route, tr.translation, goal);
    let step = step * pace;
    let dir = (goal - tr.translation).with_y(0.0);
    let dist = dir.length();
    if dist > 0.1 {
        let d = dir / dist;
        tr.translation += d * dist.min(step);
        c.walk_phase += step * 3.0;
        tr.translation.y = height_at(tr.translation.x, tr.translation.z);
        let look = tr.translation + d;
        let y = tr.translation.y;
        tr.look_at(Vec3::new(look.x, y, look.z), Vec3::Y);
    }
}

fn colonist_combat(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut vfx_ev: EventWriter<SpawnVfxEvent>,
    mut colonists: Query<(&mut Colonist, &mut Transform)>,
    mut hostiles: Query<(Entity, &mut HostileCreature, &Transform), Without<Colonist>>,
) {
    let dt = if state.paused { 0.0 } else { time.delta_secs() * state.speed };
    if dt <= 0.0 { return; }

    for (mut c, mut ctr) in &mut colonists {
        if !c.is_present() { continue; }
        c.fire_cd = (c.fire_cd - dt).max(0.0);
        if c.fire_cd > 0.0 { continue; }
        let range = c.attack_range();
        if let Some((h_ent, mut h, htr)) = hostiles
            .iter_mut()
            .find(|(_, h, htr)| h.hp > 0.0 && htr.translation.distance(ctr.translation) <= range)
        {
            h.hp -= c.attack_damage() * state.research.damage_against(h.kind.species());
            c.practice(Skill::Combat, 2.0, &mut state);
            c.fire_cd = 1.05;
            let aim = htr.translation.with_y(ctr.translation.y);
            if aim.distance(ctr.translation) > 0.1 {
                ctr.look_at(aim, Vec3::Y);
            }
            vfx_ev.send_batch(c.weapon.effects(ctr.translation + Vec3::Y * 1.15, htr.translation + Vec3::Y * 0.7));
            if h.hp <= 0.0 {
                state.record_kill(h.kind.species());
                state.crystal += 3.0;
                bring_down(&mut commands, h_ent);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colonist() -> Colonist {
        Colonist::new("Test", "Test", Vec3::ZERO)
    }

    #[test]
    fn tearing_out_wild_plants_weakens_the_planet() {
        let (mut c, mut st) = (colonist(), ColonyState { life: 10.0, ..default() });
        collect(&mut c, &mut st, NodeKind::Stone, 50.0, false);
        assert_eq!(st.life, 10.0);
        collect(&mut c, &mut st, NodeKind::Cactus, 50.0, false);
        assert!((st.life - 9.4).abs() < 0.001, "{}", st.life);
        collect(&mut c, &mut st, NodeKind::Gourd, 5000.0, false);
        assert_eq!(st.life, 0.0);
    }

    #[test]
    fn exhausted_colonist_sleeps_until_rested() {
        let mut c = colonist();
        c.rest = 17.0;
        let mut steps = 0;
        while c.update_rest(0.05, true, 20.0, Slot::Free) {
            steps += 1;
            assert!(steps < 1000, "le colon ne se reveille jamais");
        }
        assert!(c.rest >= REST_WAKE_AT);
        assert!(!c.update_rest(0.05, true, 20.0, Slot::Free));
    }

    #[test]
    fn alert_or_order_wakes_a_sleeping_colonist() {
        let mut c = colonist();
        c.rest = 10.0;
        assert!(c.update_rest(0.05, true, 20.0, Slot::Free));
        assert!(!c.update_rest(0.05, false, 20.0, Slot::Sleep));
    }

    #[test]
    fn a_bleeding_colonist_weakens_until_treated_then_recovers_in_bed() {
        let mut c = colonist();
        c.body.catch(Ailment::Wound);
        for _ in 0..50 { c.convalesce(0.1); }
        assert!(c.health < 91.0 && c.needs_care() && c.body.pace() < 0.7);
        c.health = 40.0;
        assert!(!c.treat(35.0, false));
        assert!(c.health == 75.0 && !c.needs_care() && c.body.bedridden());
        c.status = "Alite (soins)";
        for _ in 0..110 { c.convalesce(0.1); }
        assert!(c.health == 100.0 && !c.body.is_ill());
    }

    #[test]
    fn hunger_and_thirst_kill() {
        let mut c = colonist();
        assert!(!c.suffer_deprivation(1.0));
        assert_eq!(c.health, 100.0);

        c.water = 0.0;
        assert!(c.suffer_deprivation(1.0));
        assert!(!c.suffer_deprivation(1.0), "un seul message par episode");
        assert_eq!(c.health, 88.0);
        c.food = 0.0;
        for _ in 0..10 { c.suffer_deprivation(1.0); }
        assert!(!c.is_alive());
    }

    #[test]
    fn comfort_lifts_the_mood_and_hardship_lowers_it() {
        let mut state = ColonyState::default();
        let (mut cosy, mut rough, mut calm) = (colonist(), colonist(), colonist());
        cosy.mood.remember(Cause::OwnRoom);
        cosy.eat(&mut state, Cause::AtTable);
        calm.traits = &[Trait::Optimist];
        for c in [&mut rough, &mut calm] {
            c.mood.remember(Cause::BareGround);
            c.body.catch(Ailment::Wound);
            c.rest = 10.0;
        }
        assert!(cosy.mood_target() > colonist().mood_target());
        assert!(rough.mood_target() < calm.mood_target() && calm.mood_target() < colonist().mood_target());
        cosy.morale = 90.0;
        rough.morale = 20.0;
        assert!(cosy.work_speed() > rough.work_speed());
    }

    #[test]
    fn each_character_breaks_in_its_own_way() {
        let (mut eater, mut fighter) = (colonist(), colonist());
        eater.traits = &[Trait::BigEater];
        fighter.skills = Skills::new([4; 7], [Interest::Likes; 7]);
        assert_eq!((eater.temper(), fighter.temper(), colonist().temper()), (Crisis::Binge, Crisis::Rage, Crisis::Withdraw));
    }

    #[test]
    fn skill_speeds_up_work_and_traits_change_needs() {
        let mut state = ColonyState::default();
        let (mut novice, mut expert) = (colonist(), colonist());
        novice.skills = Skills::new([0; 7], [Interest::Neutral; 7]);
        expert.skills = Skills::new([9; 7], [Interest::Neutral; 7]);
        assert!(expert.practice(Skill::Mining, 1.0, &mut state) > novice.practice(Skill::Mining, 1.0, &mut state));
        assert!(expert.attack_damage() > novice.attack_damage());

        let (mut tireless, mut sleepy) = (colonist(), colonist());
        tireless.traits = &[Trait::Tireless];
        sleepy.traits = &[Trait::HeavySleeper];
        tireless.update_rest(5.0, true, 0.0, Slot::Free);
        sleepy.update_rest(5.0, true, 0.0, Slot::Free);
        assert!(tireless.rest > sleepy.rest);
    }

    #[test]
    fn liked_work_lifts_morale_and_talents_double_the_pace() {
        let mut state = ColonyState::default();
        let (mut happy, mut grumpy) = (colonist(), colonist());
        happy.skills = Skills::new([4; 7], [Interest::Likes; 7]);
        grumpy.skills = Skills::new([4; 7], [Interest::Dislikes; 7]);
        let normal = happy.practice(Skill::Botany, 20.0, &mut state);
        grumpy.practice(Skill::Botany, 20.0, &mut state);
        assert!(happy.mood_target() > grumpy.mood_target());

        let mut gifted = colonist();
        gifted.traits = &[Trait::GreenThumb];
        assert_eq!(gifted.practice(Skill::Botany, 20.0, &mut state), normal * 2.0);
    }

    #[test]
    fn sleep_hours_fill_the_night_and_work_hours_cut_naps_short() {
        let (mut night, mut day) = (colonist(), colonist());
        night.rest = 60.0;
        assert!(night.update_rest(0.05, true, 28.0, Slot::Sleep), "va au lit sans etre epuise");
        day.rest = 60.0;
        assert!(!day.update_rest(0.05, true, 28.0, Slot::Work));
        day.rest = 10.0;
        while day.update_rest(0.05, true, 28.0, Slot::Work) {}
        assert!(day.rest < 60.0);
    }

    #[test]
    fn each_desert_plant_has_its_own_use() {
        let (mut c, mut st) = (colonist(), ColonyState::default());
        let (water, food, meds, mood) = (st.water, st.food, st.meds, c.mood_target());
        use crate::research::{research_knowing, Species};
        st.research = research_knowing(&[Species::Gourd, Species::Ember, Species::Aloe, Species::Lily]);
        st.resonance = 5.0;
        collect(&mut c, &mut st, NodeKind::Gourd, 5.0, false);
        assert_eq!(st.water, water, "rien avant d'avoir rapporte");
        c.load.put_away(&mut st);
        assert!(st.water > water && st.food == food);
        collect(&mut c, &mut st, NodeKind::Ember, 5.0, false);
        c.load.put_away(&mut st);
        assert!(st.food > food && c.mood_target() > mood);
        collect(&mut c, &mut st, NodeKind::Aloe, 5.0, false);
        c.load.put_away(&mut st);
        assert_eq!(st.meds, meds);
        collect(&mut c, &mut st, NodeKind::Aloe, 2.0, true);
        c.load.put_away(&mut st);
        assert_eq!(st.meds, meds + 1);
        collect(&mut c, &mut st, NodeKind::Lily, 5.0, false);
        collect(&mut c, &mut st, NodeKind::Lily, 5.0, true);
        assert_eq!(st.resonance, 0.0);
    }
}
