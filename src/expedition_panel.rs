//! Fenêtre « Expedition » : destinations à gauche, équipe et pronostic à droite.
use bevy::prelude::*;
use bevy::ui::FocusPolicy;

use crate::colonists::Colonist;
use crate::expedition::{forecast, launch, unfit, Destination, TEAM_MAX};
use crate::hud::{short_name, CrewUi};
use crate::skills::Skill;
use crate::state::{AppScreen, ColonyState, Selection};
use crate::ui::{BG_BTN, BG_BTN_HOVER, BORDER_AMBER, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED};

pub struct ExpeditionPanelPlugin;

impl Plugin for ExpeditionPanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Planning>()
            .add_systems(Update, ((handle_clicks, update_hover).run_if(in_state(AppScreen::Playing)), sync_panel).chain());
    }
}

/// Expédition en préparation.
#[derive(Resource, Default)]
struct Planning {
    dest: Destination,
    team: Vec<Entity>,
}

#[derive(PartialEq, Clone)]
struct Row<T> {
    id: T,
    name: &'static str,
    detail: String,
    note: String,
    enabled: bool,
    picked: bool,
}

/// Tout ce qu'affiche la fenêtre : elle est refaite quand l'un de ces éléments change.
#[derive(PartialEq, Clone)]
struct Content {
    places: Vec<Row<Destination>>,
    crew: Vec<Row<Entity>>,
    /// Équipe en route : noms, retour, avancement en pourcentage.
    trip: Option<(String, String, u32)>,
    forecast: String,
    can_go: bool,
    report: Option<String>,
}

#[derive(Component)]
struct ExpeditionRoot(Content);
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum PanelBtn {
    Place(Destination),
    Member(Entity),
    Go,
    Close,
}

const COLUMN: f32 = 370.0;

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: size, ..default() }, TextColor(color))
}

fn describe(state: &ColonyState, plan: &Planning, colonists: &Query<(Entity, &mut Colonist)>) -> Content {
    let ex = &state.expeditions;
    let dest = plan.dest;
    let places = Destination::ALL
        .into_iter()
        .filter(|d| *d != Destination::Signal || ex.is_ready(*d))
        .map(|d| {
            let (ready, left) = (ex.is_ready(d), ex.hours_left(d).ceil());
            Row {
                id: d,
                name: d.name(),
                detail: format!("{} - {:.0} h - {}", d.promise(), d.hours(), d.skill().name()),
                note: match (d, ready) {
                    (Destination::Signal, _) => format!("Encore {left:.0} h"),
                    (_, false) => format!("Dans {left:.0} h"),
                    _ => String::new(),
                },
                enabled: ready && ex.trip.is_none(),
                picked: d == dest && ex.trip.is_none(),
            }
        })
        .collect();
    let trip = ex.trip.as_ref().map(|t| {
        let names: Vec<_> = t.team.iter().filter_map(|e| colonists.get(*e).ok()).map(|(_, c)| short_name(c.name)).collect();
        let total = t.dest.hours();
        (
            format!("{} : {}", t.dest.name(), names.join(", ")),
            format!("Retour dans {:.0} h", t.left.ceil()),
            ((1.0 - t.left.ceil() / total) * 100.0) as u32,
        )
    });
    let crew = colonists
        .iter()
        .filter(|(_, c)| c.is_alive())
        .map(|(e, c)| {
            let skill = dest.skill();
            let no = unfit(c);
            let picked = plan.team.contains(&e);
            Row {
                id: e,
                name: short_name(c.name),
                detail: format!("{} {}, Combat {}", skill.name(), c.skills.level(skill), c.skills.level(Skill::Combat)),
                note: no.unwrap_or(if picked { "Part" } else { "" }).into(),
                enabled: no.is_none(),
                picked,
            }
        })
        .collect();
    let team: Vec<&Colonist> = plan.team.iter().filter_map(|e| colonists.get(*e).ok()).map(|(_, c)| c).collect();
    let cost = dest.provisions() * team.len() as f32;
    let odds = forecast(dest, &team);
    let forecast = if team.is_empty() {
        "Choisissez de 1 a 3 colons.".into()
    } else {
        format!(
            "Butin x{:.1}   Risque de blessure {:.0}%\nVivres emportes : {cost:.0} rations, {cost:.0} eau",
            odds.yields,
            odds.risk * 100.0
        )
    };
    Content {
        places,
        crew,
        trip,
        forecast,
        can_go: !team.is_empty() && ex.is_ready(dest) && state.food >= cost && state.water >= cost,
        report: ex.report.clone(),
    }
}

fn sync_panel(
    mut commands: Commands,
    screen: Res<State<AppScreen>>,
    sel: Res<Selection>,
    state: Res<ColonyState>,
    mut plan: ResMut<Planning>,
    colonists: Query<(Entity, &mut Colonist)>,
    existing: Query<(Entity, &ExpeditionRoot)>,
) {
    let open = sel.expedition_open && *screen.get() == AppScreen::Playing;
    if !open && existing.is_empty() {
        return;
    }
    // Un signal éteint ou un colon devenu inapte sort du plan
    if !state.expeditions.is_ready(plan.dest) && plan.dest == Destination::Signal {
        plan.dest = Destination::default();
    }
    plan.team.retain(|e| colonists.get(*e).is_ok_and(|(_, c)| unfit(c).is_none()));
    let content = describe(&state, &plan, &colonists);
    for (e, root) in &existing {
        if open && root.0 == content {
            return;
        }
        commands.entity(e).despawn_recursive();
    }
    if !open {
        return;
    }
    let width = COLUMN * 2.0 + 14.0 + 32.0;
    commands
        .spawn((
            ExpeditionRoot(content.clone()),
            CrewUi,
            Interaction::default(),
            FocusPolicy::Block,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(180.0),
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
                    row.spawn(text("EXPEDITIONS", 15.0, TEXT_GOLD));
                    button(row, PanelBtn::Close, "Fermer", BG_BTN);
                });
            p.spawn(Node { column_gap: Val::Px(14.0), align_items: AlignItems::FlexStart, ..default() }).with_children(|cols| {
                let column = Node { width: Val::Px(COLUMN), flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() };
                cols.spawn(column.clone()).with_children(|c| {
                    c.spawn(text("Destination", 13.0, TEXT_MAIN));
                    for r in &content.places {
                        spawn_row(c, r, PanelBtn::Place(r.id));
                    }
                    if let Some(report) = &content.report {
                        c.spawn(text("Dernier retour", 13.0, TEXT_MAIN));
                        c.spawn(text(report.as_str(), 11.5, TEXT_MUTED));
                    }
                });
                cols.spawn(column).with_children(|c| {
                    if let Some((team, back, percent)) = &content.trip {
                        c.spawn(text("Equipe en route", 13.0, TEXT_MAIN));
                        c.spawn(text(team.as_str(), 12.5, TEXT_GOLD));
                        c.spawn((
                            Node { width: Val::Percent(100.0), height: Val::Px(8.0), ..default() },
                            BackgroundColor(Color::srgb(0.27, 0.20, 0.16)),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Node { width: Val::Percent(*percent as f32), height: Val::Percent(100.0), ..default() },
                                BackgroundColor(TEXT_GOLD),
                            ));
                        });
                        c.spawn(text(back.as_str(), 12.0, TEXT_MAIN));
                        return;
                    }
                    c.spawn(text(format!("Equipe (de 1 a {TEAM_MAX} colons)"), 13.0, TEXT_MAIN));
                    for r in &content.crew {
                        spawn_row(c, r, PanelBtn::Member(r.id));
                    }
                    c.spawn(text(content.forecast.as_str(), 12.0, TEXT_MAIN));
                    if content.can_go {
                        button(c, PanelBtn::Go, "Partir", Color::srgb(0.62, 0.32, 0.10));
                    }
                });
            });
        });
}

fn button(parent: &mut ChildBuilder, btn: PanelBtn, label: &str, color: Color) {
    parent
        .spawn((
            Button,
            btn,
            Node {
                padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(color),
            BorderRadius::all(Val::Px(5.0)),
        ))
        .with_children(|b| {
            b.spawn(text(label, 12.5, Color::WHITE));
        });
}

fn spawn_row<T>(parent: &mut ChildBuilder, r: &Row<T>, btn: PanelBtn) {
    let mut row = parent.spawn((
        Node {
            padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(if r.enabled { BG_BTN } else { Color::srgb(0.13, 0.10, 0.09) }),
        BorderColor(if r.picked { TEXT_GOLD } else { Color::NONE }),
        BorderRadius::all(Val::Px(5.0)),
    ));
    if r.enabled {
        row.insert((Button, btn));
    }
    row.with_children(|c| {
        c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|n| {
            n.spawn(text(r.name, 12.5, if r.enabled { Color::WHITE } else { TEXT_MUTED }));
            n.spawn(text(r.detail.as_str(), 10.5, TEXT_MUTED));
        });
        c.spawn((text(r.note.as_str(), 11.5, TEXT_GOLD), TextLayout::new_with_no_wrap(), Node { flex_shrink: 0.0, ..default() }));
    });
}

fn update_hover(mut rows: Query<(&PanelBtn, &Interaction, &mut BackgroundColor)>) {
    for (btn, inter, mut bg) in &mut rows {
        if matches!(btn, PanelBtn::Place(_) | PanelBtn::Member(_)) {
            bg.set_if_neq(BackgroundColor(if *inter == Interaction::None { BG_BTN } else { BG_BTN_HOVER }));
        }
    }
}

fn handle_clicks(
    mut state: ResMut<ColonyState>,
    mut sel: ResMut<Selection>,
    mut plan: ResMut<Planning>,
    mut colonists: Query<(Entity, &mut Colonist)>,
    buttons: Query<(&Interaction, &PanelBtn), Changed<Interaction>>,
) {
    for (inter, btn) in &buttons {
        if *inter != Interaction::Pressed {
            continue;
        }
        match *btn {
            PanelBtn::Place(d) => plan.dest = d,
            PanelBtn::Member(e) => {
                if let Some(i) = plan.team.iter().position(|m| *m == e) {
                    plan.team.remove(i);
                } else if plan.team.len() < TEAM_MAX {
                    plan.team.push(e);
                }
            }
            PanelBtn::Go => match launch(&mut state, &mut colonists, plan.dest, &plan.team) {
                Ok(()) => plan.team.clear(),
                Err(reason) => state.log(reason),
            },
            PanelBtn::Close => sel.expedition_open = false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colonists::Away;

    fn click(app: &mut App, btn: PanelBtn) {
        let world = app.world_mut();
        let e = world.query::<(Entity, &PanelBtn)>().iter(world).find(|(_, b)| **b == btn).unwrap_or_else(|| panic!("{btn:?} absent")).0;
        *world.get_mut::<Interaction>(e).unwrap() = Interaction::Pressed;
        app.update();
        app.update();
    }

    #[test]
    fn the_player_picks_a_place_a_team_and_leaves() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .insert_state(AppScreen::Playing)
            .insert_resource(Selection { expedition_open: true, ..default() })
            .init_resource::<ColonyState>()
            .add_plugins(ExpeditionPanelPlugin);
        let crew: Vec<Entity> =
            ["A", "B"].into_iter().map(|n| app.world_mut().spawn(Colonist::new(n, "Test", Vec3::ZERO)).id()).collect();
        app.update();

        click(&mut app, PanelBtn::Place(Destination::Oasis));
        click(&mut app, PanelBtn::Member(crew[0]));
        click(&mut app, PanelBtn::Member(crew[1]));
        // Personne ne garderait le camp : départ refusé, rien n'est dépensé
        click(&mut app, PanelBtn::Go);
        let state = app.world().resource::<ColonyState>();
        assert!(state.expeditions.trip.is_none() && state.food == 35.0);

        click(&mut app, PanelBtn::Member(crew[1]));
        click(&mut app, PanelBtn::Go);
        let state = app.world().resource::<ColonyState>();
        assert_eq!(state.expeditions.trip.as_ref().map(|t| (t.dest, t.team.clone())), Some((Destination::Oasis, vec![crew[0]])));
        assert_eq!((state.food, state.water), (31.0, 31.0));
        assert!(matches!(app.world().get::<Colonist>(crew[0]).unwrap().away, Away::Leaving(_)));

        click(&mut app, PanelBtn::Close);
        let world = app.world_mut();
        assert_eq!(world.query::<&ExpeditionRoot>().iter(world).count(), 0);
    }
}
