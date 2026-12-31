//! Matériaux transformés : la ferraille devient de l'alliage au four, puis des composants et des processeurs à l'établi.
use bevy::prelude::*;

use crate::icons::Icon;
use crate::research::Tech;
use crate::state::{AppScreen, BuildingType, ColonyState};
use crate::ui::{BG_BTN, BG_BTN_HOVER, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED};

pub struct IndustryPlugin;

impl Plugin for IndustryPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (handle_clicks, update_stocks).chain().run_if(in_state(AppScreen::Playing)));
    }
}

/// Ferraille gardée pour les réparations.
const SCRAP_RESERVE: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Good {
    Alloy,
    Component,
    Cpu,
}

impl Good {
    pub const ALL: [Self; 3] = [Self::Alloy, Self::Component, Self::Cpu];

    pub fn name(self) -> &'static str {
        match self {
            Self::Alloy => "Alliage",
            Self::Component => "Composant",
            Self::Cpu => "Processeur",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Alloy => Icon::Alloy,
            Self::Component => Icon::Component,
            Self::Cpu => Icon::Cpu,
        }
    }

    pub fn station(self) -> BuildingType {
        match self {
            Self::Alloy => BuildingType::Furnace,
            Self::Component | Self::Cpu => BuildingType::Bench,
        }
    }

    fn recipe_label(self) -> &'static str {
        match self {
            Self::Alloy => "Four : 5 ferraille -> 5 alliages",
            Self::Component => "Etabli : 5 alliages + 5 cristaux -> 1",
            Self::Cpu => "Etabli : 3 alliages + 10 cristaux -> 1",
        }
    }

    /// (ferraille, cristal, alliage) consommés, puis quantité obtenue.
    fn recipe(self) -> ((f32, f32, u32), u32) {
        match self {
            Self::Alloy => ((5.0, 0.0, 0), 5),
            Self::Component => ((0.0, 5.0, 5), 1),
            Self::Cpu => ((0.0, 10.0, 3), 1),
        }
    }

    /// Secondes de travail pour un colon moyen (10 secondes = 1 heure).
    pub fn work(self) -> f32 {
        match self {
            Self::Alloy => 10.0,
            Self::Component => 30.0,
            Self::Cpu => 60.0,
        }
    }

    fn step(self) -> u32 {
        if self == Self::Alloy { 5 } else { 1 }
    }
}

/// Quantités en réserve, et quantités que l'équipage doit garder d'avance.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Goods {
    pub have: [u32; 3],
    goals: [u32; 3],
}

impl Default for Goods {
    fn default() -> Self {
        Self { have: [0; 3], goals: [20, 2, 1] }
    }
}

impl Goods {
    pub fn get(&self, good: Good) -> u32 {
        self.have[good as usize]
    }

    pub fn add(&mut self, good: Good, count: u32) {
        self.have[good as usize] += count;
    }

    pub fn goal(&self, good: Good) -> u32 {
        self.goals[good as usize]
    }

    fn change_goal(&mut self, good: Good, more: bool) {
        let goal = &mut self.goals[good as usize];
        *goal = if more { (*goal + good.step()).min(good.step() * 12) } else { goal.saturating_sub(good.step()) };
    }

    pub fn covers(&self, cost: [u32; 3]) -> bool {
        self.have.iter().zip(cost).all(|(have, need)| *have >= need)
    }

    pub fn take(&mut self, cost: [u32; 3]) {
        for (have, need) in self.have.iter_mut().zip(cost) {
            *have -= need;
        }
    }
}

/// À fabriquer ici : le plus en retard sur son objectif parmi ce qu'on sait faire et dont on a les matériaux.
pub fn next_good(state: &ColonyState, station: BuildingType) -> Option<Good> {
    let g = &state.goods;
    Good::ALL
        .into_iter()
        .filter(|good| {
            let ((scrap, crystal, alloy), _) = good.recipe();
            good.station() == station
                && (*good != Good::Cpu || state.research.has_tech(Tech::CpuAssembly))
                && g.get(*good) < g.goal(*good)
                && (scrap == 0.0 || state.scrap >= scrap + SCRAP_RESERVE)
                && state.crystal >= crystal
                && g.get(Good::Alloy) >= alloy
        })
        .min_by(|a, b| {
            let ratio = |x: &Good| g.get(*x) as f32 / g.goal(*x) as f32;
            ratio(a).total_cmp(&ratio(b))
        })
}

pub fn make(state: &mut ColonyState, station: BuildingType) -> Option<Good> {
    let good = next_good(state, station)?;
    let ((scrap, crystal, alloy), count) = good.recipe();
    state.scrap -= scrap;
    state.crystal -= crystal;
    state.goods.take([alloy, 0, 0]);
    state.goods.add(good, count);
    Some(good)
}

/// Une épave vient d'être vidée : la troisième cache toujours un processeur, les autres rarement.
pub fn search_wreck(state: &mut ColonyState, luck: f32) {
    state.wrecks += 1;
    if luck < 0.12 || (state.wrecks >= 3 && !state.research.cpu_found) {
        find_cpu(state, 1);
        state.log("Un processeur intact trouve dans l'epave !");
    }
}

pub fn find_cpu(state: &mut ColonyState, count: u32) {
    if count > 0 {
        state.goods.add(Good::Cpu, count);
        state.research.cpu_found = true;
    }
}

#[derive(Component)]
struct GoalStep(Good, bool);
#[derive(Component)]
struct GoodStock(Good);

pub fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: size, ..default() }, TextColor(color))
}

/// Rangée « nom, détail, moins, nombre, plus ».
pub fn stepper<B: Component>(panel: &mut ChildBuilder, name: &str, label: impl Bundle, count: impl Bundle, step: impl Fn(bool) -> B) {
    let button = |more: bool| {
        (
            Button,
            step(more),
            Node { width: Val::Px(26.0), padding: UiRect::vertical(Val::Px(4.0)), justify_content: JustifyContent::Center, ..default() },
            BackgroundColor(BG_BTN),
            BorderRadius::all(Val::Px(5.0)),
        )
    };
    panel
        .spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() })
        .with_children(|row| {
            row.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                c.spawn(text(name, 12.5, Color::WHITE));
                c.spawn(label);
            });
            row.spawn(Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, ..default() }).with_children(|c| {
                c.spawn(button(false)).with_children(|b| {
                    b.spawn(text("-", 13.0, Color::WHITE));
                });
                c.spawn(Node { width: Val::Px(66.0), justify_content: JustifyContent::Center, ..default() }).with_children(|n| {
                    n.spawn(count);
                });
                c.spawn(button(true)).with_children(|b| {
                    b.spawn(text("+", 13.0, Color::WHITE));
                });
            });
        });
}

pub fn spawn_goods(panel: &mut ChildBuilder) {
    panel.spawn(text("Materiaux a garder en stock (Four, Etabli)", 11.5, TEXT_GOLD));
    for good in Good::ALL {
        let label = text(good.recipe_label(), 10.5, TEXT_MUTED);
        stepper(panel, good.name(), label, (GoodStock(good), text("", 12.5, TEXT_MAIN)), |more| GoalStep(good, more));
    }
}

fn update_stocks(
    state: Res<ColonyState>,
    mut stocks: Query<(&GoodStock, &mut Text)>,
    mut steps: Query<(&Interaction, &mut BackgroundColor), With<GoalStep>>,
) {
    for (stock, mut t) in &mut stocks {
        let value = format!("{} / {}", state.goods.get(stock.0), state.goods.goal(stock.0));
        if t.0 != value {
            t.0 = value;
        }
    }
    for (inter, mut bg) in &mut steps {
        bg.set_if_neq(BackgroundColor(if *inter == Interaction::None { BG_BTN } else { BG_BTN_HOVER }));
    }
}

fn handle_clicks(mut state: ResMut<ColonyState>, steps: Query<(&Interaction, &GoalStep), Changed<Interaction>>) {
    for (inter, step) in &steps {
        if *inter == Interaction::Pressed {
            state.goods.change_goal(step.0, step.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrap_becomes_alloy_then_components_then_processors() {
        let mut s = ColonyState { scrap: 19.0, crystal: 20.0, ..default() };
        assert_eq!(make(&mut s, BuildingType::Furnace), Some(Good::Alloy));
        assert_eq!((s.scrap, s.goods.have), (14.0, [5, 0, 0]));
        assert_eq!(make(&mut s, BuildingType::Furnace), None, "le reste sert aux reparations");
        assert_eq!(make(&mut s, BuildingType::Bench), Some(Good::Component));
        assert_eq!((s.crystal, s.goods.have), (15.0, [0, 1, 0]));
        s.goods.add(Good::Alloy, 3);
        // Le processeur ne se fabrique qu'après sa recherche
        assert_eq!(make(&mut s, BuildingType::Bench), None);
        s.research.learn_every_tech();
        assert_eq!(make(&mut s, BuildingType::Bench), Some(Good::Cpu));
        assert_eq!((s.crystal, s.goods.have), (5.0, [0, 1, 1]));
    }

    #[test]
    fn stocks_stop_at_their_goal() {
        let mut s = ColonyState { scrap: 500.0, ..default() };
        while make(&mut s, BuildingType::Furnace).is_some() {}
        assert_eq!(s.goods.get(Good::Alloy), 20);
        s.goods.change_goal(Good::Alloy, true);
        assert_eq!(make(&mut s, BuildingType::Furnace), Some(Good::Alloy));
        for _ in 0..9 {
            s.goods.change_goal(Good::Alloy, false);
        }
        assert_eq!((s.goods.goal(Good::Alloy), next_good(&s, BuildingType::Furnace)), (0, None));
    }

    #[test]
    fn the_third_wreck_always_hides_a_processor() {
        let mut s = ColonyState::default();
        for expected in [0, 0, 1, 1] {
            search_wreck(&mut s, 0.9);
            assert_eq!(s.goods.get(Good::Cpu), expected);
        }
        search_wreck(&mut s, 0.0);
        assert_eq!(s.goods.get(Good::Cpu), 2);
        assert!(s.research.cpu_found);
    }

    #[test]
    fn a_turret_takes_a_processor_and_alloy() {
        let mut s = ColonyState { scrap: 500.0, crystal: 500.0, ..default() };
        assert!(!s.can_build(BuildingType::Turret));
        s.goods.have = [25, 0, 1];
        assert!(s.can_build(BuildingType::Turret));
        s.pay_for(BuildingType::Turret);
        assert_eq!((s.scrap, s.goods.have), (500.0, [5, 0, 0]));
    }
}
