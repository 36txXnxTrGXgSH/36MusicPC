//! Manette de jeu, si une est branchée.

use gilrs::{Axis, Button, EventType, Gilrs};

pub struct Pad(Option<Gilrs>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knob {
    Lane(usize),
    /// Grattage et énergie d'une guitare.
    Strum,
    Power,
    Fire,
    Start,
    Back,
    Up,
    Down,
    Left,
    Right,
}

/// Disposition des boutons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// Une manette ordinaire : un bouton par piste.
    Direct(usize),
    /// Une guitare de jeu : cinq frettes et un médiator.
    Guitar,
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
    pub fn poll(&mut self, layout: Layout) -> Vec<(Knob, bool)> {
        let mut out = Vec::new();
        while let Some(e) = self.0.as_mut().and_then(Gilrs::next_event) {
            let (b, down) = match e.event {
                EventType::ButtonPressed(b, _) => (b, true),
                EventType::ButtonReleased(b, _) => (b, false),
                _ => continue,
            };
            out.extend(knobs(b, layout).into_iter().map(|k| (k, down)));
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

    /// Vrai si le manche droit, ou la barre de vibrato d'une guitare, est poussé.
    pub fn vibrato(&self) -> bool {
        let pad = self.0.as_ref().and_then(|g| g.gamepads().next());
        pad.is_some_and(|(_, p)| p.value(Axis::RightStickX) > 0.2)
    }
}

/// Rôles d'un bouton : une piste, et sa fonction dans les menus.
fn knobs(b: Button, layout: Layout) -> Vec<Knob> {
    use Button::{
        DPadDown, DPadLeft, DPadRight, DPadUp, East, LeftTrigger, North, RightTrigger, Select, South, West,
    };
    let row: &[Button] = match layout {
        Layout::Direct(3) => &[West, South, East],
        Layout::Direct(4) => &[DPadLeft, DPadRight, West, East],
        Layout::Direct(_) => &[DPadLeft, DPadRight, West, South, East],
        Layout::Guitar => &[South, East, North, West, LeftTrigger],
    };
    let mut out: Vec<Knob> = row.iter().position(|x| *x == b).map(Knob::Lane).into_iter().collect();
    match (layout, b) {
        (Layout::Guitar, DPadUp | DPadDown) => out.push(Knob::Strum),
        (_, Select) | (Layout::Direct(_), North | RightTrigger) => out.push(Knob::Power),
        _ => {}
    }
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
        let all: Vec<_> = all.into_iter().chain([Button::LeftTrigger]).collect();
        for layout in [Layout::Direct(3), Layout::Direct(4), Layout::Direct(5), Layout::Guitar] {
            let lanes = if let Layout::Direct(n) = layout { n } else { 5 };
            for lane in 0..lanes {
                let n = all.iter().filter(|b| knobs(**b, layout).contains(&Knob::Lane(lane))).count();
                assert_eq!(n, 1, "{layout:?}, piste {lane}");
            }
            assert!(knobs(Button::Select, layout).contains(&Knob::Power));
        }
        assert_eq!(knobs(Button::DPadUp, Layout::Guitar)[0], Knob::Strum);
    }
}
