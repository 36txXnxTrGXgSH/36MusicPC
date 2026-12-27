//! Manette de jeu, si une est branchée.

use gilrs::{Axis, Button, EventType, Gilrs};

pub struct Pad(Option<Gilrs>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knob {
    Lane(usize),
    Fire,
    Start,
    Back,
    Up,
    Down,
    Left,
    Right,
}

impl Pad {
    pub fn open() -> Self {
        match Gilrs::new() {
            Ok(g) => Self(Some(g)),
            Err(e) => {
                tracing::info!("manette indisponible : {e}");
                Self(None)
            }
        }
    }

    /// Boutons enfoncés et relâchés depuis l'image précédente.
    pub fn poll(&mut self, lanes: usize) -> Vec<(Knob, bool)> {
        let mut out = Vec::new();
        while let Some(e) = self.0.as_mut().and_then(Gilrs::next_event) {
            let (b, down) = match e.event {
                EventType::ButtonPressed(b, _) => (b, true),
                EventType::ButtonReleased(b, _) => (b, false),
                _ => continue,
            };
            out.extend(knobs(b, lanes).into_iter().map(|k| (k, down)));
        }
        out
    }

    pub fn connected(&self) -> bool {
        self.0.as_ref().is_some_and(|g| g.gamepads().next().is_some())
    }

    /// Manche gauche, de −1 à 1 ; vers le bas : positif.
    pub fn stick(&self) -> [f32; 2] {
        let Some((_, p)) = self.0.as_ref().and_then(|g| g.gamepads().next()) else { return [0.0; 2] };
        [p.value(Axis::LeftStickX), -p.value(Axis::LeftStickY)]
    }
}

/// Rôles d'un bouton : une piste, et sa fonction dans les menus.
fn knobs(b: Button, lanes: usize) -> Vec<Knob> {
    use Button::{DPadDown, DPadLeft, DPadRight, DPadUp, East, LeftTrigger, RightTrigger, South, West};
    let row: &[Button] = match lanes {
        3 => &[West, South, East],
        4 => &[DPadLeft, DPadRight, West, East],
        _ => &[DPadLeft, DPadRight, West, South, East],
    };
    let mut out: Vec<Knob> = row.iter().position(|x| *x == b).map(Knob::Lane).into_iter().collect();
    out.extend(match b {
        South | LeftTrigger | RightTrigger => Some(Knob::Fire),
        Button::Start => Some(Knob::Start),
        East => Some(Knob::Back),
        DPadUp => Some(Knob::Up),
        DPadDown => Some(Knob::Down),
        DPadLeft => Some(Knob::Left),
        DPadRight => Some(Knob::Right),
        _ => None,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lane_has_its_own_button() {
        let all = [
            Button::West,
            Button::South,
            Button::East,
            Button::North,
            Button::DPadLeft,
            Button::DPadRight,
            Button::DPadUp,
            Button::DPadDown,
        ];
        for lanes in 3..=5 {
            for lane in 0..lanes {
                let n = all.iter().filter(|b| knobs(**b, lanes).contains(&Knob::Lane(lane))).count();
                assert_eq!(n, 1, "{lanes} pistes, piste {lane}");
            }
        }
    }
}
