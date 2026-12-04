use screeps::Creep;
use screeps::Position;
use screeps::action_error_codes::ClaimControllerErrorCode;
use serde::{Deserialize, Serialize};

use crate::creeps::RoleTrait;
use crate::path_finder::PathFinder;
use crate::shard::SharedData;
use crate::transport::TransportAllocation;
use crate::transport::TransportAllocator;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claimer {
    target: Position,
    #[serde(default)]
    state: State,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum State {
    #[default]
    #[serde(other)]
    Claim,
}

impl Claimer {
    pub fn new(target: Position) -> Self {
        Self {
            target,
            state: State::Claim,
        }
    }
}

impl RoleTrait for Claimer {
    fn register(&mut self, creep: &Creep, d: &mut SharedData, _transport: &mut TransportAllocator) {
        d.claim_manager.register_claimer(creep, self.target);
    }

    fn run(
        &mut self,
        creep: &Creep,
        d: &mut SharedData,
        path_finder: &mut PathFinder,
        _transport: &TransportAllocation,
    ) {
        let controller = d.claim_manager.get_site(self.target);

        if let Some(controller) = controller {
            let err = creep.claim_controller(&controller);
            if let Err(ClaimControllerErrorCode::NotInRange) = err {
                path_finder.move_to(creep, &controller, 1);
            }
        } else {
            path_finder.move_to(creep, self.target, 1);
        }
    }
}
