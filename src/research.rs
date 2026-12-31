//! Recherche : espèces inconnues à étudier et projets payés en Science (règles pures, sans affichage).
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::armory::Gear;
use crate::state::BuildingType;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Species {
    Gourd,
    Aloe,
    Lily,
    Ember,
    Dromacristal,
    Fennec,
    Carapace,
    Skitter,
    Spitter,
    Burrower,
    Wasp,
    Brute,
    Golem,
}

impl Species {
    pub const ALL: [Self; 13] = [
        Self::Gourd, Self::Aloe, Self::Lily, Self::Ember,
        Self::Dromacristal, Self::Fennec, Self::Carapace,
        Self::Skitter, Self::Spitter, Self::Burrower, Self::Wasp, Self::Brute, Self::Golem,
    ];

    pub fn real_name(self) -> &'static str {
        match self {
            Self::Gourd => "Gourde des sables",
            Self::Aloe => "Aloes de verre",
            Self::Lily => "Lys-echo",
            Self::Ember => "Buisson-braise",
            Self::Dromacristal => "Dromacristal",
            Self::Fennec => "Fennec solaire",
            Self::Carapace => "Carapace-prisme",
            Self::Skitter => "Trotteur cristallin",
            Self::Spitter => "Cracheur acide",
            Self::Burrower => "Fouisseur des dunes",
            Self::Wasp => "Guepe solaire",
            Self::Brute => "Broyeur des dunes",
            Self::Golem => "Golem piezo",
        }
    }

    /// Nom donné par l'équipage avant toute étude.
    pub fn provisional_name(self) -> &'static str {
        match self {
            Self::Gourd => "Gros bulbe orange",
            Self::Aloe => "Plante aux lames vertes",
            Self::Lily => "Fleur violette",
            Self::Ember => "Arbuste a baies rouges",
            Self::Dromacristal => "Grand herbivore bossu",
            Self::Fennec => "Petit coureur roux",
            Self::Carapace => "Animal a carapace",
            Self::Skitter => "Petite bete violette",
            Self::Spitter => "Bete verte qui crache",
            Self::Burrower => "Bete brune des sables",
            Self::Wasp => "Insecte volant jaune",
            Self::Brute => "Grosse bete sombre",
            Self::Golem => "Colosse turquoise",
        }
    }

    /// Ce que l'étude apprend à l'équipage.
    pub fn finding(self) -> &'static str {
        match self {
            Self::Gourd => "Pleine d'eau : recolte doublee ; se cultive",
            Self::Aloe => "1 kit medical par plante ; se cultive",
            Self::Lily => "Etouffe le bruit du camp ; se cultive",
            Self::Ember => "Recolte doublee, moral + ; se cultive",
            Self::Dromacristal | Self::Fennec | Self::Carapace => "Apprivoise, il produit 50% de rations en plus",
            _ => "Points faibles connus : degats +25%",
        }
    }

    /// Sans étude, l'équipage ne sait rien tirer de cette plante.
    fn useless_unknown(self) -> bool {
        matches!(self, Self::Aloe | Self::Lily)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Project {
    DewFilters,
    FieldMedicine,
    Irrigation,
    SolarCells,
}

impl Project {
    pub const ALL: [Self; 4] = [Self::DewFilters, Self::FieldMedicine, Self::Irrigation, Self::SolarCells];

    pub fn name(self) -> &'static str {
        match self {
            Self::DewFilters => "Filtres a rosee",
            Self::FieldMedicine => "Medecine de terrain",
            Self::Irrigation => "Irrigation lente",
            Self::SolarCells => "Cellules ambrees",
        }
    }

    pub fn effect(self) -> &'static str {
        match self {
            Self::DewFilters => "Condenseurs : eau +40%",
            Self::FieldMedicine => "Kits medicaux : +20 sante",
            Self::Irrigation => "Champs et ombrieres : +50%",
            Self::SolarCells => "Panneaux solaires : +25%",
        }
    }

    pub fn cost(self) -> f32 {
        match self {
            Self::DewFilters | Self::FieldMedicine => 20.0,
            Self::Irrigation => 25.0,
            Self::SolarCells => 30.0,
        }
    }
}

/// Technologie : ne coûte que du temps de travail, et débloque des bâtiments.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Tech {
    Construction,
    Fortifications,
    Weaponsmithing,
    ElectricGrid,
    SolarPanels,
    EnergyStorage,
    FirstAid,
    ShadeFarming,
    Crystals,
    Turrets,
    MetalRefining,
    Electronics,
    CpuAssembly,
    PlasmaWeapons,
}

impl Tech {
    pub const ALL: [Self; 14] = [
        Self::Construction, Self::Fortifications, Self::Weaponsmithing, Self::MetalRefining, Self::ElectricGrid, Self::Electronics,
        Self::CpuAssembly, Self::Turrets, Self::PlasmaWeapons, Self::SolarPanels, Self::EnergyStorage, Self::Crystals, Self::FirstAid, Self::ShadeFarming,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Construction => "Bases de construction",
            Self::Fortifications => "Fortifications",
            Self::Weaponsmithing => "Armurerie",
            Self::ElectricGrid => "Reseau electrique",
            Self::SolarPanels => "Panneaux solaires",
            Self::EnergyStorage => "Stockage d'energie",
            Self::FirstAid => "Premiers soins",
            Self::ShadeFarming => "Cultures a l'ombre",
            Self::Crystals => "Etude des cristaux",
            Self::Turrets => "Tourelles automatiques",
            Self::MetalRefining => "Affinage du metal",
            Self::Electronics => "Electronique",
            Self::CpuAssembly => "Assemblage de processeurs",
            Self::PlasmaWeapons => "Armes a plasma",
        }
    }

    pub fn unlocks(self) -> &'static [BuildingType] {
        use BuildingType::*;
        match self {
            Self::Construction => &[Room, Leisure],
            Self::Fortifications => &[Watchtower, Wall],
            Self::ElectricGrid => &[Condenser, Kitchen],
            Self::SolarPanels => &[Solar],
            Self::EnergyStorage => &[Battery],
            Self::FirstAid => &[Medbay],
            Self::ShadeFarming => &[Farm],
            Self::Crystals => &[Collector, Absorber],
            Self::Turrets => &[Turret],
            Self::MetalRefining => &[Furnace],
            Self::Electronics => &[Bench],
            Self::CpuAssembly | Self::Weaponsmithing | Self::PlasmaWeapons => &[],
        }
    }

    /// Ce que la technologie permet, en clair.
    pub fn grants(self) -> String {
        let gear = Gear::ALL.into_iter().filter(|g| g.tech() == Some(self)).map(Gear::name);
        let cpu = (self == Self::CpuAssembly).then_some("Processeur, a l'etabli electronique");
        self.unlocks().iter().map(|b| b.name()).chain(gear).chain(cpu).collect::<Vec<_>>().join(", ")
    }

    /// Heures de travail pour un chercheur moyen.
    pub fn hours(self) -> f32 {
        match self {
            Self::SolarPanels => 4.0,
            Self::ShadeFarming => 6.0,
            Self::Crystals => 10.0,
            Self::Electronics => 12.0,
            Self::CpuAssembly => 16.0,
            Self::Turrets => 48.0,
            Self::PlasmaWeapons => 24.0,
            _ => 8.0,
        }
    }

    fn after(self) -> &'static [Tech] {
        match self {
            Self::SolarPanels => &[Self::ElectricGrid],
            Self::Electronics => &[Self::MetalRefining, Self::ElectricGrid],
            Self::EnergyStorage | Self::Crystals | Self::CpuAssembly => &[Self::Electronics],
            Self::PlasmaWeapons => &[Self::Weaponsmithing, Self::Electronics],
            Self::Turrets => &[Self::Weaponsmithing, Self::MetalRefining, Self::ElectricGrid],
            _ => &[],
        }
    }

    /// Plante à avoir trouvée avant de pouvoir commencer.
    fn sample(self) -> Option<Species> {
        match self {
            Self::FirstAid => Some(Species::Aloe),
            Self::ShadeFarming => Some(Species::Gourd),
            _ => None,
        }
    }

    /// Il faut avoir eu un processeur en main pour comprendre comment il marche.
    fn needs_cpu(self) -> bool {
        matches!(self, Self::CpuAssembly | Self::Turrets)
    }

    /// Technologie à étudier pour construire ce bâtiment ; `None` s'il est connu dès l'atterrissage.
    pub fn for_building(kind: BuildingType) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.unlocks().contains(&kind))
    }
}

/// Sujets que l'on peut mettre à la suite.
pub const MAX_QUEUE: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Topic {
    Tech(Tech),
    Species(Species),
    Project(Project),
}

impl Topic {
    /// Travail nécessaire, en secondes de jeu (10 s = 1 h) pour un chercheur moyen.
    fn work(self) -> f32 {
        match self {
            Self::Species(_) => 30.0,
            Self::Project(_) => 60.0,
            Self::Tech(t) => t.hours() * 10.0,
        }
    }
}

/// Science gagnée à chaque espèce identifiée.
pub const SPECIES_SCIENCE: f32 = 12.0;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Research {
    samples: HashSet<Species>,
    done: HashSet<Topic>,
    #[serde(with = "crate::save::pairs")]
    progress: HashMap<Topic, f32>,
    current: Option<Topic>,
    /// Sujets suivants, dans l'ordre.
    #[serde(default)]
    queue: Vec<Topic>,
    /// Un processeur a déjà été trouvé.
    #[serde(default)]
    pub cpu_found: bool,
}

impl Research {
    pub fn knows(&self, species: Species) -> bool {
        self.done.contains(&Topic::Species(species))
    }

    pub fn has(&self, project: Project) -> bool {
        self.done.contains(&Topic::Project(project))
    }

    pub fn is_done(&self, topic: Topic) -> bool {
        self.done.contains(&topic)
    }

    pub fn has_sample(&self, species: Species) -> bool {
        self.samples.contains(&species)
    }

    /// Un projet payé garde son avancement si l'on change de sujet.
    pub fn is_paid(&self, project: Project) -> bool {
        self.progress.contains_key(&Topic::Project(project))
    }

    pub fn name_of(&self, species: Species) -> &'static str {
        if self.knows(species) { species.real_name() } else { species.provisional_name() }
    }

    /// Renvoie `true` pour le premier échantillon d'une espèce inconnue.
    pub fn add_sample(&mut self, species: Species) -> bool {
        !self.knows(species) && self.samples.insert(species)
    }

    /// Inutile de continuer à cueillir une plante dont on a l'échantillon mais pas l'usage.
    pub fn worth_picking(&self, species: Species) -> bool {
        self.knows(species) || !species.useless_unknown() || !self.has_sample(species)
    }

    /// Sujet choisi par le joueur, sinon le premier échantillon en attente.
    pub fn topic(&self) -> Option<Topic> {
        self.current.or_else(|| {
            Species::ALL.into_iter().find(|s| self.has_sample(*s) && !self.knows(*s)).map(Topic::Species)
        })
    }

    /// Place d'un sujet : 0 pour celui en cours, puis 1, 2... dans la file.
    pub fn place(&self, topic: Topic) -> Option<usize> {
        self.current.iter().chain(&self.queue).position(|t| *t == topic)
    }

    /// Ce qui manque pour étudier cette technologie, en tenant compte des sujets déjà en file.
    pub fn missing(&self, tech: Tech) -> Option<String> {
        if let Some(t) = tech.after().iter().find(|t| !self.is_done(Topic::Tech(**t)) && self.place(Topic::Tech(**t)).is_none()) {
            return Some(format!("Etudiez d'abord : {}", t.name()));
        }
        if tech.needs_cpu() && !self.cpu_found {
            return Some("Trouvez d'abord un processeur (epaves)".into());
        }
        tech.sample()
            .filter(|s| !self.has_sample(*s) && !self.knows(*s))
            .map(|s| format!("Trouvez d'abord : {}", s.provisional_name()))
    }

    pub fn has_tech(&self, tech: Tech) -> bool {
        self.is_done(Topic::Tech(tech))
    }

    /// Le bâtiment est-il constructible ?
    pub fn allows(&self, kind: BuildingType) -> bool {
        Tech::for_building(kind).is_none_or(|t| self.is_done(Topic::Tech(t)))
    }

    /// Parties d'avant les technologies : tout y était constructible, on n'enlève rien.
    pub fn learn_every_tech(&mut self) {
        self.done.extend(Tech::ALL.map(Topic::Tech));
    }

    /// Met un sujet à l'étude ou à la suite ; un projet se paie une seule fois. `false` si c'est impossible.
    pub fn choose(&mut self, topic: Topic, science: &mut f32) -> bool {
        if self.is_done(topic) || self.place(topic).is_some() || self.current.iter().len() + self.queue.len() >= MAX_QUEUE {
            return false;
        }
        match topic {
            Topic::Tech(t) if self.missing(t).is_some() => return false,
            Topic::Species(s) if !self.has_sample(s) => return false,
            Topic::Project(p) if !self.is_paid(p) => {
                if *science < p.cost() {
                    return false;
                }
                *science -= p.cost();
                self.progress.insert(topic, 0.0);
            }
            _ => {}
        }
        if self.current.is_none() { self.current = Some(topic) } else { self.queue.push(topic) }
        true
    }

    /// Retire un sujet de la file, et ceux qui en dépendaient. Son avancement est gardé.
    pub fn cancel(&mut self, topic: Topic) {
        let kept: Vec<Topic> = self.current.take().into_iter().chain(self.queue.drain(..)).filter(|t| *t != topic).collect();
        for t in kept {
            if !matches!(t, Topic::Tech(tech) if self.missing(tech).is_some()) {
                if self.current.is_none() { self.current = Some(t) } else { self.queue.push(t) }
            }
        }
    }

    /// Avancement d'un sujet, de 0 à 1.
    pub fn ratio(&self, topic: Topic) -> f32 {
        if self.is_done(topic) { 1.0 } else { self.progress.get(&topic).copied().unwrap_or(0.0) / topic.work() }
    }

    /// Fait avancer le sujet en cours. Renvoie ce sujet s'il vient d'être terminé.
    pub fn advance(&mut self, work: f32) -> Option<Topic> {
        let topic = self.topic()?;
        let progress = self.progress.entry(topic).or_insert(0.0);
        *progress += work;
        if *progress < topic.work() {
            return None;
        }
        self.done.insert(topic);
        self.cancel(topic);
        Some(topic)
    }

    // --- Effets sur le jeu ---

    pub fn damage_against(&self, species: Species) -> f32 {
        if self.knows(species) { 1.25 } else { 1.0 }
    }

    pub fn tamed_yield(&self, species: Species) -> f32 {
        if self.knows(species) { 1.5 } else { 1.0 }
    }

    pub fn plant_yield(&self, species: Species) -> f32 {
        if self.knows(species) { 1.0 } else { 0.5 }
    }

    pub fn condenser(&self) -> f32 {
        if self.has(Project::DewFilters) { 1.4 } else { 1.0 }
    }

    pub fn farm(&self) -> f32 {
        if self.has(Project::Irrigation) { 1.5 } else { 1.0 }
    }

    pub fn solar(&self) -> f32 {
        if self.has(Project::SolarCells) { 1.25 } else { 1.0 }
    }

    pub fn medkit_bonus(&self) -> f32 {
        if self.has(Project::FieldMedicine) { 20.0 } else { 0.0 }
    }
}

#[cfg(test)]
pub fn research_knowing(species: &[Species]) -> Research {
    Research { done: species.iter().map(|s| Topic::Species(*s)).collect(), ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_is_studied_then_the_real_name_is_known() {
        let mut r = Research::default();
        assert_eq!(r.topic(), None);
        assert_eq!(r.advance(100.0), None);
        assert_eq!(r.name_of(Species::Aloe), "Plante aux lames vertes");
        assert!(r.worth_picking(Species::Aloe));
        assert!(r.add_sample(Species::Aloe) && !r.add_sample(Species::Aloe));
        assert!(!r.worth_picking(Species::Aloe) && r.worth_picking(Species::Gourd));

        assert_eq!(r.advance(20.0), None);
        assert_eq!(r.advance(20.0), Some(Topic::Species(Species::Aloe)));
        assert_eq!(r.name_of(Species::Aloe), "Aloes de verre");
        assert!(r.worth_picking(Species::Aloe) && !r.add_sample(Species::Aloe));
        assert_eq!(r.topic(), None);
    }

    #[test]
    fn projects_cost_science_once_and_keep_their_progress() {
        let mut r = Research::default();
        let (dew, sun) = (Topic::Project(Project::DewFilters), Topic::Project(Project::SolarCells));
        let mut science = 25.0;
        assert!(!r.choose(sun, &mut science), "pas assez de Science");
        assert!(r.choose(dew, &mut science));
        assert_eq!(science, 5.0);
        r.advance(30.0);
        r.cancel(dew);
        r.add_sample(Species::Gourd);
        assert!(r.choose(Topic::Species(Species::Gourd), &mut science));
        assert!(!r.choose(Topic::Species(Species::Golem), &mut science), "aucun echantillon");
        r.advance(30.0);
        assert!(r.choose(dew, &mut science), "deja paye");
        assert_eq!((science, r.ratio(dew), r.condenser()), (5.0, 0.5, 1.0));
        assert_eq!(r.advance(30.0), Some(dew));
        assert_eq!(r.condenser(), 1.4);
        assert!(!r.choose(dew, &mut science));
    }

    #[test]
    fn turrets_need_weapons_and_power_first() {
        let mut r = Research { cpu_found: true, ..Research::default() };
        let tech = |t| Topic::Tech(t);
        let mut free = 0.0;
        assert!(r.choose(tech(Tech::MetalRefining), &mut free));
        r.advance(1000.0);
        assert!(!r.choose(tech(Tech::Turrets), &mut free));
        assert!(r.choose(tech(Tech::Weaponsmithing), &mut free) && !r.choose(tech(Tech::Turrets), &mut free));
        assert!(r.choose(tech(Tech::ElectricGrid), &mut free) && r.choose(tech(Tech::Turrets), &mut free));
        assert_eq!(r.place(tech(Tech::Turrets)), Some(2));
        r.advance(1000.0);
        assert!(r.allows(BuildingType::Workshop) && !r.allows(BuildingType::Condenser));
        // Retirer l'électricité retire aussi les tourelles, qui en dépendent
        r.cancel(tech(Tech::ElectricGrid));
        assert_eq!((r.topic(), r.place(tech(Tech::Turrets))), (None, None));
        assert!(r.choose(tech(Tech::ElectricGrid), &mut free) && r.choose(tech(Tech::Turrets), &mut free));
        r.advance(1000.0);
        assert!(!r.allows(BuildingType::Turret));
        r.advance(1000.0);
        assert!(r.allows(BuildingType::Turret) && r.topic().is_none());
    }

    #[test]
    fn processors_must_be_found_before_they_are_understood() {
        let mut r = Research::default();
        let mut free = 0.0;
        for t in [Tech::Weaponsmithing, Tech::MetalRefining, Tech::ElectricGrid, Tech::Electronics] {
            assert!(r.choose(Topic::Tech(t), &mut free));
        }
        assert!(!r.choose(Topic::Tech(Tech::Turrets), &mut free));
        assert!(!r.choose(Topic::Tech(Tech::CpuAssembly), &mut free));
        r.cpu_found = true;
        assert!(r.choose(Topic::Tech(Tech::Turrets), &mut free));
    }

    #[test]
    fn the_queue_holds_five_topics_and_some_need_a_plant() {
        let mut r = Research::default();
        let mut free = 0.0;
        assert!(!r.choose(Topic::Tech(Tech::FirstAid), &mut free));
        r.add_sample(Species::Aloe);
        for t in [Tech::FirstAid, Tech::Construction, Tech::Fortifications, Tech::Weaponsmithing, Tech::ElectricGrid] {
            assert!(r.choose(Topic::Tech(t), &mut free));
        }
        assert!(!r.choose(Topic::Tech(Tech::SolarPanels), &mut free));
        assert!(!r.choose(Topic::Tech(Tech::Construction), &mut free));
    }

    #[test]
    fn a_new_crew_can_only_build_the_camp() {
        use crate::state::BuildCategory;
        let r = Research::default();
        let known: Vec<_> = BuildCategory::ALL.iter().flat_map(|c| c.buildings()).filter(|b| r.allows(**b)).copied().collect();
        use BuildingType::*;
        assert_eq!(known, [Shelter, Table, Campfire, Depot, Field, Lab, Workshop, Fence, Gate]);
        let mut all = Research::default();
        all.learn_every_tech();
        assert!(BuildCategory::ALL.iter().flat_map(|c| c.buildings()).all(|b| all.allows(*b)));
    }

    #[test]
    fn every_species_has_two_distinct_names() {
        let names: HashSet<_> = Species::ALL.iter().flat_map(|s| [s.real_name(), s.provisional_name()]).collect();
        assert_eq!(names.len(), 26);
    }
}
