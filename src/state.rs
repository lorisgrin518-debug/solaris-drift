use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::expedition::Expeditions;
use crate::food::Pantry;
use crate::armory::Orders;
use crate::attacks::NextAttack;
use crate::heatwave::HeatWave;
use crate::meteors::Meteors;
use crate::industry::Goods;
use crate::research::{Research, Species, Tech, Topic};

pub use crate::map::{ground_pos, height_at};

pub const MAP_HALF: f32 = 110.0;

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum AppScreen {
    #[default]
    MainMenu,
    Playing,
    Paused,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Weather {
    Clear,
    Storm,
    Flare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingType {
    Solar,
    Battery,
    Pylon,
    Shelter,
    Condenser,
    Campfire,
    Depot,
    Collector,
    Wall,
    Turret,
    Absorber,
    Farm,
    Kitchen,
    Medbay,
    Workshop,
    Lab,
    Field,
    Room,
    Table,
    Leisure,
    Furnace,
    Bench,
    Fence,
    Watchtower,
    Gate,
}

/// Onglets du menu de construction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildCategory {
    Camp,
    Energy,
    Supplies,
    Production,
    Defense,
}

impl BuildCategory {
    pub const ALL: [Self; 5] = [Self::Camp, Self::Energy, Self::Supplies, Self::Production, Self::Defense];

    pub fn name(self) -> &'static str {
        match self {
            Self::Camp => "Camp",
            Self::Energy => "Energie",
            Self::Supplies => "Vivres",
            Self::Production => "Production",
            Self::Defense => "Defense",
        }
    }

    pub fn buildings(self) -> &'static [BuildingType] {
        use BuildingType::*;
        match self {
            Self::Camp => &[Shelter, Room, Table, Leisure, Campfire, Depot],
            Self::Energy => &[Solar, Battery],
            Self::Supplies => &[Condenser, Field, Farm, Kitchen],
            Self::Production => &[Lab, Furnace, Bench, Workshop, Medbay, Collector],
            Self::Defense => &[Fence, Gate, Wall, Watchtower, Turret, Absorber],
        }
    }
}

/// Secondes réelles que dure une heure de jeu en vitesse x1 : une journée prend dix minutes.
pub const HOUR: f32 = 25.0;

impl BuildingType {
    /// Travail de construction, en dixièmes d'heure pour un colon moyen : plus il y a de matériaux, plus c'est long.
    pub fn build_work(self) -> f32 {
        let (scrap, stone, crystal, bio) = self.cost();
        let goods: u32 = self.goods_cost().iter().sum();
        2.0 + 0.5 * (scrap + stone + crystal + bio + goods as f32)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Solar => "Panneau solaire",
            Self::Battery => "Batterie",
            Self::Pylon => "Pylone",
            Self::Shelter => "Abri d'ombre",
            Self::Condenser => "Condenseur",
            Self::Campfire => "Feu de camp",
            Self::Depot => "Depot",
            Self::Collector => "Collecteur",
            Self::Wall => "Mur basalte",
            Self::Fence => "Cloture",
            Self::Gate => "Portail",
            Self::Watchtower => "Tour de guet",
            Self::Turret => "Tourelle",
            Self::Absorber => "Absorbeur",
            Self::Farm => "Ombriere",
            Self::Kitchen => "Cuisine",
            Self::Medbay => "Infirmerie",
            Self::Workshop => "Atelier",
            Self::Lab => "Bureau de recherche",
            Self::Field => "Champ",
            Self::Room => "Chambre",
            Self::Table => "Table",
            Self::Leisure => "Coin detente",
            Self::Furnace => "Four",
            Self::Bench => "Etabli electronique",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::Solar => "Produit 18W le jour (pic en eruption)",
            Self::Battery => "Stocke 120Wh pour la nuit",
            Self::Pylon => "Etend le reseau electrique",
            Self::Shelter => "Les colons y dorment 2x plus vite",
            Self::Condenser => "Produit de l'eau (4W, a l'arret sans courant)",
            Self::Campfire => "Remonte le moral la nuit",
            Self::Depot => "Stockage : +150 max par ressource",
            Self::Collector => "Science + cristaux + 6W (bruyant)",
            Self::Wall => "Arrete les creatures au sol, 2 fois plus solide qu'une cloture",
            Self::Fence => "Arrete les creatures au sol tant qu'elle tient",
            Self::Gate => "Vos colons passent, les creatures non ; se pose aussi a la place d'une cloture",
            Self::Watchtower => "Un tireur y monte pendant une attaque : il voit loin et reste hors d'atteinte des creatures au sol",
            Self::Turret => "Defense auto contre la faune (6W)",
            Self::Absorber => "Etouffe le bruit du camp, qui attire les attaques (5W)",
            Self::Farm => "Produit 1 ration toutes les 2 heures, sans travail",
            Self::Kitchen => "Un colon y cuisine les plats demandes dans Fabriquer (3W)",
            Self::Medbay => "Un lit de soins : on y guerit plus vite, et sans kit (4W)",
            Self::Workshop => "Un colon y fabrique les armes, armures et kits commandes dans Fabriquer",
            Self::Lab => "Un colon y etudie especes et projets (bouton Recherche)",
            Self::Room => "Un lit prive pour un seul colon (moral +10)",
            Self::Table => "L'equipage vient y manger (moral +5)",
            Self::Leisure => "Jeux et musique aux heures de detente (moral +9)",
            Self::Field => "Un colon y seme et recolte la plante choisie",
            Self::Furnace => "Un colon y change la ferraille en alliage (reglage dans Fabriquer)",
            Self::Bench => "Un colon y assemble composants et processeurs (4W)",
        }
    }

    /// Coût (scrap, stone, crystal, water)
    pub fn cost(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Solar => (12.0, 0.0, 4.0, 0.0),
            Self::Battery => (0.0, 0.0, 4.0, 0.0),
            Self::Pylon => (6.0, 4.0, 0.0, 0.0),
            Self::Shelter => (15.0, 5.0, 0.0, 0.0),
            Self::Condenser => (20.0, 0.0, 3.0, 0.0),
            Self::Campfire => (0.0, 8.0, 0.0, 0.0),
            Self::Depot => (10.0, 10.0, 0.0, 0.0),
            Self::Collector => (0.0, 0.0, 8.0, 0.0),
            Self::Wall => (0.0, 6.0, 0.0, 0.0),
            Self::Fence => (3.0, 0.0, 0.0, 0.0),
            Self::Gate => (8.0, 0.0, 0.0, 0.0),
            Self::Watchtower => (18.0, 8.0, 0.0, 0.0),
            Self::Turret => (0.0, 0.0, 0.0, 0.0),
            Self::Absorber => (0.0, 0.0, 15.0, 0.0),
            Self::Farm => (10.0, 0.0, 0.0, 10.0),
            Self::Kitchen => (12.0, 8.0, 0.0, 0.0),
            Self::Medbay => (16.0, 0.0, 4.0, 0.0),
            Self::Workshop => (18.0, 0.0, 6.0, 0.0),
            Self::Lab => (14.0, 6.0, 0.0, 0.0),
            Self::Field => (6.0, 4.0, 0.0, 0.0),
            Self::Room => (14.0, 8.0, 0.0, 0.0),
            Self::Table => (8.0, 4.0, 0.0, 0.0),
            Self::Leisure => (10.0, 0.0, 4.0, 0.0),
            Self::Furnace => (5.0, 20.0, 0.0, 0.0),
            Self::Bench => (0.0, 0.0, 4.0, 0.0),
        }
    }

    /// Matériaux transformés, dans l'ordre de `Good::ALL` : alliages, composants, processeurs.
    pub fn goods_cost(self) -> [u32; 3] {
        match self {
            Self::Bench => [10, 0, 0],
            Self::Battery => [10, 2, 0],
            Self::Collector => [10, 1, 0],
            Self::Absorber => [10, 1, 0],
            Self::Turret => [20, 0, 1],
            _ => [0; 3],
        }
    }

    pub fn max_hp(self) -> f32 {
        match self {
            Self::Wall => 260.0,
            Self::Fence => 120.0,
            Self::Gate => 160.0,
            Self::Watchtower => 150.0,
            Self::Depot => 150.0,
            Self::Shelter => 120.0,
            Self::Turret => 110.0,
            Self::Workshop | Self::Bench => 100.0,
            Self::Furnace => 140.0,
            Self::Medbay => 95.0,
            Self::Collector | Self::Battery => 90.0,
            Self::Kitchen | Self::Lab => 85.0,
            Self::Condenser => 80.0,
            Self::Solar => 75.0,
            Self::Absorber | Self::Farm | Self::Field => 70.0,
            Self::Pylon | Self::Leisure => 65.0,
            Self::Room => 110.0,
            Self::Campfire | Self::Table => 60.0,
        }
    }

    pub fn power_gen(self) -> f32 {
        match self {
            Self::Solar => 18.0,
            Self::Collector => 6.0,
            _ => 0.0,
        }
    }

    pub fn power_use(self) -> f32 {
        match self {
            Self::Turret => 6.0,
            Self::Absorber => 5.0,
            Self::Condenser | Self::Medbay | Self::Bench => 4.0,
            Self::Kitchen => 3.0,
            _ => 0.0,
        }
    }

    /// Arrête les créatures au sol ; se tourne et s'aligne en ligne.
    pub fn is_barrier(self) -> bool {
        self.stops_crew() || self == Self::Gate
    }

    /// Arrête aussi les colons, qui doivent passer par un portail.
    pub fn stops_crew(self) -> bool {
        matches!(self, Self::Fence | Self::Wall)
    }

    pub fn radius(self) -> f32 {
        match self {
            Self::Shelter | Self::Depot | Self::Farm | Self::Field => 2.0,
            Self::Furnace => 1.6,
            Self::Wall | Self::Fence | Self::Gate | Self::Watchtower | Self::Workshop | Self::Bench | Self::Medbay | Self::Lab | Self::Room | Self::Leisure => 1.7,
            Self::Solar | Self::Kitchen | Self::Collector => 1.5,
            Self::Pylon => 1.0,
            _ => 1.3,
        }
    }
}

/// Stock possible sans dépôt, et supplément apporté par chaque dépôt debout.
pub const BASE_STORAGE: f32 = 50.0;
pub const DEPOT_STORAGE: f32 = 150.0;
/// Capacité d'une batterie (Wh).
pub const BATTERY_WH: f32 = 120.0;

/// Fait évoluer le réseau pendant `hours` : le surplus charge les batteries, le déficit les vide.
/// Renvoie la nouvelle charge et si les bâtiments sont alimentés.
pub fn step_grid(stored: f32, capacity: f32, gen: f32, usage: f32, hours: f32) -> (f32, bool) {
    let stored = (stored + (gen - usage) * hours).clamp(0.0, capacity);
    (stored, gen >= usage || stored > 0.0)
}

#[derive(Resource, Serialize, Deserialize, Clone)]
pub struct ColonyState {
    pub day: u32,
    pub hour: f32,
    pub speed: f32,
    pub paused: bool,
    pub weather: Weather,
    pub weather_timer: f32,
    pub temp_c: f32,
    pub resonance: f32,
    /// Verdure de la vallée, de 0 à 100, et changements de décor déjà annoncés. Absents des premières sauvegardes.
    #[serde(default)]
    pub life: f32,
    #[serde(default)]
    pub life_stage: usize,
    /// Faux dans les parties d'avant les technologies.
    #[serde(default)]
    pub tech_tree: bool,
    #[serde(default)]
    pub attack: NextAttack,
    #[serde(default)]
    pub heat_wave: HeatWave,
    #[serde(default)]
    pub meteors: Meteors,
    #[serde(default)]
    pub regrow_timer: f32,
    pub alert: bool,
    pub scrap: f32,
    pub stone: f32,
    pub crystal: f32,
    pub water: f32,
    pub food: f32,
    pub meat: f32,
    pub pantry: Pantry,
    #[serde(default)]
    pub goods: Goods,
    /// Armes, armures et kits commandés à l'Atelier.
    #[serde(default)]
    pub orders: Orders,
    /// Épaves vidées jusqu'ici.
    #[serde(default)]
    pub wrecks: u32,
    pub meds: u32,
    pub science: f32,
    pub power_gen: f32,
    pub power_use: f32,
    /// Énergie stockée dans les batteries (Wh) et capacité totale.
    pub power_stored: f32,
    pub power_capacity: f32,
    pub grid_ok: bool,
    /// Quantité maximale stockable de chaque ressource (dépend des dépôts).
    pub storage_cap: f32,
    /// Heures à tenir avant l'arrivée des secours, une fois les 3 monolithes actifs.
    pub relay_hours: f32,
    pub won: bool,
    pub monoliths_active: u32,
    pub built_count: u32,
    pub harvested_count: u32,
    pub research: Research,
    pub expeditions: Expeditions,
    pub kills: HashMap<Species, u32>,
    /// Heures écoulées depuis que les troupeaux sont incomplets.
    pub herd_timer: f32,
    pub logs: Vec<String>,
}

impl Default for ColonyState {
    fn default() -> Self {
        Self {
            day: 1,
            hour: 7.5,
            speed: 1.0,
            paused: false,
            weather: Weather::Clear,
            weather_timer: 95.0,
            temp_c: 26.0,
            resonance: 10.0,
            life: 0.0,
            life_stage: 0,
            tech_tree: true,
            attack: NextAttack::default(),
            heat_wave: HeatWave::default(),
            meteors: Meteors::default(),
            regrow_timer: 0.0,
            alert: false,
            scrap: 55.0,
            stone: 35.0,
            crystal: 15.0,
            water: 35.0,
            food: 35.0,
            meat: 0.0,
            pantry: Pantry::default(),
            goods: Goods::default(),
            orders: Orders::default(),
            wrecks: 0,
            meds: 2,
            science: 0.0,
            power_gen: 18.0,
            power_use: 4.0,
            power_stored: 0.0,
            power_capacity: 0.0,
            grid_ok: true,
            storage_cap: BASE_STORAGE + DEPOT_STORAGE,
            relay_hours: 12.0,
            won: false,
            monoliths_active: 0,
            built_count: 0,
            harvested_count: 0,
            research: Research::default(),
            expeditions: Expeditions::default(),
            kills: HashMap::new(),
            herd_timer: 0.0,
            logs: vec![
                "Atterrissage force sur Khepri-IV !".into(),
                "Selectionnez un colon (portrait ou en 3D), puis clic droit pour donner un ordre.".into(),
            ],
        }
    }
}

impl ColonyState {
    /// Rapporte un échantillon d'une espèce encore inconnue.
    pub fn collect_sample(&mut self, species: Species) {
        if self.research.add_sample(species) {
            self.log(format!("Echantillon : {}. A etudier au Bureau de recherche.", species.provisional_name()));
        }
    }

    pub fn record_kill(&mut self, species: Species) {
        *self.kills.entry(species).or_insert(0) += 1;
        self.collect_sample(species);
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        let entry = format!("J{} {:02}h | {}", self.day, self.hour as u32, msg.into());
        self.logs.insert(0, entry);
        self.logs.truncate(6);
    }

    pub fn is_night(&self) -> bool {
        self.hour < 6.0 || self.hour > 20.0
    }

    pub fn can_build(&self, kind: BuildingType) -> bool {
        let (scrap, stone, crystal, water) = kind.cost();
        let raw = self.scrap >= scrap && self.stone >= stone && self.crystal >= crystal && self.water >= water;
        raw && self.goods.covers(kind.goods_cost())
    }

    pub fn pay_for(&mut self, kind: BuildingType) {
        let (scrap, stone, crystal, water) = kind.cost();
        self.scrap -= scrap;
        self.stone -= stone;
        self.crystal -= crystal;
        self.water -= water;
        self.goods.take(kind.goods_cost());
    }

    pub fn current_objective(&self) -> String {
        if self.monoliths_active >= 3 && !self.won {
            format!("5. Relais actif ! Survivez encore {:.0}h jusqu'a l'arrivee des secours", self.relay_hours.ceil())
        } else if self.won {
            "Equipage secouru. Khepri-IV est a vous !".into()
        } else if self.harvested_count < 2 {
            "1. Recolter des ressources (clic droit sur un filon ou laisser vos colons travailler)".into()
        } else if self.built_count < 1 {
            "2. Construire un Bureau de recherche (Production, puis clic gauche au sol)".into()
        } else if !Tech::ALL.iter().any(|t| self.research.is_done(Topic::Tech(*t))) {
            "3. Ouvrir Recherche et etudier une technologie pour debloquer des batiments".into()
        } else {
            "4. Explorer la carte et activer les 3 Monolithes anciens (ou purger un nid)".into()
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum WeaponKind {
    Knife,
    Spear,
    Bow,
    LaserPistol,
    PlasmaRifle,
}

impl WeaponKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Knife => "Couteau",
            Self::Spear => "Lance",
            Self::Bow => "Arc",
            Self::LaserPistol => "Pistolet laser",
            Self::PlasmaRifle => "Fusil a plasma",
        }
    }
    pub fn dmg(self) -> f32 {
        match self {
            Self::Knife => 8.0,
            Self::Spear => 16.0,
            Self::Bow => 12.0,
            Self::LaserPistol => 14.0,
            Self::PlasmaRifle => 28.0,
        }
    }
    pub fn range(self) -> f32 {
        match self {
            Self::Knife => 2.6,
            Self::Spear => 3.6,
            Self::Bow => 12.0,
            Self::LaserPistol => 11.0,
            Self::PlasmaRifle => 16.5,
        }
    }
    /// Se bat au contact.
    pub fn is_melee(self) -> bool {
        matches!(self, Self::Knife | Self::Spear)
    }
    /// De la moins bonne à la meilleure.
    pub fn rank(self) -> i32 {
        self as i32
    }
    /// Ce que l'on voit d'un coup porté.
    pub fn effects(self, from: Vec3, to: Vec3) -> Vec<SpawnVfxEvent> {
        let color = if self == Self::PlasmaRifle { Color::srgb(0.22, 0.95, 1.0) } else { Color::srgb(1.0, 0.80, 0.25) };
        match self {
            Self::Knife | Self::Spear => vec![SpawnVfxEvent::Spark { pos: to, color: Color::srgb(0.85, 0.42, 0.30) }],
            Self::Bow => vec![SpawnVfxEvent::Arrow { from, to }],
            Self::LaserPistol | Self::PlasmaRifle => vec![SpawnVfxEvent::Laser { from, to, color }, SpawnVfxEvent::Spark { pos: to, color }],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ArmorKind {
    Suit,
    CompositeArmor,
}

impl ArmorKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Suit => "Combinaison",
            Self::CompositeArmor => "Armure composite",
        }
    }
    pub fn dmg_mult(self) -> f32 {
        match self {
            Self::Suit => 1.0,
            Self::CompositeArmor => 0.55,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DilemmaChoice {
    pub title: &'static str,
    pub desc: &'static str,
    pub option_a: &'static str,
    pub option_b: &'static str,
    pub id: u8,
}

#[derive(Resource, Default)]
pub struct ActiveDilemma {
    pub current: Option<DilemmaChoice>,
    pub timer: f32,
    pub next_index: usize,
}

pub const DILEMMAS: [DilemmaChoice; 3] = [
    DilemmaChoice {
        id: 1,
        title: "CAPSULE DE SECOURS ORBITALE",
        desc: "Une capsule de votre vaisseau s'est ecrasee dans les dunes. Sa balise gronde deja.",
        option_a: "Forcer la soute (+25 Ferr., +2 Kits med., +3 Repas, ASSAUT!)",
        option_b: "Scanner la balise a distance (+35 Science, +12 Cristal)",
    },
    DilemmaChoice {
        id: 2,
        title: "SURCHARGE SOLAIRE IMMINENTE",
        desc: "Une vague magnetique traverse Khepri-IV. Vos capteurs peuvent capter l'energie ou la dissiper.",
        option_a: "Capturer la vague (+18 Cristal, +25 Science, mais du bruit)",
        option_b: "Proteger les condenseurs (+18 Eau, moins de bruit)",
    },
    DilemmaChoice {
        id: 3,
        title: "MIGRATION DE DROMACRISTAUX",
        desc: "Un troupeau pacifique traverse l'oasis. Vos botanistes proposent un echange d'eau.",
        option_a: "Partager l'eau (-10 Eau -> +22 Rations, +2 Repas, +15 Science)",
        option_b: "Observer sans intervenir (+12 Science, +8 Cristal)",
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelectedKind {
    Colonist(Entity),
    Building(Entity),
    Resource(Entity),
    Nest(Entity),
    Monolith(Entity),
    Animal(Entity),
}

impl SelectedKind {
    pub fn entity(self) -> Entity {
        match self {
            Self::Colonist(e) | Self::Building(e) | Self::Resource(e) | Self::Nest(e) | Self::Monolith(e) | Self::Animal(e) => e,
        }
    }
}

/// Onglets du tableau d'équipage.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CrewTab {
    #[default]
    Priorities,
    Schedule,
    Mood,
}

#[derive(Resource, Default)]
pub struct Selection {
    pub build_mode: Option<BuildingType>,
    /// Orientation du prochain mur ou de la prochaine clôture.
    pub build_turn: f32,
    pub selected: Option<SelectedKind>,
    /// Dernier colon sélectionné : le menu lui confie le travail.
    pub leader: Option<Entity>,
    pub cursor_world: Option<Vec3>,
    pub crafting_open: bool,
    pub crew_open: bool,
    pub crew_tab: CrewTab,
    pub research_open: bool,
    pub expedition_open: bool,
    pub open_category: Option<BuildCategory>,
}

#[derive(Event)]
pub struct DamageBuildingEvent {
    pub target: Entity,
    pub amount: f32,
    pub from: Vec3,
}

#[derive(Event)]
pub struct TriggerRaidEvent {
    pub size: usize,
    pub label: String,
}

#[derive(Event, Clone, Copy)]
pub enum SpawnVfxEvent {
    Laser { from: Vec3, to: Vec3, color: Color },
    Spark { pos: Vec3, color: Color },
    Arrow { from: Vec3, to: Vec3 },
    MovePing { pos: Vec3 },
    /// Traînée de feu d'une météorite, puis son impact.
    Trail { pos: Vec3 },
    Impact { pos: Vec3 },
}
