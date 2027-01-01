//! Plats à garder en stock, dans la fenêtre Fabriquer.
use bevy::prelude::*;

use crate::food::Dish;
use crate::state::{AppScreen, ColonyState};
use crate::ui::{BG_BTN, BG_BTN_HOVER, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED};

pub struct FoodUiPlugin;

impl Plugin for FoodUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (handle_clicks, update_dishes).chain().run_if(in_state(AppScreen::Playing)));
    }
}

#[derive(Component)]
struct DishStep(Dish, bool);
#[derive(Component)]
struct DishStock(Dish);

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: size, ..default() }, TextColor(color))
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

fn handle_clicks(mut state: ResMut<ColonyState>, steps: Query<(&Interaction, &DishStep), Changed<Interaction>>) {
    for (inter, step) in &steps {
        if *inter == Interaction::Pressed {
            state.pantry.change_goal(step.0, step.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plus_button_raises_the_number_of_meals_to_keep() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .insert_state(AppScreen::Playing)
            .init_resource::<ColonyState>()
            .add_plugins(FoodUiPlugin);
        app.world_mut().commands().spawn(Node::default()).with_children(spawn_dishes);
        app.update();
        let w = app.world_mut();
        let plus = w.query::<(Entity, &DishStep)>().iter(w).find(|(_, d)| d.0 == Dish::Stew && d.1).unwrap().0;
        *w.get_mut::<Interaction>(plus).unwrap() = Interaction::Pressed;
        app.update();
        app.update();
        assert_eq!(app.world().resource::<ColonyState>().pantry.goal(Dish::Stew), 5);
    }
}
