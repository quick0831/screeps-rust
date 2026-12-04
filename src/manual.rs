use screeps::Color;
use screeps::Flag;
use screeps::Position;
use screeps::prelude::*;

#[derive(Debug)]
pub struct ManualControl {
    pub claim_room: Vec<Position>,
}

impl ManualControl {
    pub fn new(flags: impl Iterator<Item = Flag>) -> Self {
        let mut ctl = ManualControl {
            claim_room: Vec::new(),
        };

        for flag in flags {
            if flag.color() == Color::Cyan {
                ctl.claim_room.push(flag.pos());
            }
        }

        ctl
    }
}
