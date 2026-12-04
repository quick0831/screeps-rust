use screeps::Creep;
use screeps::Mineral;
use screeps::ObjectId;
use screeps::action_error_codes::HarvestErrorCode;
use screeps::action_error_codes::TransferErrorCode;
use screeps::prelude::*;
use serde::{Deserialize, Serialize};

use crate::creeps::RoleTrait;
use crate::path_finder::PathFinder;
use crate::shard::SharedData;
use crate::transport::TransportAllocation;
use crate::transport::TransportAllocator;

#[derive(Debug, Serialize, Deserialize)]
pub struct MineralMiner {
    target: ObjectId<Mineral>,
    #[serde(default)]
    state: State,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Stall,
    #[default]
    #[serde(other)]
    Harvest,
}

impl MineralMiner {
    pub fn new(target: ObjectId<Mineral>) -> Self {
        Self {
            target,
            state: State::default(),
        }
    }
}

impl RoleTrait for MineralMiner {
    fn register(&mut self, creep: &Creep, d: &mut SharedData, _transport: &mut TransportAllocator) {
        d.mineral_manager.register_miner(creep, self.target);
    }

    fn run(
        &mut self,
        creep: &Creep,
        d: &mut SharedData,
        path_finder: &mut PathFinder,
        _transport: &TransportAllocation,
    ) {
        let Some(mineral) = self.target.resolve() else {
            return;
        };
        let Some(container) = d.mineral_manager.get_container(self.target) else {
            return;
        };

        if self.state == State::Stall
            || self.state == State::Harvest && creep.store().get_free_capacity(None) == 0
        {
            // Deposit (because it can happen on the same tick as harvest)
            let resource_type = mineral.mineral_type();
            let err = creep.transfer(&container, resource_type, None);
            if err.is_err() {
                // avoid dropping resource on the ground
                self.state = State::Stall;
            }
            if let Err(TransferErrorCode::NotInRange) = err {
                path_finder.move_to(creep, &container, 1);
            }
        }

        if creep.store().get_used_capacity(None) == 0 {
            self.state = State::Harvest;
        }

        match self.state {
            State::Harvest => {
                let err = creep.harvest(&mineral);
                if let Err(HarvestErrorCode::NotInRange) = err {
                    path_finder.move_to(creep, &mineral, 1);
                }
            }
            State::Stall => {}
        }
    }
}
