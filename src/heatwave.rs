//! Vagues de chaleur : annoncées à l'avance, elles assoiffent, fatiguent ceux qui restent au soleil et font boire les champs.
use bevy::prelude::*;
use rand::Rng;

use crate::state::{AppScreen, BuildingType, ColonyState, Weather};

pub struct HeatWavePlugin;

impl Plugin for HeatWavePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, pass_time.run_if(in_state(AppScreen::Playing)));
    }
}

/// Répit après l'atterrissage, puis entre deux vagues (en heures).
const FIRST_WAVE: f32 = 125.0;
const BETWEEN_WAVES: std::ops::Range<f32> = 130.0..200.0;
const DURATION: std::ops::Range<f32> = 30.0..46.0;
/// Le temps de remplir les réserves d'eau.
const WARNING_HOURS: f32 = 12.0;
pub const EXTRA_DEGREES: f32 = 12.0;
/// Au-delà, le soleil d'une vague de chaleur est dangereux ; la nuit reste supportable.
const SCORCHING: f32 = 38.0;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum HeatWave {
    /// Heures avant la prochaine, et si elle est déjà annoncée.
    Coming { hours: f32, announced: bool },
    On { hours: f32 },
}

impl Default for HeatWave {
    fn default() -> Self {
        Self::Coming { hours: FIRST_WAVE, announced: false }
    }
}

impl HeatWave {
    pub fn is_on(&self) -> bool {
        matches!(self, Self::On { .. })
    }

    /// Le soleil est-il dangereux en ce moment ?
    pub fn scorches(&self, temp_c: f32) -> bool {
        self.is_on() && temp_c > SCORCHING
    }

    /// Ce que le bandeau affiche, une fois la vague annoncée.
    pub fn label(&self) -> Option<String> {
        match self {
            Self::Coming { hours, announced: true } => Some(format!("Canicule dans {:.0}h", hours.ceil())),
            Self::On { hours } => Some(format!("CANICULE encore {:.0}h", hours.ceil())),
            _ => None,
        }
    }
}

/// Bâtiments à toit, où l'on se met à l'ombre.
pub fn gives_shade(kind: BuildingType) -> bool {
    use BuildingType::*;
    matches!(kind, Shelter | Room | Kitchen | Medbay | Workshop | Lab | Watchtower)
}

fn pass_time(time: Res<Time>, mut state: ResMut<ColonyState>) {
    if state.paused {
        return;
    }
    let passed = time.delta_secs() * state.speed / crate::state::HOUR;
    let mut rng = rand::thread_rng();
    state.heat_wave = match state.heat_wave {
        HeatWave::Coming { hours, .. } if hours <= passed => {
            state.log("CANICULE : gardez vos colons a l'ombre et arrosez les champs !");
            // Ciel dégagé tant qu'elle dure
            state.weather = Weather::Clear;
            HeatWave::On { hours: rng.gen_range(DURATION) }
        }
        HeatWave::Coming { hours, announced } => {
            let near = hours <= WARNING_HOURS;
            if near && !announced {
                state.log(format!("CANICULE dans {WARNING_HOURS:.0}h : faites des reserves d'eau !"));
            }
            HeatWave::Coming { hours: hours - passed, announced: near }
        }
        HeatWave::On { hours } if hours <= passed => {
            state.log("La vague de chaleur est passee.");
            HeatWave::Coming { hours: rng.gen_range(BETWEEN_WAVES), announced: false }
        }
        HeatWave::On { hours } => HeatWave::On { hours: hours - passed },
    };
}
