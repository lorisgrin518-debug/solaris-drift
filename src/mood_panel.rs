//! Onglet « Bonheur » du tableau d'équipage : ce qui réjouit et ce qui pèse sur chaque colon.
use bevy::prelude::*;

use crate::colonists::Colonist;
use crate::mood::BREAKING_POINT;
use crate::state::AppScreen;
use crate::ui::{TEXT_GOLD, TEXT_MAIN, TEXT_MUTED};

pub struct MoodPanelPlugin;

impl Plugin for MoodPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, update_mood.run_if(in_state(AppScreen::Playing)));
    }
}

#[derive(Clone, Copy)]
enum Line {
    Level,
    Good,
    Bad,
}
#[derive(Component)]
struct MoodText(Entity, Line);
#[derive(Component)]
struct MoodBar(Entity);

const CARD_W: f32 = 214.0;
const GOOD: Color = Color::srgb(0.56, 0.93, 0.50);
const BAD: Color = Color::srgb(1.0, 0.56, 0.46);

pub fn panel_width(crew: usize) -> f32 {
    (CARD_W + 8.0) * crew.clamp(3, 5) as f32 - 8.0 + 32.0
}

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: size, ..default() }, TextColor(color))
}

pub fn spawn_mood(p: &mut ChildBuilder, crew: &[(Entity, &str)]) {
    p.spawn(text(
        format!("Le moral rejoint peu a peu la somme de ces causes (base 50). Sous {BREAKING_POINT:.0}, un colon finit par craquer."),
        11.5,
        TEXT_MUTED,
    ));
    p.spawn(Node { column_gap: Val::Px(8.0), row_gap: Val::Px(8.0), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|row| {
        for &(ent, name) in crew {
            row.spawn((
                Node {
                    width: Val::Px(CARD_W),
                    min_height: Val::Px(200.0),
                    padding: UiRect::all(Val::Px(9.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.15, 0.10, 0.07)),
                BorderRadius::all(Val::Px(6.0)),
            ))
            .with_children(|c| {
                c.spawn(text(name, 13.5, TEXT_GOLD));
                c.spawn((
                    Node { width: Val::Percent(100.0), height: Val::Px(6.0), ..default() },
                    BackgroundColor(Color::srgb(0.27, 0.20, 0.16)),
                ))
                .with_children(|b| {
                    b.spawn((MoodBar(ent), Node { height: Val::Percent(100.0), ..default() }, BackgroundColor(GOOD)));
                });
                c.spawn((MoodText(ent, Line::Level), text("", 12.0, TEXT_MAIN)));
                c.spawn((MoodText(ent, Line::Good), text("", 11.0, GOOD)));
                c.spawn((MoodText(ent, Line::Bad), text("", 11.0, BAD)));
            });
        }
    });
    p.spawn(text("Table, Chambre et Coin detente (menu Camp) rendent l'equipage plus heureux.", 11.0, TEXT_MUTED));
}

fn update_mood(
    colonists: Query<&Colonist>,
    mut texts: Query<(&MoodText, &mut Text)>,
    mut bars: Query<(&MoodBar, &mut Node, &mut BackgroundColor)>,
) {
    for (line, mut t) in &mut texts {
        let Ok(c) = colonists.get(line.0) else { continue };
        let list = |good: bool| {
            let mut causes: Vec<_> = c.causes().into_iter().filter(|(_, v)| (*v > 0.0) == good).collect();
            causes.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
            causes.iter().map(|(label, v)| format!("{v:+.0} {label}")).collect::<Vec<_>>().join("\n")
        };
        let value = match line.1 {
            _ if !c.is_alive() => if matches!(line.1, Line::Level) { "Decede".into() } else { String::new() },
            Line::Level if c.mood.crisis().is_some() => format!("Moral {:.0}   EN CRISE", c.morale),
            Line::Level => format!("Moral {:.0}   vers {:.0}", c.morale, c.mood_target()),
            Line::Good => list(true),
            Line::Bad => list(false),
        };
        if t.0 != value {
            t.0 = value;
        }
    }
    for (bar, mut node, mut bg) in &mut bars {
        let Ok(c) = colonists.get(bar.0) else { continue };
        let width = Val::Percent(if c.is_alive() { c.morale } else { 0.0 });
        if node.width != width {
            node.width = width;
        }
        bg.set_if_neq(BackgroundColor(if c.morale < BREAKING_POINT { BAD } else if c.morale < 50.0 { TEXT_GOLD } else { GOOD }));
    }
}
