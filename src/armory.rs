//! Armes, armures et kits : le joueur passe commande, un colon fabrique à l'Atelier, le moins bien équipé est servi.
use bevy::prelude::*;

use crate::colonists::Colonist;
use crate::industry::{stepper, text};
use crate::research::Tech;
use crate::state::{AppScreen, ArmorKind, BuildingType, ColonyState, WeaponKind};
use crate::ui::{BG_BTN, BG_BTN_HOVER, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED};

pub struct ArmoryPlugin;

impl Plugin for ArmoryPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (handle_clicks, update_rows).chain().run_if(in_state(AppScreen::Playing)));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gear {
    Spear,
    Bow,
    PlasmaRifle,
    Armor,
    Medkit,
}

/// Commandes en attente, dans l'ordre de `Gear::ALL`.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Orders([u32; 5]);

const MOST_MEDKITS: u32 = 9;

impl Gear {
    pub const ALL: [Self; 5] = [Self::Spear, Self::Bow, Self::PlasmaRifle, Self::Armor, Self::Medkit];

    pub fn name(self) -> &'static str {
        match self {
            Self::Spear => WeaponKind::Spear.name(),
            Self::Bow => WeaponKind::Bow.name(),
            Self::PlasmaRifle => WeaponKind::PlasmaRifle.name(),
            Self::Armor => ArmorKind::CompositeArmor.name(),
            Self::Medkit => "Kit medical",
        }
    }

    fn weapon(self) -> Option<WeaponKind> {
        match self {
            Self::Spear => Some(WeaponKind::Spear),
            Self::Bow => Some(WeaponKind::Bow),
            Self::PlasmaRifle => Some(WeaponKind::PlasmaRifle),
            Self::Armor | Self::Medkit => None,
        }
    }

    pub fn tech(self) -> Option<Tech> {
        match self {
            Self::Spear | Self::Medkit => None,
            Self::Bow | Self::Armor => Some(Tech::Weaponsmithing),
            Self::PlasmaRifle => Some(Tech::PlasmaWeapons),
        }
    }

    /// (ferraille, cristal), puis matériaux transformés.
    fn cost(self) -> ((f32, f32), [u32; 3]) {
        match self {
            Self::Spear => ((6.0, 0.0), [0; 3]),
            Self::Bow => ((10.0, 0.0), [0; 3]),
            Self::PlasmaRifle => ((0.0, 6.0), [15, 2, 0]),
            Self::Armor => ((0.0, 0.0), [15, 0, 0]),
            Self::Medkit => ((6.0, 4.0), [0; 3]),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Spear => "6 ferraille : corps a corps",
            Self::Bow => "10 ferraille : tire de loin",
            Self::PlasmaRifle => "15 alliages, 2 composants, 6 cristaux",
            Self::Armor => "15 alliages : protege des coups",
            Self::Medkit => "6 ferraille, 4 cristaux",
        }
    }

    /// Secondes de travail pour un colon moyen (10 secondes = 1 heure).
    pub fn work(self) -> f32 {
        match self {
            Self::Spear | Self::Medkit => 20.0,
            Self::Bow => 40.0,
            Self::Armor => 60.0,
            Self::PlasmaRifle => 100.0,
        }
    }

    fn known(self, state: &ColonyState) -> bool {
        self.tech().is_none_or(|t| state.research.has_tech(t))
    }

    /// Ce colon gagnerait-il à être équipé de cela ?
    fn suits(self, c: &Colonist) -> bool {
        c.is_alive()
            && match self.weapon() {
                Some(w) => w.rank() > c.weapon.rank() && c.can_fight(),
                None => self == Self::Armor && c.armor != ArmorKind::CompositeArmor,
            }
    }

    /// Équipe celui qui en a le plus besoin : la moins bonne arme, puis le meilleur combattant.
    pub fn give<'a>(self, crew: impl Iterator<Item = Mut<'a, Colonist>>) -> Option<&'static str> {
        let mut c = crew.filter(|c| self.suits(c)).min_by(|a, b| {
            (a.weapon.rank(), -a.combat_level()).cmp(&(b.weapon.rank(), -b.combat_level()))
        })?;
        match self.weapon() {
            Some(w) => c.weapon = w,
            None => c.armor = ArmorKind::CompositeArmor,
        }
        Some(c.name)
    }
}

/// Oublie les commandes dont plus personne n'a besoin.
pub fn trim_orders<'a>(state: &mut ColonyState, crew: impl Iterator<Item = &'a Colonist>) {
    if state.orders == Orders::default() {
        return;
    }
    let mut wanted = [0, 0, 0, 0, MOST_MEDKITS];
    for c in crew {
        for gear in Gear::ALL {
            wanted[gear as usize] += u32::from(gear.suits(c));
        }
    }
    for (order, most) in state.orders.0.iter_mut().zip(wanted) {
        *order = (*order).min(most);
    }
}

/// Première commande connue dont on a les matériaux.
pub fn next_order(state: &ColonyState) -> Option<Gear> {
    Gear::ALL.into_iter().find(|g| {
        let ((scrap, crystal), goods) = g.cost();
        state.orders.0[*g as usize] > 0 && g.known(state) && state.scrap >= scrap && state.crystal >= crystal && state.goods.covers(goods)
    })
}

/// Paie et retire la commande. L'objet reste à remettre à un colon ; le kit rejoint la réserve.
pub fn fill_order(state: &mut ColonyState) -> Option<Gear> {
    let gear = next_order(state)?;
    let ((scrap, crystal), goods) = gear.cost();
    state.scrap -= scrap;
    state.crystal -= crystal;
    state.goods.take(goods);
    state.orders.0[gear as usize] -= 1;
    if gear == Gear::Medkit {
        state.meds += 1;
    }
    Some(gear)
}

pub fn order(state: &mut ColonyState, gear: Gear, more: bool) {
    if more && !gear.known(state) {
        return;
    }
    let n = &mut state.orders.0[gear as usize];
    *n = if more { (*n + 1).min(MOST_MEDKITS) } else { n.saturating_sub(1) };
}

#[derive(Component)]
struct OrderStep(Gear, bool);
#[derive(Component)]
struct OrderCount(Gear);
#[derive(Component)]
struct OrderLabel(Gear);

pub fn spawn_orders(panel: &mut ChildBuilder) {
    panel.spawn(text("A fabriquer (Atelier)", 11.5, TEXT_GOLD));
    panel.spawn(Node { column_gap: Val::Px(24.0), align_items: AlignItems::FlexStart, ..default() }).with_children(|cols| {
        for part in [&Gear::ALL[..3], &Gear::ALL[3..]] {
            let column = Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), ..default() };
            cols.spawn(column).with_children(|c| {
                for &gear in part {
                    let label = (OrderLabel(gear), text(gear.label(), 10.5, TEXT_MUTED));
                    stepper(c, gear.name(), label, (OrderCount(gear), text("", 12.5, TEXT_MAIN)), |more| OrderStep(gear, more));
                }
            });
        }
    });
}

fn update_rows(
    state: Res<ColonyState>,
    mut counts: Query<(&OrderCount, &mut Text), Without<OrderLabel>>,
    mut labels: Query<(&OrderLabel, &mut Text), Without<OrderCount>>,
    mut steps: Query<(&Interaction, &mut BackgroundColor), With<OrderStep>>,
) {
    for (c, mut t) in &mut counts {
        let value = state.orders.0[c.0 as usize].to_string();
        if t.0 != value {
            t.0 = value;
        }
    }
    for (l, mut t) in &mut labels {
        let value = match l.0.tech().filter(|_| !l.0.known(&state)) {
            Some(tech) => format!("A rechercher : {}", tech.name()),
            None => l.0.label().into(),
        };
        if t.0 != value {
            t.0 = value;
        }
    }
    for (inter, mut bg) in &mut steps {
        bg.set_if_neq(BackgroundColor(if *inter == Interaction::None { BG_BTN } else { BG_BTN_HOVER }));
    }
}

fn handle_clicks(
    mut state: ResMut<ColonyState>,
    steps: Query<(&Interaction, &OrderStep), Changed<Interaction>>,
    crew: Query<&Colonist>,
    buildings: Query<&crate::buildings::Building>,
) {
    for (inter, step) in &steps {
        if *inter != Interaction::Pressed {
            continue;
        }
        let before = state.orders;
        order(&mut state, step.0, step.1);
        trim_orders(&mut state, crew.iter());
        if !step.1 {
            continue;
        }
        if let Some(tech) = step.0.tech().filter(|_| !step.0.known(&state)) {
            state.log(format!("{} : a debloquer avec la recherche \"{}\".", step.0.name(), tech.name()));
        } else if state.orders == before {
            state.log(format!("{} : personne n'en a besoin de plus.", step.0.name()));
        } else if !buildings.iter().any(|b| b.kind == BuildingType::Workshop && b.efficiency() > 0.0) {
            state.log("Commande notee : il faut un Atelier en etat.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crew() -> [Colonist; 2] {
        ["A", "B"].map(|n| Colonist::new(n, "Test", Vec3::ZERO))
    }

    #[test]
    fn an_order_waits_for_its_tech_and_materials() {
        let mut s = ColonyState { scrap: 5.0, ..default() };
        order(&mut s, Gear::Bow, true);
        assert_eq!(s.orders, Orders::default(), "l'arc demande l'armurerie");
        order(&mut s, Gear::Spear, true);
        assert_eq!(next_order(&s), None);
        s.scrap = 7.0;
        assert_eq!(fill_order(&mut s), Some(Gear::Spear));
        assert_eq!((s.scrap, s.orders), (1.0, Orders::default()));
    }

    #[test]
    fn the_worst_armed_is_served_first() {
        let mut world = World::new();
        let [mut a, b] = crew();
        a.weapon = WeaponKind::Bow;
        world.spawn_batch([a, b]);
        let mut q = world.query::<&mut Colonist>();
        assert_eq!(Gear::Spear.give(q.iter_mut(&mut world)), Some("B"));
        assert_eq!(Gear::Spear.give(q.iter_mut(&mut world)), None, "un arc ne se troque pas contre une lance");
        assert_eq!(Gear::Bow.give(q.iter_mut(&mut world)), Some("B"));
    }

    #[test]
    fn nobody_can_order_more_than_the_crew_needs() {
        let mut s = ColonyState::default();
        for _ in 0..5 {
            order(&mut s, Gear::Spear, true);
        }
        trim_orders(&mut s, crew().iter());
        assert_eq!(s.orders.0, [2, 0, 0, 0, 0]);
    }
}
