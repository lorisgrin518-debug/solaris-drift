//! Boutons des vivres : semis d'un champ, chasse d'un animal et plats à garder en stock.
use bevy::prelude::*;

use crate::fauna::PeacefulAnimal;
use crate::food::{Crop, Dish, Field};
use crate::state::{AppScreen, ColonyState, SelectedKind, Selection};
use crate::ui::{BG_ACCENT, BG_BTN, BG_BTN_HOVER, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED};

pub struct FoodUiPlugin;

impl Plugin for FoodUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (handle_clicks, update_choices, update_dishes).chain().run_if(in_state(AppScreen::Playing)));
    }
}

/// Bouton de la fiche de sélection.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Choice {
    Hunt,
    Sow(Crop),
}
#[derive(Component)]
struct HuntLabel;
#[derive(Component)]
struct DishStep(Dish, bool);
#[derive(Component)]
struct DishStock(Dish);

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: size, ..default() }, TextColor(color))
}

pub fn spawn_choices(row: &mut ChildBuilder) {
    for choice in std::iter::once(Choice::Hunt).chain(Crop::ALL.map(Choice::Sow)) {
        row.spawn((
            Button,
            choice,
            Node { display: Display::None, padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)), ..default() },
            BackgroundColor(BG_BTN),
            BorderRadius::all(Val::Px(6.0)),
        ))
        .with_children(|b| match choice {
            Choice::Hunt => {
                b.spawn((HuntLabel, text("", 12.0, Color::WHITE)));
            }
            Choice::Sow(crop) => {
                b.spawn(text(crop.name(), 12.0, Color::WHITE));
            }
        });
    }
}

pub fn spawn_dishes(panel: &mut ChildBuilder) {
    panel.spawn(text("Repas a garder en stock (Cuisine alimentee)", 11.5, TEXT_GOLD));
    for dish in Dish::ALL {
        panel
            .spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() })
            .with_children(|row| {
                row.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                    c.spawn(text(dish.name(), 12.5, Color::WHITE));
                    c.spawn(text(dish.recipe_label(), 10.5, TEXT_MUTED));
                });
                row.spawn(Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, ..default() }).with_children(|c| {
                    for more in [false, true] {
                        if more {
                            c.spawn(Node { width: Val::Px(52.0), justify_content: JustifyContent::Center, ..default() }).with_children(|n| {
                                n.spawn((DishStock(dish), text("", 12.5, TEXT_MAIN)));
                            });
                        }
                        c.spawn((
                            Button,
                            DishStep(dish, more),
                            Node { width: Val::Px(26.0), padding: UiRect::vertical(Val::Px(4.0)), justify_content: JustifyContent::Center, ..default() },
                            BackgroundColor(BG_BTN),
                            BorderRadius::all(Val::Px(5.0)),
                        ))
                        .with_children(|b| {
                            b.spawn(text(if more { "+" } else { "-" }, 13.0, Color::WHITE));
                        });
                    }
                });
            });
    }
}

fn update_choices(
    state: Res<ColonyState>,
    sel: Res<Selection>,
    fields: Query<&Field>,
    animals: Query<&PeacefulAnimal>,
    mut buttons: Query<(&Choice, &Interaction, &mut Node, &mut BackgroundColor)>,
    mut hunt_label: Query<&mut Text, With<HuntLabel>>,
) {
    let field = match sel.selected {
        Some(SelectedKind::Building(e)) => fields.get(e).ok(),
        _ => None,
    };
    let prey = match sel.selected {
        Some(SelectedKind::Animal(e)) => animals.get(e).ok().filter(|a| !a.tamed),
        _ => None,
    };
    for (choice, inter, mut node, mut bg) in &mut buttons {
        let (visible, active) = match *choice {
            Choice::Hunt => (prey.is_some(), prey.is_some_and(|a| a.hunted)),
            Choice::Sow(crop) => (field.is_some() && crop.unlocked(&state.research), field.is_some_and(|f| f.crop == crop)),
        };
        let display = if visible { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        bg.set_if_neq(BackgroundColor(if active {
            BG_ACCENT
        } else if *inter != Interaction::None {
            BG_BTN_HOVER
        } else {
            BG_BTN
        }));
    }
    if let (Some(a), Ok(mut t)) = (prey, hunt_label.get_single_mut()) {
        let label = if a.hunted { "Annuler la chasse".to_string() } else { format!("Chasser ({:.0} viandes)", a.meat()) };
        if t.0 != label {
            t.0 = label;
        }
    }
}

fn update_dishes(
    state: Res<ColonyState>,
    mut stocks: Query<(&DishStock, &mut Text)>,
    mut steps: Query<(&Interaction, &mut BackgroundColor), With<DishStep>>,
) {
    for (stock, mut t) in &mut stocks {
        let value = format!("{} / {}", state.pantry.ready(stock.0), state.pantry.goal(stock.0));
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
    sel: Res<Selection>,
    mut fields: Query<&mut Field>,
    mut animals: Query<&mut PeacefulAnimal>,
    choices: Query<(&Interaction, &Choice), Changed<Interaction>>,
    steps: Query<(&Interaction, &DishStep), Changed<Interaction>>,
) {
    for (inter, choice) in &choices {
        if *inter != Interaction::Pressed {
            continue;
        }
        match (*choice, sel.selected) {
            (Choice::Sow(crop), Some(SelectedKind::Building(e))) => {
                if let Ok(mut f) = fields.get_mut(e) {
                    f.crop = crop;
                }
            }
            (Choice::Hunt, Some(SelectedKind::Animal(e))) => {
                if let Ok(mut a) = animals.get_mut(e) {
                    state.log(a.toggle_hunt());
                }
            }
            _ => {}
        }
    }
    for (inter, step) in &steps {
        if *inter == Interaction::Pressed {
            state.pantry.change_goal(step.0, step.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::research::{research_knowing, Species};

    #[test]
    fn buttons_choose_the_crop_the_prey_and_the_menu() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .insert_state(AppScreen::Playing)
            .init_resource::<Selection>()
            .insert_resource(ColonyState { research: research_knowing(&[Species::Ember]), ..default() })
            .add_plugins(FoodUiPlugin);
        app.world_mut().commands().spawn(Node::default()).with_children(|p| {
            spawn_choices(p);
            spawn_dishes(p);
        });
        let field = app.world_mut().spawn(Field::default()).id();
        let prey = app.world_mut().spawn(PeacefulAnimal::new(Species::Fennec, Vec3::ZERO)).id();
        let shown = |app: &mut App| -> Vec<Choice> {
            let w = app.world_mut();
            w.query::<(&Choice, &Node)>().iter(w).filter(|(_, n)| n.display == Display::Flex).map(|(c, _)| *c).collect()
        };
        let press = |app: &mut App, choice: Choice| {
            let w = app.world_mut();
            let e = w.query::<(Entity, &Choice)>().iter(w).find(|(_, c)| **c == choice).unwrap().0;
            *w.get_mut::<Interaction>(e).unwrap() = Interaction::Pressed;
            app.update();
        };

        app.world_mut().resource_mut::<Selection>().selected = Some(SelectedKind::Building(field));
        app.update();
        assert_eq!(shown(&mut app), [Choice::Sow(Crop::Cactus), Choice::Sow(Crop::Ember)]);
        press(&mut app, Choice::Sow(Crop::Ember));
        assert_eq!(app.world().get::<Field>(field).unwrap().crop, Crop::Ember);

        app.world_mut().resource_mut::<Selection>().selected = Some(SelectedKind::Animal(prey));
        app.update();
        assert_eq!(shown(&mut app), [Choice::Hunt]);
        press(&mut app, Choice::Hunt);
        assert!(app.world().get::<PeacefulAnimal>(prey).unwrap().hunted);

        let w = app.world_mut();
        let plus = w.query::<(Entity, &DishStep)>().iter(w).find(|(_, d)| d.0 == Dish::Stew && d.1).unwrap().0;
        *w.get_mut::<Interaction>(plus).unwrap() = Interaction::Pressed;
        app.update();
        app.update();
        assert_eq!(app.world().resource::<ColonyState>().pantry.goal(Dish::Stew), 5);
    }
}
