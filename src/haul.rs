//! Ce qu'un colon a récolté et doit rapporter au stock : la réserve n'augmente qu'une fois la caisse posée.

use serde::{Deserialize, Serialize};

use crate::state::ColonyState;
use crate::world::NodeKind;

/// Ce qu'un colon peut récolter avant de devoir rentrer.
const FULL: f32 = 18.0;
/// Secondes pour poser la caisse.
pub const UNLOAD: f32 = 1.2;

/// Ce qu'on voit dans la caisse.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Cargo {
    #[default]
    Scrap,
    Stone,
    Crystal,
    Plant,
    Meat,
}

impl Cargo {
    pub const ALL: [Self; 5] = [Self::Scrap, Self::Stone, Self::Crystal, Self::Plant, Self::Meat];
}

impl From<NodeKind> for Cargo {
    fn from(kind: NodeKind) -> Self {
        match kind {
            NodeKind::Scrap => Self::Scrap,
            NodeKind::Stone => Self::Stone,
            NodeKind::Crystal => Self::Crystal,
            _ => Self::Plant,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Load {
    pub scrap: f32,
    pub stone: f32,
    pub crystal: f32,
    pub water: f32,
    pub food: f32,
    pub meat: f32,
    pub meds: u32,
    /// Unités récoltées, toutes ressources confondues.
    units: f32,
    pub look: Cargo,
    /// À rapporter maintenant.
    pub due: bool,
    /// Temps déjà passé à poser la caisse.
    pub unloading: f32,
}

impl Load {
    fn goods(&self) -> f32 {
        self.scrap + self.stone + self.crystal + self.water + self.food + self.meat + self.meds as f32
    }

    pub fn is_empty(&self) -> bool {
        self.goods() <= 0.0
    }

    /// Une récolte de plus. `last` : le gisement est épuisé, autant rentrer.
    pub fn stow(&mut self, look: Cargo, units: f32, last: bool) {
        self.look = look;
        self.units += units;
        self.due = !self.is_empty() && (last || self.units >= FULL);
        if self.is_empty() {
            self.units = 0.0;
        }
    }

    /// Verse tout dans la réserve et vide la caisse.
    pub fn put_away(&mut self, state: &mut ColonyState) {
        let l = std::mem::take(self);
        state.scrap += l.scrap;
        state.stone += l.stone;
        state.crystal += l.crystal;
        state.water += l.water;
        state.food += l.food;
        state.meat += l.meat;
        state.meds += l.meds;
    }

    /// Pour la fiche du colon : « 12 ferraille, 3 eau ».
    pub fn describe(&self) -> String {
        let goods = [(self.scrap, "ferraille"), (self.stone, "roche"), (self.crystal, "cristal"), (self.water, "eau"), (self.food, "rations"), (self.meat, "viande"), (self.meds as f32, "kit medical")];
        goods.iter().filter(|(n, _)| *n >= 0.5).map(|(n, name)| format!("{n:.0} {name}")).collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goods_reach_the_stock_only_once_put_away() {
        let (mut load, mut state) = (Load::default(), ColonyState::default());
        let before = state.stone;
        load.stone = 6.0;
        load.stow(Cargo::Stone, 6.0, false);
        assert!(!load.due && load.describe() == "6 roche");
        load.stone += 12.0;
        load.stow(Cargo::Stone, 12.0, false);
        assert!(load.due && state.stone == before);
        load.put_away(&mut state);
        assert!(load == Load::default() && state.stone == before + 18.0);
    }

    #[test]
    fn a_spent_deposit_sends_the_colonist_home_but_not_empty_handed() {
        let mut load = Load::default();
        load.stow(Cargo::Plant, 4.0, true);
        assert!(!load.due);
        load.food = 2.0;
        load.stow(Cargo::Plant, 2.0, true);
        assert!(load.due);
    }
}
