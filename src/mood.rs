//! Bonheur des colons : le moral tend vers la somme de causes concrètes, et craque s'il reste trop bas.
use crate::food::Dish;

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Cause {
    Survivor,
    Dish(Dish),
    SameDish(Dish),
    ColdRations,
    RawMeat,
    AtTable,
    OnTheGo,
    OwnRoom,
    BareGround,
    Fun,
    Fireside,
    LikedWork,
    HatedWork,
    Berries,
    Grief,
    Relief,
    Adventure,
    /// N'apparaît plus, mais des parties sauvegardées peuvent la contenir.
    #[allow(dead_code)]
    GreenValley,
}

impl Cause {
    pub fn label(self) -> &'static str {
        match self {
            Self::Survivor => "Soulage d'etre en vie",
            Self::Dish(d) => d.name(),
            Self::SameDish(_) => "Encore le meme plat",
            Self::ColdRations => "Rations froides",
            Self::RawMeat => "Viande crue",
            Self::AtTable => "Repas a table",
            Self::OnTheGo => "Mange debout",
            Self::OwnRoom => "Sa propre chambre",
            Self::BareGround => "Dort par terre",
            Self::Fun => "S'est bien amuse",
            Self::Fireside => "Soiree au feu",
            Self::LikedWork => "Aime son travail",
            Self::HatedWork => "Deteste son travail",
            Self::Berries => "Baies sucrees",
            Self::Grief => "Deuil",
            Self::Relief => "A vide son sac",
            Self::Adventure => "Retour d'expedition",
            Self::GreenValley => "Vallee verdoyante",
        }
    }

    pub fn value(self) -> f32 {
        match self {
            Self::Survivor => 10.0,
            Self::Dish(d) => d.morale(None),
            Self::SameDish(d) => d.morale(Some(d)),
            Self::ColdRations | Self::OnTheGo => -3.0,
            Self::RawMeat | Self::BareGround => -8.0,
            Self::AtTable | Self::Fireside => 5.0,
            Self::OwnRoom => 10.0,
            Self::Fun => 9.0,
            Self::LikedWork => 6.0,
            Self::HatedWork => -6.0,
            Self::Berries => 3.0,
            Self::Grief => -20.0,
            Self::Relief => 30.0,
            Self::Adventure => 8.0,
            Self::GreenValley => 7.0,
        }
    }

    /// Durée du souvenir, en heures.
    fn hours(self) -> f32 {
        match self {
            Self::Survivor | Self::Grief => 72.0,
            Self::Relief => 30.0,
            Self::Adventure => 40.0,
            Self::GreenValley => 3.0,
            Self::OwnRoom | Self::BareGround | Self::Fun | Self::Fireside => 22.0,
            Self::LikedWork | Self::HatedWork | Self::Berries => 8.0,
            _ => 16.0,
        }
    }

    /// Deux souvenirs du même thème ne se cumulent pas : le dernier remplace l'autre.
    fn theme(self) -> u8 {
        match self {
            Self::Survivor => 0,
            Self::Dish(_) | Self::SameDish(_) | Self::ColdRations | Self::RawMeat => 1,
            Self::AtTable | Self::OnTheGo => 2,
            Self::OwnRoom | Self::BareGround => 3,
            Self::Fun | Self::Fireside => 4,
            Self::LikedWork | Self::HatedWork => 5,
            Self::Berries => 6,
            Self::Grief => 7,
            Self::Relief => 8,
            Self::Adventure => 9,
            Self::GreenValley => 10,
        }
    }
}

/// Façon de craquer, propre au caractère de chacun.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Crisis {
    /// Part s'isoler dans le désert.
    Withdraw,
    /// Dévore les réserves.
    Binge,
    /// Casse le bâtiment le plus proche.
    Rage,
}

impl Crisis {
    fn hours(self) -> f32 {
        match self {
            Self::Withdraw => 8.0,
            Self::Binge | Self::Rage => 2.0,
        }
    }

    pub fn announce(self) -> &'static str {
        match self {
            Self::Withdraw => "part s'isoler dans le desert",
            Self::Binge => "devore les reserves",
            Self::Rage => "casse tout sur son passage",
        }
    }
}

/// Moral sous lequel un colon risque de craquer, et durée qu'il supporte dans cet état.
pub const BREAKING_POINT: f32 = 20.0;
const ENDURANCE_HOURS: f32 = 4.0;
/// Vitesse à laquelle le moral rejoint son niveau visé (points par heure).
const DRIFT: f32 = 3.0;

#[derive(PartialEq, Debug)]
pub enum MoodEvent {
    Warning,
    Breaks,
    Recovers,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Mood {
    memories: Vec<(Cause, f32)>,
    crisis: Option<(Crisis, f32)>,
    gloom: f32,
}

impl Mood {
    pub fn new() -> Self {
        let mut mood = Self::default();
        mood.remember(Cause::Survivor);
        mood
    }

    pub fn remember(&mut self, cause: Cause) {
        self.memories.retain(|(c, _)| c.theme() != cause.theme());
        self.memories.push((cause, cause.hours()));
    }

    pub fn causes(&self) -> impl Iterator<Item = Cause> + '_ {
        self.memories.iter().map(|(c, _)| *c)
    }

    pub fn crisis(&self) -> Option<Crisis> {
        self.crisis.map(|(c, _)| c)
    }

    /// Fait passer le temps : le moral rejoint peu à peu `target`, et une crise commence ou s'achève.
    pub fn update(&mut self, morale: &mut f32, target: f32, hours: f32, temper: Crisis) -> Option<MoodEvent> {
        self.memories.retain_mut(|(_, left)| {
            *left -= hours;
            *left > 0.0
        });
        *morale += (target - *morale).clamp(-DRIFT * hours, DRIFT * hours);

        if let Some((_, left)) = &mut self.crisis {
            *left -= hours;
            if *left > 0.0 {
                return None;
            }
            self.crisis = None;
            self.gloom = 0.0;
            self.remember(Cause::Relief);
            *morale = morale.max(BREAKING_POINT + 15.0);
            return Some(MoodEvent::Recovers);
        }
        if *morale >= BREAKING_POINT {
            // Une petite marge évite de répéter l'avertissement
            if *morale > BREAKING_POINT + 5.0 {
                self.gloom = 0.0;
            }
            return None;
        }
        let first = self.gloom == 0.0;
        self.gloom += hours;
        if self.gloom >= ENDURANCE_HOURS {
            self.crisis = Some((temper, temper.hours()));
            return Some(MoodEvent::Breaks);
        }
        first.then_some(MoodEvent::Warning)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_memory_replaces_the_one_on_the_same_theme_and_fades() {
        let mut m = Mood::default();
        m.remember(Cause::ColdRations);
        m.remember(Cause::Dish(Dish::Stew));
        m.remember(Cause::AtTable);
        assert_eq!(m.causes().collect::<Vec<_>>(), [Cause::Dish(Dish::Stew), Cause::AtTable]);
        let mut morale = 50.0;
        m.update(&mut morale, 70.0, 2.0, Crisis::Rage);
        assert_eq!(morale, 56.0);
        m.update(&mut morale, 57.0, 15.0, Crisis::Rage);
        assert_eq!((morale, m.causes().count()), (57.0, 0));
    }

    #[test]
    fn a_long_low_mood_warns_then_breaks_then_heals() {
        let mut m = Mood::default();
        let mut morale = 21.0;
        assert_eq!(m.update(&mut morale, 0.0, 1.0, Crisis::Rage), Some(MoodEvent::Warning));
        assert_eq!(m.update(&mut morale, 0.0, 1.0, Crisis::Rage), None);
        assert_eq!(m.update(&mut morale, 0.0, 2.0, Crisis::Rage), Some(MoodEvent::Breaks));
        assert_eq!(m.crisis(), Some(Crisis::Rage));
        assert_eq!(m.update(&mut morale, 0.0, 1.0, Crisis::Rage), None);
        assert_eq!(m.update(&mut morale, 0.0, 1.5, Crisis::Rage), Some(MoodEvent::Recovers));
        assert!(m.crisis().is_none() && morale >= 35.0);
        assert!(m.causes().any(|c| c == Cause::Relief));
    }

    #[test]
    fn a_mood_lifted_in_time_avoids_the_crisis() {
        let mut m = Mood::default();
        let mut morale = 19.0;
        m.update(&mut morale, 0.0, 1.0, Crisis::Binge);
        for _ in 0..10 {
            assert_eq!(m.update(&mut morale, 80.0, 1.0, Crisis::Binge), None);
        }
        assert!(morale > 40.0);
    }
}
