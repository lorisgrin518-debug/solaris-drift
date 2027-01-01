//! Blessures et maladies : on se couche, on attend un soigneur, puis on guérit au lit.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Ailment {
    /// Saigne tant qu'elle n'est pas soignée.
    Wound,
    Burn,
    /// Plaie négligée ou soins ratés : la fièvre épuise jusqu'aux soins.
    Infection,
    /// Viande crue : passe toute seule, mais vide le corps.
    Poisoning,
}

/// Comment un colon passe son temps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Repose {
    Up,
    Lying,
    /// Dans le lit de soins de l'infirmerie.
    Nursed,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Case {
    kind: Ailment,
    treated: bool,
    /// Heures passées sans soins.
    neglected: f32,
    /// Heures de lit avant la guérison.
    left: f32,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Body {
    cases: Vec<Case>,
    /// Le joueur l'a envoyé se faire soigner.
    pub asked: bool,
}

/// Au-delà, une plaie cesse de saigner, mais elle risque de s'infecter.
const NEGLECTED: f32 = 14.0;

impl Ailment {
    pub fn name(self) -> &'static str {
        match self {
            Self::Wound => "Plaie",
            Self::Burn => "Brulure",
            Self::Infection => "Infection",
            Self::Poisoning => "Intoxication",
        }
    }

    fn hours(self) -> f32 {
        match self {
            Self::Wound => 16.0,
            Self::Burn => 12.0,
            Self::Infection => 20.0,
            Self::Poisoning => 10.0,
        }
    }

    fn is_open(self) -> bool {
        matches!(self, Self::Wound | Self::Burn)
    }
}

impl Body {
    /// Une nouvelle plaie rouvre l'ancienne au lieu de s'y ajouter. Renvoie `false` si rien ne change.
    pub fn catch(&mut self, kind: Ailment) -> bool {
        if self.cases.iter().any(|c| c.kind == kind && !c.treated) {
            return false;
        }
        self.cases.retain(|c| c.kind != kind);
        self.cases.push(Case { kind, treated: false, neglected: 0.0, left: kind.hours() });
        true
    }

    pub fn is_ill(&self) -> bool {
        !self.cases.is_empty()
    }

    pub fn needs_care(&self) -> bool {
        self.asked || self.cases.iter().any(|c| !c.treated)
    }

    /// Perd de la santé tant que personne ne s'en occupe.
    pub fn is_urgent(&self) -> bool {
        self.cases.iter().any(|c| !c.treated && matches!(c.kind, Ailment::Wound | Ailment::Infection))
    }

    /// Garde le lit jusqu'aux soins, puis encore la moitié de la guérison.
    pub fn bedridden(&self) -> bool {
        self.needs_care() || self.cases.iter().any(|c| c.left > c.kind.hours() * 0.5)
    }

    /// Boite tant que la plaie n'est pas pansée : on voit de loin qui a besoin d'un soigneur.
    pub fn limps(&self) -> bool {
        self.cases.iter().any(|c| !c.treated && c.kind == Ailment::Wound)
    }

    /// Vitesse de marche et de travail.
    pub fn pace(&self) -> f32 {
        self.cases.iter().map(|c| if c.treated { 0.85 } else { 0.65 }).fold(1.0, f32::min)
    }

    /// Soigne tout. `slip` : le geste a raté, ce qui n'infecte qu'une plaie ouverte. Renvoie `true` si elle s'infecte.
    pub fn treat(&mut self, slip: bool) -> bool {
        self.asked = false;
        let infected = slip && self.cases.iter().any(|c| !c.treated && c.kind.is_open());
        for c in &mut self.cases {
            c.treated = true;
        }
        infected && self.catch(Ailment::Infection)
    }

    /// Le temps passe. Renvoie la santé perdue et ce qu'il y a de nouveau : une plaie infectée, un mal guéri.
    pub fn pass(&mut self, hours: f32, repose: Repose, luck: f32) -> (f32, Option<&'static str>) {
        let (mut loss, mut news, mut spreads) = (0.0, None, false);
        for c in &mut self.cases {
            if !c.treated {
                let before = c.neglected;
                c.neglected += hours;
                // Allongé, on comprime la plaie et la fièvre fatigue moins
                let strain = if repose == Repose::Up { 1.0 } else { 0.25 };
                loss += hours * strain * match c.kind {
                    Ailment::Wound if c.neglected < NEGLECTED => 2.0,
                    Ailment::Infection => 1.0,
                    _ => 0.0,
                };
                spreads |= c.kind.is_open() && before < NEGLECTED && c.neglected >= NEGLECTED && luck < 0.5;
            }
            let healing = if c.treated || c.kind == Ailment::Poisoning { 1.0 } else { 0.35 };
            c.left -= hours * healing * match repose {
                Repose::Up => 0.4,
                Repose::Lying => 1.0,
                Repose::Nursed => 1.6,
            };
            if c.left <= 0.0 {
                news = Some("est gueri(e)");
            }
        }
        self.cases.retain(|c| c.left > 0.0);
        if spreads && self.catch(Ailment::Infection) {
            news = Some("a une plaie infectee, faute de soins");
        }
        (loss, news)
    }

    /// L'intoxication donne soif et vide l'estomac.
    pub fn drain(&self) -> f32 {
        if self.cases.iter().any(|c| c.kind == Ailment::Poisoning) { 2.0 } else { 0.0 }
    }

    /// Ce qui pèse sur le moral.
    pub fn pains(&self) -> impl Iterator<Item = (&'static str, f32)> + '_ {
        self.cases.iter().map(|c| match (c.kind, c.treated) {
            (_, true) => ("Convalescent", -5.0),
            (Ailment::Wound, _) => ("Saigne", -12.0),
            (Ailment::Burn, _) => ("Brule", -10.0),
            (Ailment::Infection, _) => ("Fievre", -12.0),
            (Ailment::Poisoning, _) => ("Mal au ventre", -8.0),
        })
    }

    /// Une ligne pour le panneau du colon.
    pub fn report(&self) -> String {
        let cases: Vec<_> = self
            .cases
            .iter()
            .map(|c| if c.treated { format!("{} soignee, encore {:.0}h de lit", c.kind.name(), c.left.ceil()) } else { format!("{} A SOIGNER", c.kind.name()) })
            .collect();
        if cases.is_empty() { "aucun mal".into() } else { cases.join(", ") }
    }
}

/// Risque de rater les soins : nul à partir du niveau 6.
pub fn slip_risk(level: u8) -> f32 {
    (0.30 - 0.05 * level as f32).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(kind: Ailment) -> Body {
        let mut b = Body::default();
        assert!(b.catch(kind) && !b.catch(kind));
        b
    }

    fn days(b: &mut Body, hours: usize, repose: Repose, luck: f32) -> f32 {
        (0..hours * 10).map(|_| b.pass(0.1, repose, luck).0).sum()
    }

    #[test]
    fn a_treated_wound_stops_bleeding_and_heals_faster_in_bed() {
        let mut b = with(Ailment::Wound);
        assert!((days(&mut b.clone(), 5, Repose::Up, 0.0) - 10.0).abs() < 0.1);
        assert!((days(&mut b, 5, Repose::Lying, 0.0) - 2.5).abs() < 0.1);
        assert!(b.bedridden() && !b.treat(false));
        let mut up = b.clone();
        assert_eq!(days(&mut b, 9, Repose::Nursed, 0.0) + days(&mut up, 9, Repose::Up, 0.0), 0.0);
        assert!(!b.is_ill() && up.is_ill());
    }

    #[test]
    fn neglect_or_clumsy_care_infects_an_open_wound() {
        let (mut unlucky, mut lucky) = (with(Ailment::Wound), with(Ailment::Wound));
        days(&mut unlucky, 15, Repose::Lying, 0.1);
        days(&mut lucky, 15, Repose::Lying, 0.9);
        assert!(unlucky.report().contains("Infection") && !lucky.report().contains("Infection"));

        let (mut burn, mut sick) = (with(Ailment::Burn), with(Ailment::Poisoning));
        assert!(burn.treat(true) && burn.needs_care());
        assert!(!sick.treat(true), "sans plaie, rien a infecter");
        assert!(slip_risk(0) > slip_risk(3) && slip_risk(6) == 0.0);
    }

    #[test]
    fn poisoning_passes_on_its_own() {
        let mut b = with(Ailment::Poisoning);
        assert!(b.drain() > 0.0);
        assert_eq!(days(&mut b, 11, Repose::Lying, 0.0), 0.0);
        assert!(!b.is_ill() && b.drain() == 0.0);
    }
}
