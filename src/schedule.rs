//! Emploi du temps des colons : une occupation pour chaque heure de la journée, et la grille pour la peindre.
use bevy::prelude::*;

use crate::colonists::Colonist;
use crate::state::{AppScreen, ColonyState};
use crate::ui::{BG_BTN, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Slot {
    /// Travaille s'il y a de quoi faire, se détend si le moral est bas.
    Free,
    #[default]
    Work,
    Relax,
    Sleep,
}

impl Slot {
    pub const ALL: [Self; 4] = [Self::Free, Self::Work, Self::Relax, Self::Sleep];

    pub fn name(self) -> &'static str {
        match self {
            Self::Free => "Libre",
            Self::Work => "Travail",
            Self::Relax => "Detente",
            Self::Sleep => "Sommeil",
        }
    }

    fn color(self) -> Color {
        match self {
            Self::Free => Color::srgb(0.46, 0.44, 0.41),
            Self::Work => Color::srgb(0.72, 0.36, 0.10),
            Self::Relax => Color::srgb(0.30, 0.56, 0.32),
            Self::Sleep => Color::srgb(0.22, 0.36, 0.66),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Schedule(pub [Slot; 24]);

impl Default for Schedule {
    /// Sommeil 23h-4h, travail la journée avec une pause à midi, détente le soir.
    fn default() -> Self {
        Self(std::array::from_fn(|h| match h {
            23 | 0..=3 => Slot::Sleep,
            6..=11 | 13..=18 => Slot::Work,
            19..=21 => Slot::Relax,
            _ => Slot::Free,
        }))
    }
}

impl Schedule {
    pub fn at(&self, hour: f32) -> Slot {
        self.0[(hour as usize).min(23)]
    }
}

pub struct SchedulePlugin;

impl Plugin for SchedulePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Brush>()
            .add_systems(Update, (handle_schedule_clicks, update_schedule).chain().run_if(in_state(AppScreen::Playing)));
    }
}

/// Occupation que l'on est en train de peindre.
#[derive(Resource, Default)]
struct Brush(Slot);
#[derive(Component)]
struct BrushBtn(Slot);
#[derive(Component)]
struct SlotCell(Entity, usize);
#[derive(Component)]
struct CopyBtn(Entity);
#[derive(Component)]
struct HourLabel(usize);

const NAME_W: f32 = 70.0;
const SLOT_W: f32 = 22.0;

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: size, ..default() }, TextColor(color))
}

pub const PANEL_WIDTH: f32 = NAME_W + (SLOT_W + 2.0) * 24.0 + 80.0 + 32.0;

/// Contenu de l'onglet « Emploi du temps » du tableau d'équipage.
pub fn spawn_schedule(p: &mut ChildBuilder, crew: &[(Entity, &str)]) {
    p.spawn(text("Choisissez une occupation, puis cliquez ou glissez sur les heures.", 11.5, TEXT_MUTED));
    p.spawn(Node { column_gap: Val::Px(8.0), ..default() }).with_children(|row| {
        for slot in Slot::ALL {
            row.spawn((
                Button,
                BrushBtn(slot),
                Node {
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(5.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(slot.color()),
                BorderColor(Color::NONE),
                BorderRadius::all(Val::Px(5.0)),
            ))
            .with_children(|b| {
                b.spawn(text(slot.name(), 12.0, Color::WHITE));
            });
        }
    });
    p.spawn(Node { column_gap: Val::Px(2.0), ..default() }).with_children(|row| {
        row.spawn(Node { width: Val::Px(NAME_W), ..default() });
        for h in 0..24 {
            row.spawn(Node { width: Val::Px(SLOT_W), justify_content: JustifyContent::Center, ..default() }).with_children(|c| {
                c.spawn((HourLabel(h), text(format!("{h:02}"), 11.0, TEXT_MUTED)));
            });
        }
    });
    for &(ent, name) in crew {
        p.spawn(Node { column_gap: Val::Px(2.0), align_items: AlignItems::Center, ..default() }).with_children(|row| {
            row.spawn(Node { width: Val::Px(NAME_W), ..default() }).with_children(|n| {
                n.spawn(text(name, 12.5, TEXT_MAIN));
            });
            for h in 0..24 {
                row.spawn((
                    Button,
                    SlotCell(ent, h),
                    Node { width: Val::Px(SLOT_W), height: Val::Px(26.0), border: UiRect::all(Val::Px(2.0)), ..default() },
                    BackgroundColor(BG_BTN),
                    BorderColor(Color::NONE),
                    BorderRadius::all(Val::Px(4.0)),
                ));
            }
            row.spawn((
                Button,
                CopyBtn(ent),
                Node { margin: UiRect::left(Val::Px(6.0)), padding: UiRect::axes(Val::Px(7.0), Val::Px(5.0)), ..default() },
                BackgroundColor(BG_BTN),
                BorderRadius::all(Val::Px(5.0)),
            ))
            .with_children(|b| {
                b.spawn(text("A tous", 11.0, TEXT_MAIN));
            });
        });
    }
    p.spawn(text("Libre : travaille s'il y a de quoi faire, se repose si le moral est bas.", 11.0, TEXT_MUTED));
    p.spawn(text("Detente : le moral remonte, au Coin detente ou pres d'un feu de camp. Les blesses sont soignes a toute heure eveillee.", 11.0, TEXT_MUTED));
}

fn handle_schedule_clicks(
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    mut brush: ResMut<Brush>,
    mut colonists: Query<&mut Colonist>,
    brushes: Query<(&Interaction, &BrushBtn), Changed<Interaction>>,
    cells: Query<(&Interaction, &SlotCell), Changed<Interaction>>,
    copies: Query<(&Interaction, &CopyBtn), Changed<Interaction>>,
) {
    for (inter, b) in &brushes {
        if *inter == Interaction::Pressed {
            brush.0 = b.0;
        }
    }
    let dragging = mouse.is_some_and(|m| m.pressed(MouseButton::Left));
    for (inter, cell) in &cells {
        if *inter == Interaction::Pressed || (*inter == Interaction::Hovered && dragging) {
            if let Ok(mut c) = colonists.get_mut(cell.0) {
                c.schedule.0[cell.1] = brush.0;
            }
        }
    }
    for (inter, copy) in &copies {
        if *inter == Interaction::Pressed {
            if let Ok(model) = colonists.get(copy.0).map(|c| c.schedule) {
                for mut c in &mut colonists {
                    c.schedule = model;
                }
            }
        }
    }
}

fn update_schedule(
    state: Res<ColonyState>,
    brush: Res<Brush>,
    colonists: Query<&Colonist>,
    mut cells: Query<(&SlotCell, &Interaction, &mut BackgroundColor, &mut BorderColor)>,
    mut brushes: Query<(&BrushBtn, &mut BorderColor), Without<SlotCell>>,
    mut hours: Query<(&HourLabel, &mut TextColor)>,
) {
    for (cell, inter, mut bg, mut border) in &mut cells {
        let Ok(c) = colonists.get(cell.0) else { continue };
        let color = if c.is_alive() { c.schedule.0[cell.1].color() } else { Color::srgb(0.12, 0.11, 0.11) };
        bg.set_if_neq(BackgroundColor(color));
        border.set_if_neq(BorderColor(if *inter == Interaction::None { Color::NONE } else { TEXT_GOLD }));
    }
    for (b, mut border) in &mut brushes {
        border.set_if_neq(BorderColor(if b.0 == brush.0 { Color::WHITE } else { Color::NONE }));
    }
    for (h, mut color) in &mut hours {
        let wanted = if h.0 == state.hour as usize { TEXT_GOLD } else { TEXT_MUTED };
        if color.0 != wanted {
            color.0 = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_day_is_balanced_and_every_hour_is_covered() {
        let s = Schedule::default();
        let count = |slot| s.0.iter().filter(|x| **x == slot).count();
        assert_eq!((count(Slot::Sleep), count(Slot::Work), count(Slot::Relax), count(Slot::Free)), (5, 12, 3, 4));
        assert_eq!((s.at(23.9), s.at(0.0), s.at(6.0), s.at(24.0)), (Slot::Sleep, Slot::Sleep, Slot::Work, Slot::Sleep));
    }

    fn press<C: Component>(app: &mut App, matches: impl Fn(&C) -> bool) {
        let world = app.world_mut();
        let e = world.query::<(Entity, &C)>().iter(world).find(|(_, c)| matches(c)).map(|(e, _)| e).expect("bouton absent");
        *world.get_mut::<Interaction>(e).unwrap() = Interaction::Pressed;
        app.update();
    }

    #[test]
    fn painting_an_hour_then_copying_it_to_everyone() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .insert_state(AppScreen::Playing)
            .init_resource::<ColonyState>()
            .add_plugins(SchedulePlugin);
        let [a, b] = ["A", "B"].map(|n| app.world_mut().spawn(Colonist::new(n, "Test", Vec3::ZERO)).id());
        app.world_mut().commands().spawn(Node::default()).with_children(|p| spawn_schedule(p, &[(a, "A"), (b, "B")]));
        app.update();

        press::<BrushBtn>(&mut app, |x| x.0 == Slot::Relax);
        press::<SlotCell>(&mut app, |x| x.0 == a && x.1 == 8);
        let slot = |app: &App, e| app.world().get::<Colonist>(e).unwrap().schedule.0[8];
        assert_eq!((slot(&app, a), slot(&app, b)), (Slot::Relax, Slot::Work));
        press::<CopyBtn>(&mut app, |x| x.0 == a);
        assert_eq!(slot(&app, b), Slot::Relax);
    }
}
