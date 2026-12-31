//! Fenêtre « Recherche » : espèces découvertes à gauche, projets à droite.
use bevy::prelude::*;
use bevy::ui::FocusPolicy;

use crate::buildings::Building;
use crate::hud::CrewUi;
use crate::research::{Project, Research, Species, Topic};
use crate::state::{AppScreen, BuildingType, ColonyState, Selection};
use crate::ui::{BG_BTN, BG_BTN_HOVER, BORDER_AMBER, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED};

pub struct ResearchPanelPlugin;

impl Plugin for ResearchPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            ((handle_clicks, update_rows).chain().run_if(in_state(AppScreen::Playing)), sync_panel).chain(),
        );
    }
}

/// Tout ce qui change la composition de la fenêtre : elle est refaite quand l'un de ces éléments change.
#[derive(PartialEq, Clone)]
struct Content {
    lab: bool,
    species: Vec<(Species, bool)>,
    projects: Vec<(Project, bool, bool)>,
}

#[derive(Component)]
struct ResearchRoot(Content);
#[derive(Component)]
struct TopicBtn(Topic);
#[derive(Component)]
struct TopicState(Topic);
#[derive(Component)]
struct CloseBtn;

const COLUMN: f32 = 370.0;

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: size, ..default() }, TextColor(color))
}

fn sync_panel(
    mut commands: Commands,
    screen: Res<State<AppScreen>>,
    sel: Res<Selection>,
    state: Res<ColonyState>,
    buildings: Query<&Building>,
    existing: Query<(Entity, &ResearchRoot)>,
) {
    let open = sel.research_open && *screen.get() == AppScreen::Playing;
    if !open && existing.is_empty() {
        return;
    }
    let r = &state.research;
    let content = Content {
        lab: buildings.iter().any(|b| b.kind == BuildingType::Lab && b.efficiency() > 0.0),
        species: Species::ALL.into_iter().filter(|s| r.has_sample(*s) || r.knows(*s)).map(|s| (s, r.knows(s))).collect(),
        projects: Project::ALL.into_iter().map(|p| (p, r.has(p), r.is_paid(p))).collect(),
    };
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
            ResearchRoot(content.clone()),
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
                    row.spawn(text("RECHERCHE", 15.0, TEXT_GOLD));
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
            if content.lab {
                p.spawn(text("Cliquez sur un sujet pour l'etudier. Sans choix, l'equipe prend le premier echantillon.", 11.5, TEXT_MUTED));
            } else {
                p.spawn(text("Il faut un Bureau de recherche (menu Production) pour etudier.", 12.0, Color::srgb(1.0, 0.56, 0.46)));
            }
            p.spawn(Node { column_gap: Val::Px(14.0), align_items: AlignItems::FlexStart, ..default() }).with_children(|cols| {
                let column = Node { width: Val::Px(COLUMN), flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() };
                cols.spawn(column.clone()).with_children(|c| {
                    let known = content.species.iter().filter(|s| s.1).count();
                    c.spawn(text(format!("Especes identifiees : {known} / {}", Species::ALL.len()), 13.0, TEXT_MAIN));
                    for &(s, known) in &content.species {
                        let (name, detail) = if known {
                            (s.real_name(), s.finding())
                        } else {
                            (s.provisional_name(), "Echantillon a etudier")
                        };
                        topic_row(c, Topic::Species(s), known, name, detail);
                    }
                    if content.species.len() < Species::ALL.len() {
                        c.spawn(text("Cueillez une plante, apprivoisez ou chassez un\nanimal, abattez une creature pour trouver d'autres especes.", 11.0, TEXT_MUTED));
                    }
                });
                cols.spawn(column).with_children(|c| {
                    c.spawn(text("Projets (payes en Science)", 13.0, TEXT_MAIN));
                    for &(project, done, _) in &content.projects {
                        topic_row(c, Topic::Project(project), done, project.name(), project.effect());
                    }
                    c.spawn(text("La Science vient des especes identifiees (+12)\net du Collecteur.", 11.0, TEXT_MUTED));
                });
            });
        });
}

fn topic_row(parent: &mut ChildBuilder, topic: Topic, done: bool, name: &str, detail: &str) {
    let mut row = parent.spawn((
        Node {
            padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(if done { Color::srgb(0.11, 0.15, 0.10) } else { BG_BTN }),
        BorderColor(Color::NONE),
        BorderRadius::all(Val::Px(5.0)),
    ));
    if !done {
        row.insert((Button, TopicBtn(topic)));
    }
    row.with_children(|r| {
        r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|n| {
            n.spawn(text(name, 12.5, if done { TEXT_GOLD } else { Color::WHITE }));
            n.spawn(text(detail, 10.5, TEXT_MUTED));
        });
        r.spawn((TopicState(topic), text("", 11.5, TEXT_MAIN)));
    });
}

fn state_label(r: &Research, topic: Topic) -> String {
    if r.is_done(topic) {
        return "Acquis".into();
    }
    let percent = r.ratio(topic) * 100.0;
    if r.topic() == Some(topic) {
        return format!("En cours {percent:.0}%");
    }
    match topic {
        Topic::Project(p) if !r.is_paid(p) => format!("{:.0} Science", p.cost()),
        _ if percent > 0.0 => format!("Reprendre {percent:.0}%"),
        _ => "Etudier".into(),
    }
}

fn update_rows(
    state: Res<ColonyState>,
    mut rows: Query<(&TopicBtn, &Interaction, &mut BackgroundColor, &mut BorderColor)>,
    mut texts: Query<(&TopicState, &mut Text)>,
) {
    let r = &state.research;
    for (btn, inter, mut bg, mut border) in &mut rows {
        let affordable = !matches!(btn.0, Topic::Project(p) if !r.is_paid(p) && state.science < p.cost());
        bg.set_if_neq(BackgroundColor(if !affordable {
            Color::srgb(0.14, 0.11, 0.10)
        } else if *inter != Interaction::None {
            BG_BTN_HOVER
        } else {
            BG_BTN
        }));
        border.set_if_neq(BorderColor(if r.topic() == Some(btn.0) { TEXT_GOLD } else { Color::NONE }));
    }
    for (label, mut t) in &mut texts {
        let value = state_label(r, label.0);
        if t.0 != value {
            t.0 = value;
        }
    }
}

fn handle_clicks(
    mut state: ResMut<ColonyState>,
    mut sel: ResMut<Selection>,
    rows: Query<(&Interaction, &TopicBtn), Changed<Interaction>>,
    close: Query<&Interaction, (Changed<Interaction>, With<CloseBtn>)>,
) {
    for (inter, btn) in &rows {
        if *inter == Interaction::Pressed {
            let state = &mut *state;
            if !state.research.choose(btn.0, &mut state.science) {
                state.log("Pas assez de Science pour ce projet.");
            }
        }
    }
    if close.iter().any(|i| *i == Interaction::Pressed) {
        sel.research_open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(app: &mut App, topic: Topic) {
        let world = app.world_mut();
        let e = world.query::<(Entity, &TopicBtn)>().iter(world).find(|(_, b)| b.0 == topic).expect("ligne absente").0;
        *world.get_mut::<Interaction>(e).unwrap() = Interaction::Pressed;
        app.update();
        app.update();
    }

    #[test]
    fn the_player_picks_a_sample_or_buys_a_project() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .insert_state(AppScreen::Playing)
            .insert_resource(Selection { research_open: true, ..default() })
            .init_resource::<ColonyState>()
            .add_plugins(ResearchPanelPlugin);
        app.world_mut().resource_mut::<ColonyState>().research.add_sample(Species::Lily);
        app.world_mut().resource_mut::<ColonyState>().research.add_sample(Species::Ember);
        app.update();

        click(&mut app, Topic::Species(Species::Ember));
        assert_eq!(app.world().resource::<ColonyState>().research.topic(), Some(Topic::Species(Species::Ember)));
        // Sans Science, le projet est refusé
        let project = Topic::Project(Project::Irrigation);
        click(&mut app, project);
        assert_eq!(app.world().resource::<ColonyState>().research.topic(), Some(Topic::Species(Species::Ember)));
        app.world_mut().resource_mut::<ColonyState>().science = 40.0;
        click(&mut app, project);
        let state = app.world().resource::<ColonyState>();
        assert_eq!((state.research.topic(), state.science), (Some(project), 15.0));

        app.world_mut().resource_mut::<Selection>().research_open = false;
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query::<&ResearchRoot>().iter(world).count(), 0);
    }
}
