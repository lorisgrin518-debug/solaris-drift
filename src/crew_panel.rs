//! Tableau d'équipage : compétences, traits et priorités de tâches de chaque colon.
use bevy::prelude::*;
use bevy::ui::FocusPolicy;

use crate::colonists::Colonist;
use crate::hud::{short_name, CrewUi};
use crate::skills::{Interest, Job, Priority, Skill};
use crate::mood_panel::{panel_width, spawn_mood};
use crate::schedule::{spawn_schedule, PANEL_WIDTH};
use crate::state::{AppScreen, CrewTab, Selection};
use crate::ui::{BG_BTN, BORDER_AMBER, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED};

pub struct CrewPanelPlugin;

impl Plugin for CrewPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (sync_crew_panel, (handle_priority_clicks, update_cells).chain().run_if(in_state(AppScreen::Playing))),
        );
    }
}

#[derive(Component)]
struct CrewPanelRoot(CrewTab, usize);
#[derive(Component)]
struct TabBtn(CrewTab);
#[derive(Component)]
struct CloseBtn;
#[derive(Component)]
struct PriorityCell(Entity, Job);
#[derive(Component)]
struct PriorityText(Entity, Job);
#[derive(Component)]
struct TraitsText(Entity);

const NAME_W: f32 = 210.0;
const CELL_W: f32 = 88.0;
const LIKES: Color = Color::srgb(0.56, 0.93, 0.50);
const DISLIKES: Color = Color::srgb(1.0, 0.56, 0.46);

fn interest_color(interest: Interest) -> Color {
    match interest {
        Interest::Likes => LIKES,
        Interest::Neutral => TEXT_MAIN,
        Interest::Dislikes => DISLIKES,
        Interest::Incapable => TEXT_MUTED,
    }
}

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: size, ..default() }, TextColor(color))
}

/// Le tableau n'existe que lorsqu'il est ouvert : il reflète toujours l'équipage de la partie en cours.
fn sync_crew_panel(
    mut commands: Commands,
    screen: Res<State<AppScreen>>,
    sel: Res<Selection>,
    existing: Query<(Entity, &CrewPanelRoot)>,
    colonists: Query<(Entity, &Colonist)>,
) {
    let open = sel.crew_open && *screen.get() == AppScreen::Playing;
    let (tab, count) = (sel.crew_tab, colonists.iter().count());
    for (e, root) in &existing {
        if open && (root.0, root.1) == (tab, count) {
            return;
        }
        commands.entity(e).despawn_recursive();
    }
    if !open {
        return;
    }
    let width = match tab {
        CrewTab::Priorities => NAME_W + (CELL_W + 6.0) * Job::ALL.len() as f32 + 32.0,
        CrewTab::Schedule => PANEL_WIDTH,
        CrewTab::Mood => panel_width(count),
    };
    commands
        .spawn((
            CrewPanelRoot(tab, count),
            CrewUi,
            Interaction::default(),
            FocusPolicy::Block,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(200.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-width / 2.0)),
                width: Val::Px(width),
                padding: UiRect::all(Val::Px(14.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.05, 0.04, 0.985)),
            BorderColor(BORDER_AMBER),
            BorderRadius::all(Val::Px(10.0)),
            GlobalZIndex(15),
        ))
        .with_children(|p| {
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() })
                .with_children(|row| {
                    row.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|tabs| {
                        for (kind, label) in [(CrewTab::Priorities, "PRIORITES"), (CrewTab::Schedule, "EMPLOI DU TEMPS"), (CrewTab::Mood, "BONHEUR")] {
                            let active = kind == tab;
                            tabs.spawn((
                                Button,
                                TabBtn(kind),
                                Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), ..default() },
                                BackgroundColor(if active { Color::srgb(0.36, 0.21, 0.11) } else { Color::NONE }),
                                BorderRadius::all(Val::Px(5.0)),
                            ))
                            .with_children(|b| {
                                b.spawn(text(label, 14.0, if active { TEXT_GOLD } else { TEXT_MUTED }));
                            });
                        }
                    });
                    row.spawn((
                        Button,
                        CloseBtn,
                        Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)), ..default() },
                        BackgroundColor(BG_BTN),
                        BorderRadius::all(Val::Px(5.0)),
                    ))
                    .with_children(|b| {
                        b.spawn(text("Fermer", 12.0, Color::WHITE));
                    });
                });
            let crew: Vec<_> = colonists.iter().map(|(e, c)| (e, short_name(c.name))).collect();
            match tab {
                CrewTab::Priorities => {}
                CrewTab::Schedule => return spawn_schedule(p, &crew),
                CrewTab::Mood => return spawn_mood(p, &crew),
            }
            p.spawn(text("Cliquez sur une case pour changer la priorite. Le niveau monte avec la pratique.", 11.5, TEXT_MUTED));
            p.spawn(Node { column_gap: Val::Px(18.0), ..default() }).with_children(|row| {
                row.spawn(text("Vert : aime (moral +, apprend vite)", 11.5, LIKES));
                row.spawn(text("Rouge : n'aime pas (moral -, niveau 6 max)", 11.5, DISLIKES));
            });
            p.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|row| {
                row.spawn(Node { width: Val::Px(NAME_W), ..default() });
                for job in Job::ALL {
                    row.spawn(Node { width: Val::Px(CELL_W), justify_content: JustifyContent::Center, ..default() })
                        .with_children(|c| {
                            c.spawn(text(job.name(), 12.5, TEXT_MAIN));
                        });
                }
            });
            for (ent, c) in &colonists {
                p.spawn(Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                    row.spawn(Node {
                        width: Val::Px(NAME_W),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(2.0),
                        ..default()
                    })
                    .with_children(|n| {
                        n.spawn(text(format!("{} - {}", c.name, c.role), 12.5, Color::WHITE));
                        n.spawn((TraitsText(ent), text("", 10.5, TEXT_MUTED)));
                    });
                    for job in Job::ALL {
                        row.spawn((
                            Button,
                            PriorityCell(ent, job),
                            Node {
                                width: Val::Px(CELL_W),
                                padding: UiRect::vertical(Val::Px(6.0)),
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(BG_BTN),
                            BorderColor(Color::NONE),
                            BorderRadius::all(Val::Px(5.0)),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                PriorityText(ent, job),
                                text("", 11.5, TEXT_MAIN),
                                TextLayout::new_with_justify(JustifyText::Center),
                            ));
                        });
                    }
                });
            }
        });
}

fn handle_priority_clicks(
    mut sel: ResMut<Selection>,
    mut colonists: Query<&mut Colonist>,
    cells: Query<(&Interaction, &PriorityCell), Changed<Interaction>>,
    close: Query<&Interaction, (Changed<Interaction>, With<CloseBtn>)>,
    tabs: Query<(&Interaction, &TabBtn), Changed<Interaction>>,
) {
    for (inter, tab) in &tabs {
        if *inter == Interaction::Pressed {
            sel.crew_tab = tab.0;
        }
    }
    for (inter, cell) in &cells {
        if *inter == Interaction::Pressed {
            if let Ok(mut c) = colonists.get_mut(cell.0) {
                if c.is_alive() && c.skills.can(cell.1.skill()) {
                    c.priorities.cycle(cell.1);
                }
            }
        }
    }
    if close.iter().any(|i| *i == Interaction::Pressed) {
        sel.crew_open = false;
    }
}

fn update_cells(
    colonists: Query<&Colonist>,
    mut cells: Query<(&PriorityCell, &Interaction, &mut BackgroundColor, &mut BorderColor)>,
    mut texts: Query<(&PriorityText, &mut Text, &mut TextColor), Without<TraitsText>>,
    mut traits: Query<(&TraitsText, &mut Text), Without<PriorityText>>,
) {
    for (cell, inter, mut bg, mut border) in &mut cells {
        let Ok(c) = colonists.get(cell.0) else { continue };
        let color = match c.priorities.get(cell.1) {
            _ if !c.is_alive() || !c.skills.can(cell.1.skill()) => Color::srgb(0.12, 0.11, 0.11),
            Priority::High => Color::srgb(0.60, 0.27, 0.04),
            Priority::Normal => Color::srgb(0.36, 0.21, 0.11),
            Priority::Low => BG_BTN,
            Priority::Never => Color::srgb(0.12, 0.09, 0.08),
        };
        bg.set_if_neq(BackgroundColor(color));
        border.set_if_neq(BorderColor(if *inter == Interaction::None { Color::NONE } else { TEXT_GOLD }));
    }
    for (cell, mut t, mut color) in &mut texts {
        let Ok(c) = colonists.get(cell.0) else { continue };
        let skill = cell.1.skill();
        let wanted = interest_color(c.skills.interest(skill));
        if color.0 != wanted {
            color.0 = wanted;
        }
        let value = if c.skills.can(skill) {
            format!("{}\nniveau {}", c.priorities.get(cell.1).name(), c.skills.level(skill))
        } else {
            "Incapable\n-".to_string()
        };
        if t.0 != value {
            t.0 = value;
        }
    }
    for (row, mut t) in &mut traits {
        let Ok(c) = colonists.get(row.0) else { continue };
        let value = if c.is_alive() {
            let names: Vec<_> = c.traits.iter().map(|t| t.name()).collect();
            let taste = match c.skills.interest(Skill::Combat) {
                Interest::Likes => " (aime)",
                Interest::Dislikes => " (n'aime pas)",
                _ => "",
            };
            format!("{}\nCombat niveau {}{taste}", names.join(", "), c.skills.level(Skill::Combat))
        } else {
            "Decede".to_string()
        };
        if t.0 != value {
            t.0 = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{Priorities, Skills};

    /// Ouvre le tableau, clique sur une case, puis le referme.
    #[test]
    fn clicking_a_cell_changes_the_priority_and_close_removes_the_panel() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .insert_state(AppScreen::Playing)
            .insert_resource(Selection { crew_open: true, ..default() })
            .add_plugins(CrewPanelPlugin);
        let mut c = Colonist::new("Test", "Test", Vec3::ZERO);
        c.skills = Skills::new([4; 7], [Interest::Neutral, Interest::Neutral, Interest::Neutral, Interest::Incapable, Interest::Neutral, Interest::Neutral, Interest::Neutral]);
        c.priorities = Priorities([Priority::High; 8]);
        let ent = app.world_mut().spawn(c).id();
        app.update();

        let world = app.world_mut();
        let cell = world
            .query::<(Entity, &PriorityCell)>()
            .iter(world)
            .find(|(_, p)| p.1 == Job::Mine)
            .map(|(e, _)| e)
            .expect("la case existe");
        *world.get_mut::<Interaction>(cell).unwrap() = Interaction::Pressed;
        app.update();
        app.update();
        let p = app.world().get::<Colonist>(ent).unwrap().priorities;
        assert_eq!(p.get(Job::Mine), Priority::Normal, "un seul changement par clic");
        assert_eq!(p.get(Job::Heal), Priority::High);

        // Une tâche dont le colon est incapable ne se règle pas
        let world = app.world_mut();
        let heal = world.query::<(Entity, &PriorityCell)>().iter(world).find(|(_, p)| p.1 == Job::Heal).unwrap().0;
        *world.get_mut::<Interaction>(heal).unwrap() = Interaction::Pressed;
        app.update();
        assert_eq!(app.world().get::<Colonist>(ent).unwrap().priorities.get(Job::Heal), Priority::High);

        let world = app.world_mut();
        let close = world.query_filtered::<Entity, With<CloseBtn>>().single(world);
        *world.get_mut::<Interaction>(close).unwrap() = Interaction::Pressed;
        app.update();
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query::<&CrewPanelRoot>().iter(world).count(), 0);
    }
}
