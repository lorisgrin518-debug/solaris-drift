//! Compétences, traits et priorités de tâches des colons (règles pures, sans affichage).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Skill {
    Construction,
    Mining,
    Botany,
    Medicine,
    Combat,
    Science,
    Cooking,
}

impl Skill {
    pub const ALL: [Self; 7] = [Self::Construction, Self::Mining, Self::Botany, Self::Medicine, Self::Combat, Self::Science, Self::Cooking];

    pub fn name(self) -> &'static str {
        match self {
            Self::Construction => "Construction",
            Self::Mining => "Extraction",
            Self::Botany => "Botanique",
            Self::Medicine => "Medecine",
            Self::Combat => "Combat",
            Self::Science => "Science",
            Self::Cooking => "Cuisine",
        }
    }
}

pub const MAX_LEVEL: u8 = 10;
/// Un colon n'ira jamais plus loin dans une compétence qu'il n'aime pas.
pub const DISLIKED_MAX_LEVEL: u8 = 6;

/// Goût d'un colon pour une compétence.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Interest {
    Likes,
    Neutral,
    Dislikes,
    Incapable,
}

impl Interest {
    fn xp_mult(self) -> f32 {
        match self {
            Self::Likes => 1.5,
            Self::Neutral => 1.0,
            Self::Dislikes => 0.5,
            Self::Incapable => 0.0,
        }
    }

    fn max_level(self) -> u8 {
        if self == Self::Dislikes { DISLIKED_MAX_LEVEL } else { MAX_LEVEL }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Skills {
    levels: [u8; 7],
    xp: [f32; 7],
    interests: [Interest; 7],
}

impl Skills {
    /// Niveaux et goûts dans l'ordre de `Skill::ALL`.
    pub fn new(levels: [u8; 7], interests: [Interest; 7]) -> Self {
        Self { levels, xp: [0.0; 7], interests }
    }

    pub fn interest(&self, skill: Skill) -> Interest {
        self.interests[skill as usize]
    }

    pub fn can(&self, skill: Skill) -> bool {
        self.interest(skill) != Interest::Incapable
    }

    pub fn level(&self, skill: Skill) -> u8 {
        self.levels[skill as usize]
    }

    /// Efficacité : 70 % au niveau 0, environ 100 % au niveau 4, 150 % au niveau 10.
    pub fn factor(&self, skill: Skill) -> f32 {
        0.7 + 0.08 * self.level(skill) as f32
    }

    /// Expérience nécessaire pour quitter ce niveau (1 point = 1 seconde de travail).
    fn xp_needed(level: u8) -> f32 {
        20.0 * (level as f32 + 1.0)
    }

    /// Ajoute de l'expérience. Renvoie le nouveau niveau s'il vient d'augmenter.
    pub fn gain(&mut self, skill: Skill, xp: f32) -> Option<u8> {
        let i = skill as usize;
        if self.levels[i] >= self.interests[i].max_level() {
            return None;
        }
        self.xp[i] += xp * self.interests[i].xp_mult();
        let needed = Self::xp_needed(self.levels[i]);
        if self.xp[i] < needed {
            return None;
        }
        self.xp[i] -= needed;
        self.levels[i] += 1;
        Some(self.levels[i])
    }
}

/// Tâches que les colons choisissent seuls. Leur ordre est celui des sauvegardes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Heal,
    Build,
    Repair,
    Cook,
    Hunt,
    Gather,
    Mine,
    Study,
    Craft,
}

impl Job {
    pub const ALL: [Self; 9] = [Self::Heal, Self::Build, Self::Repair, Self::Cook, Self::Hunt, Self::Gather, Self::Mine, Self::Study, Self::Craft];

    pub fn name(self) -> &'static str {
        match self {
            Self::Heal => "Soigner",
            Self::Build => "Construire",
            Self::Repair => "Reparer",
            Self::Cook => "Cuisiner",
            Self::Hunt => "Chasser",
            Self::Gather => "Cultiver",
            Self::Mine => "Extraire",
            Self::Study => "Etudier",
            Self::Craft => "Fabriquer",
        }
    }

    pub fn skill(self) -> Skill {
        match self {
            Self::Heal => Skill::Medicine,
            Self::Build | Self::Repair | Self::Craft => Skill::Construction,
            Self::Cook => Skill::Cooking,
            Self::Hunt => Skill::Combat,
            Self::Gather => Skill::Botany,
            Self::Mine => Skill::Mining,
            Self::Study => Skill::Science,
        }
    }

    /// À priorité égale, on fabrique juste après la cuisine, avant de cueillir ou d'extraire.
    fn rank(self) -> usize {
        if self == Self::Craft { Self::Cook as usize * 2 + 1 } else { self as usize * 2 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Priority {
    High,
    Normal,
    Low,
    Never,
}

impl Priority {
    pub fn next(self) -> Self {
        match self {
            Self::High => Self::Normal,
            Self::Normal => Self::Low,
            Self::Low => Self::Never,
            Self::Never => Self::High,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::High => "Haute",
            Self::Normal => "Normale",
            Self::Low => "Basse",
            Self::Never => "Jamais",
        }
    }
}

/// Priorités dans l'ordre de `Job::ALL`.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(from = "Vec<Priority>")]
pub struct Priorities(pub [Priority; 9]);

/// Une tâche absente d'une ancienne sauvegarde prend la priorité normale.
impl From<Vec<Priority>> for Priorities {
    fn from(saved: Vec<Priority>) -> Self {
        Self(std::array::from_fn(|i| saved.get(i).copied().unwrap_or(Priority::Normal)))
    }
}

impl Priorities {
    pub fn get(&self, job: Job) -> Priority {
        self.0[job as usize]
    }

    pub fn cycle(&mut self, job: Job) {
        self.0[job as usize] = self.get(job).next();
    }

    /// Tâche la plus prioritaire parmi celles réellement disponibles.
    pub fn pick(&self, available: impl Fn(Job) -> bool) -> Option<Job> {
        Job::ALL
            .into_iter()
            .filter(|j| self.get(*j) != Priority::Never && available(*j))
            .min_by_key(|j| (self.get(*j) as u8, j.rank()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trait {
    MasterBuilder,
    Scavenger,
    GreenThumb,
    Surgeon,
    Tireless,
    BigEater,
    SharpEye,
    HeavySleeper,
    Frugal,
    Fragile,
    Optimist,
    Pacifist,
}

/// Multiplicateurs apportés par les traits (1 = aucun effet).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TraitMods {
    pub fatigue: f32,
    pub hunger: f32,
    pub thirst: f32,
    pub morale_loss: f32,
    pub range: f32,
    pub damage: f32,
    pub damage_taken: f32,
    /// Ferraille obtenue sur chaque épave.
    pub scrap: f32,
    /// Vitesse de travail par compétence, dans l'ordre de `Skill::ALL`.
    pub work: [f32; 7],
}

const NEUTRAL: TraitMods = TraitMods {
    fatigue: 1.0,
    hunger: 1.0,
    thirst: 1.0,
    morale_loss: 1.0,
    range: 1.0,
    damage: 1.0,
    damage_taken: 1.0,
    scrap: 1.0,
    work: [1.0; 7],
};

impl Trait {
    pub fn name(self) -> &'static str {
        match self {
            Self::MasterBuilder => "Genie du chantier",
            Self::Scavenger => "Flair de ferrailleur",
            Self::GreenThumb => "Main verte",
            Self::Surgeon => "Mains de chirurgien",
            Self::Tireless => "Infatigable",
            Self::BigEater => "Gros appetit",
            Self::SharpEye => "Oeil vif",
            Self::HeavySleeper => "Gros dormeur",
            Self::Frugal => "Frugal",
            Self::Fragile => "Fragile",
            Self::Optimist => "Optimiste",
            Self::Pacifist => "Pacifiste",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::MasterBuilder => "construit et repare 2x plus vite",
            Self::Scavenger => "2x plus de ferraille",
            Self::GreenThumb => "cueille et cultive 2x plus vite",
            Self::Surgeon => "soigne 2x plus vite",
            Self::Tireless => "fatigue -35%",
            Self::BigEater => "faim +40%",
            Self::SharpEye => "portee de tir +25%",
            Self::HeavySleeper => "fatigue +30%",
            Self::Frugal => "faim et soif -25%",
            Self::Fragile => "degats subis +25%",
            Self::Optimist => "les soucis pesent 2x moins",
            Self::Pacifist => "degats infliges -50%",
        }
    }

    fn mods(self) -> TraitMods {
        match self {
            Self::MasterBuilder => TraitMods { work: [2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0], ..NEUTRAL },
            Self::Scavenger => TraitMods { scrap: 2.0, ..NEUTRAL },
            Self::GreenThumb => TraitMods { work: [1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0], ..NEUTRAL },
            Self::Surgeon => TraitMods { work: [1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0], ..NEUTRAL },
            Self::Tireless => TraitMods { fatigue: 0.65, ..NEUTRAL },
            Self::BigEater => TraitMods { hunger: 1.4, ..NEUTRAL },
            Self::SharpEye => TraitMods { range: 1.25, ..NEUTRAL },
            Self::HeavySleeper => TraitMods { fatigue: 1.3, ..NEUTRAL },
            Self::Frugal => TraitMods { hunger: 0.75, thirst: 0.75, ..NEUTRAL },
            Self::Fragile => TraitMods { damage_taken: 1.25, ..NEUTRAL },
            Self::Optimist => TraitMods { morale_loss: 0.5, ..NEUTRAL },
            Self::Pacifist => TraitMods { damage: 0.5, ..NEUTRAL },
        }
    }

    /// Effets cumulés de plusieurs traits.
    pub fn combined(traits: &[Trait]) -> TraitMods {
        traits.iter().fold(NEUTRAL, |a, t| {
            let b = t.mods();
            TraitMods {
                fatigue: a.fatigue * b.fatigue,
                hunger: a.hunger * b.hunger,
                thirst: a.thirst * b.thirst,
                morale_loss: a.morale_loss * b.morale_loss,
                range: a.range * b.range,
                damage: a.damage * b.damage,
                damage_taken: a.damage_taken * b.damage_taken,
                scrap: a.scrap * b.scrap,
                work: std::array::from_fn(|i| a.work[i] * b.work[i]),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Priority::*;

    #[test]
    fn enums_match_their_storage_order() {
        assert!(Skill::ALL.iter().enumerate().all(|(i, s)| *s as usize == i));
        assert!(Job::ALL.iter().enumerate().all(|(i, j)| *j as usize == i));
    }

    #[test]
    fn priorities_saved_before_crafting_still_load() {
        let p: Priorities = serde_json::from_str(r#"["High","Low","Low","Low","Low","Low","Low","Never"]"#).unwrap();
        assert_eq!((p.get(Job::Heal), p.get(Job::Study), p.get(Job::Craft)), (High, Never, Normal));
        // À égalité, la fabrication passe avant l'extraction mais après la cuisine
        let p = Priorities([Normal; 9]);
        assert_eq!(p.pick(|j| matches!(j, Job::Mine | Job::Craft)), Some(Job::Craft));
        assert_eq!(p.pick(|j| matches!(j, Job::Cook | Job::Craft)), Some(Job::Cook));
    }

    #[test]
    fn practice_raises_the_level_up_to_the_maximum() {
        let mut s = Skills::new([0, 9, 0, 0, 0, 0, 0], [Interest::Neutral; 7]);
        let before = s.factor(Skill::Construction);
        assert_eq!(s.gain(Skill::Construction, 19.0), None);
        assert_eq!(s.gain(Skill::Construction, 1.0), Some(1));
        assert!(s.factor(Skill::Construction) > before);

        assert_eq!(s.gain(Skill::Mining, 200.0), Some(MAX_LEVEL));
        assert_eq!(s.gain(Skill::Mining, 9999.0), None);
        assert_eq!(s.level(Skill::Mining), MAX_LEVEL);
    }

    #[test]
    fn interest_changes_learning_speed_and_the_level_cap() {
        use Interest::*;
        let mut s = Skills::new([0, 0, 5, 0, 0, 0, 0], [Likes, Neutral, Dislikes, Incapable, Neutral, Neutral, Neutral]);
        assert_eq!(s.gain(Skill::Construction, 14.0), Some(1), "progresse 1,5x plus vite");
        assert_eq!(s.gain(Skill::Mining, 14.0), None);
        assert_eq!(s.gain(Skill::Botany, 240.0), Some(DISLIKED_MAX_LEVEL));
        assert_eq!(s.gain(Skill::Botany, 9999.0), None);
        assert_eq!(s.gain(Skill::Medicine, 9999.0), None);
        assert!(!s.can(Skill::Medicine) && s.can(Skill::Botany));
    }

    #[test]
    fn highest_available_priority_wins_and_never_is_respected() {
        // Soigner, Construire, Reparer, Cuisiner, Chasser, Cultiver, Extraire, Etudier
        let p = Priorities([Never, Low, Normal, Low, Low, High, High, Low, Low]);
        assert_eq!(p.pick(|_| true), Some(Job::Gather), "a egalite, l'ordre des taches decide");
        assert_eq!(p.pick(|j| j != Job::Gather), Some(Job::Mine));
        assert_eq!(p.pick(|j| matches!(j, Job::Build | Job::Repair)), Some(Job::Repair));
        assert_eq!(p.pick(|j| j == Job::Heal), None);
        assert_eq!(p.pick(|_| false), None);
    }

    #[test]
    fn four_clicks_come_back_to_the_same_priority() {
        let mut p = Priorities([Normal; 9]);
        for _ in 0..4 {
            p.cycle(Job::Mine);
        }
        assert_eq!(p, Priorities([Normal; 9]));
    }

    #[test]
    fn traits_combine() {
        let m = Trait::combined(&[Trait::Tireless, Trait::BigEater]);
        assert_eq!((m.fatigue, m.hunger, m.damage), (0.65, 1.4, 1.0));
        assert_eq!(Trait::combined(&[]), NEUTRAL);
    }
}
