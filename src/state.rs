use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const MAP_HALF: f32 = 110.0;

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum AppScreen {
    #[default]
    MainMenu,
    Playing,
    Paused,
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
}

impl BuildingType {
    pub const ALL: [BuildingType; 12] = [
        Self::Shelter, Self::Condenser, Self::Solar, Self::Battery,
        Self::Campfire, Self::Depot, Self::Collector, Self::Farm,
        Self::Wall, Self::Turret, Self::Absorber, Self::Medbay,
    ];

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
            Self::Turret => "Tourelle",
            Self::Absorber => "Absorbeur",
            Self::Farm => "Ombriere",
            Self::Kitchen => "Cuisine",
            Self::Medbay => "Infirmerie",
            Self::Workshop => "Atelier",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::Solar => "Produit 18W le jour (pic en eruption)",
            Self::Battery => "Stocke 120Wh pour la nuit",
            Self::Pylon => "Etend le reseau electrique",
            Self::Shelter => "Repos a l'ombre + protection chaleur",
            Self::Condenser => "Produit de l'eau (4W)",
            Self::Campfire => "Moral + chaleur nocturne",
            Self::Depot => "Stockage central de ressources",
            Self::Collector => "Science + cristaux + 6W (bruyant)",
            Self::Wall => "Bloque la faune hostile",
            Self::Turret => "Defense auto contre la faune (6W)",
            Self::Absorber => "Reduit la Resonance du desert (5W)",
            Self::Farm => "Cultive de la nourriture",
            Self::Kitchen => "Cuisine des repas chauds (3W)",
            Self::Medbay => "Soigne les colons blesses (4W)",
            Self::Workshop => "Fabrique equipement et soins (5W)",
        }
    }

    /// Coût (scrap, stone, crystal, water)
    pub fn cost(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Solar => (12.0, 0.0, 4.0, 0.0),
            Self::Battery => (15.0, 0.0, 8.0, 0.0),
            Self::Pylon => (6.0, 4.0, 0.0, 0.0),
            Self::Shelter => (15.0, 5.0, 0.0, 0.0),
            Self::Condenser => (20.0, 0.0, 3.0, 0.0),
            Self::Campfire => (0.0, 8.0, 0.0, 0.0),
            Self::Depot => (10.0, 10.0, 0.0, 0.0),
            Self::Collector => (15.0, 0.0, 8.0, 0.0),
            Self::Wall => (0.0, 6.0, 0.0, 0.0),
            Self::Turret => (20.0, 0.0, 10.0, 0.0),
            Self::Absorber => (10.0, 0.0, 15.0, 0.0),
            Self::Farm => (10.0, 0.0, 0.0, 10.0),
            Self::Kitchen => (12.0, 8.0, 0.0, 0.0),
            Self::Medbay => (16.0, 0.0, 4.0, 0.0),
            Self::Workshop => (18.0, 0.0, 6.0, 0.0),
        }
    }

    pub fn max_hp(self) -> f32 {
        match self {
            Self::Wall => 260.0,
            Self::Depot => 150.0,
            Self::Shelter => 120.0,
            Self::Turret => 110.0,
            Self::Workshop => 100.0,
            Self::Medbay => 95.0,
            Self::Collector | Self::Battery => 90.0,
            Self::Kitchen => 85.0,
            Self::Condenser => 80.0,
            Self::Solar => 75.0,
            Self::Absorber | Self::Farm => 70.0,
            Self::Pylon => 65.0,
            Self::Campfire => 60.0,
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
            Self::Workshop | Self::Absorber => 5.0,
            Self::Condenser | Self::Medbay => 4.0,
            Self::Kitchen => 3.0,
            _ => 0.0,
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Self::Shelter | Self::Depot | Self::Farm => 2.0,
            Self::Wall | Self::Workshop | Self::Medbay => 1.7,
            Self::Solar | Self::Kitchen | Self::Collector => 1.5,
            Self::Pylon => 1.0,
            _ => 1.3,
        }
    }
}

#[derive(Resource, Serialize, Deserialize)]
pub struct ColonyState {
    pub day: u32,
    pub hour: f32,
    pub speed: f32,
    pub paused: bool,
    pub weather: Weather,
    pub weather_timer: f32,
    pub temp_c: f32,
    pub resonance: f32,
    pub alert: bool,
    pub scrap: f32,
    pub stone: f32,
    pub crystal: f32,
    pub water: f32,
    pub food: f32,
    pub meals: u32,
    pub meds: u32,
    pub science: f32,
    pub power_gen: f32,
    pub power_use: f32,
    pub monoliths_active: u32,
    pub built_count: u32,
    pub harvested_count: u32,
    pub seen_species: HashSet<String>,
    pub kills: HashMap<String, u32>,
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
            alert: false,
            scrap: 55.0,
            stone: 35.0,
            crystal: 15.0,
            water: 35.0,
            food: 35.0,
            meals: 4,
            meds: 2,
            science: 0.0,
            power_gen: 18.0,
            power_use: 4.0,
            monoliths_active: 0,
            built_count: 0,
            harvested_count: 0,
            seen_species: HashSet::new(),
            kills: HashMap::new(),
            logs: vec![
                "Atterrissage force sur Khepri-IV !".into(),
                "Selectionnez un colon a gauche ou en 3D, puis clic droit pour donner un ordre.".into(),
            ],
        }
    }
}

impl ColonyState {
    pub fn log(&mut self, msg: impl Into<String>) {
        let entry = format!("J{} {:02}h | {}", self.day, self.hour as u32, msg.into());
        self.logs.insert(0, entry);
        self.logs.truncate(6);
    }

    pub fn is_night(&self) -> bool {
        self.hour < 6.0 || self.hour > 20.0
    }

    pub fn can_afford(&self, cost: (f32, f32, f32, f32)) -> bool {
        self.scrap >= cost.0 && self.stone >= cost.1 && self.crystal >= cost.2 && self.water >= cost.3
    }

    pub fn pay(&mut self, cost: (f32, f32, f32, f32)) {
        self.scrap -= cost.0;
        self.stone -= cost.1;
        self.crystal -= cost.2;
        self.water -= cost.3;
    }

    pub fn current_objective(&self) -> &'static str {
        if self.harvested_count < 2 {
            "1. Recolter des ressources (clic droit sur un filon ou laisser vos colons travailler)"
        } else if self.built_count < 1 {
            "2. Construire un batiment (choisir dans la barre en bas puis clic gauche au sol)"
        } else if self.monoliths_active < 3 {
            "3. Explorer la carte et activer les 3 Monolithes anciens (ou purger un nid)"
        } else {
            "Relais orbital actif ! Vous avez maitrise Khepri-IV."
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelectedKind {
    Colonist(Entity),
    Building(Entity),
    Resource(Entity),
    Nest(Entity),
    Monolith(Entity),
}

#[derive(Resource, Default)]
pub struct Selection {
    pub build_mode: Option<BuildingType>,
    pub selected: Option<SelectedKind>,
    pub cursor_world: Option<Vec3>,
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

// --- Relief procédural déterministe des dunes de Khepri-IV ---
fn hash2(x: f32, z: f32) -> f32 {
    let s = (x * 127.1 + z * 311.7).sin() * 43758.5453;
    s - s.floor()
}

fn smooth_noise(x: f32, z: f32) -> f32 {
    let xi = x.floor();
    let zi = z.floor();
    let xf = x - xi;
    let zf = z - zi;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = zf * zf * (3.0 - 2.0 * zf);
    let a = hash2(xi, zi);
    let b = hash2(xi + 1.0, zi);
    let c = hash2(xi, zi + 1.0);
    let d = hash2(xi + 1.0, zi + 1.0);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

pub fn height_at(x: f32, z: f32) -> f32 {
    let mut h = smooth_noise(x * 0.03, z * 0.03) * 6.0
        + smooth_noise(x * 0.08, z * 0.08) * 2.0
        + smooth_noise(x * 0.2, z * 0.2) * 0.4;
    h += (x * 0.05 + z * 0.02).sin() * 1.5;
    let d = x.hypot(z);
    h *= (0.25 + d / 40.0).min(1.0);
    let od = (x + 18.0).hypot(z - 12.0);
    if od < 9.0 {
        h -= (1.0 - od / 9.0) * 1.1;
    }
    h - 3.0
}

pub fn ground_pos(x: f32, z: f32, y_offset: f32) -> Vec3 {
    Vec3::new(x, height_at(x, z) + y_offset, z)
}
