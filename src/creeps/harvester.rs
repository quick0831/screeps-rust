use num::Rational32;
use screeps::Creep;
use screeps::ObjectId;
use screeps::ResourceType;
use screeps::Source;
use screeps::action_error_codes::BuildErrorCode;
use screeps::action_error_codes::CreepRepairErrorCode;
use screeps::action_error_codes::HarvestErrorCode;
use screeps::action_error_codes::TransferErrorCode;
use screeps::prelude::*;
use serde::{Deserialize, Serialize};

use crate::creeps::RoleTrait;
use crate::path_finder::PathFinder;
use crate::shard::SharedData;
use crate::strategy::source::ContainerInfo;
use crate::transport::TransportAllocation;
use crate::transport::TransportAllocator;

#[derive(Debug, Serialize, Deserialize)]
pub struct Harvester {
    target: ObjectId<Source>,
    #[serde(default)]
    state: HarvesterState,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum HarvesterState {
    Repair,
    Build,
    Stall,
    #[default]
    #[serde(other)]
    Harvest,
}

impl Harvester {
    pub fn new(target: ObjectId<Source>) -> Self {
        Self {
            target,
            state: HarvesterState::default(),
        }
    }
}

impl RoleTrait for Harvester {
    fn register(&mut self, creep: &Creep, d: &mut SharedData, _transport: &mut TransportAllocator) {
        d.source_alloc.register_harvester(creep, self.target);
    }

    fn run(
        &mut self,
        creep: &Creep,
        d: &mut SharedData,
        path_finder: &mut PathFinder,
        _transport: &TransportAllocation,
    ) {
        let Some((target, container)) = d.source_alloc.get_site(self.target) else {
            return;
        };

        if self.state == HarvesterState::Stall
            || self.state == HarvesterState::Harvest && creep.store().get_free_capacity(None) == 0
        {
            match &container {
                Some(ContainerInfo::Built(container)) => {
                    if Rational32::new(container.hits() as i32, container.hits_max() as i32)
                        < Rational32::new(1, 5)
                    {
                        self.state = HarvesterState::Repair;
                    } else {
                        // Deposit (because it can happen on the same tick as harvest)
                        let err = creep.transfer(container, ResourceType::Energy, None);
                        if err.is_err() {
                            // avoid dropping resource on the ground
                            self.state = HarvesterState::Stall;
                        }
                        if let Err(TransferErrorCode::NotInRange) = err {
                            path_finder.move_to(creep, container, 1);
                        }
                    }
                }
                Some(ContainerInfo::Constructing(_)) => {
                    self.state = HarvesterState::Build;
                }
                None => {}
            }
        }

        if creep.store().get(ResourceType::Energy).unwrap_or(0) == 0 {
            self.state = HarvesterState::Harvest;
        }

        match self.state {
            HarvesterState::Harvest => {
                let err = creep.harvest(&target);
                if let Err(HarvestErrorCode::NotInRange) = err {
                    path_finder.move_to(creep, &target, 1);
                }
            }
            HarvesterState::Repair => {
                let Some(ContainerInfo::Built(container)) = container else {
                    self.state = HarvesterState::Build;
                    return;
                };
                let err = creep.repair(&container);
                if let Err(CreepRepairErrorCode::NotInRange) = err {
                    path_finder.move_to(creep, &container, 3);
                }
            }
            HarvesterState::Build => {
                let Some(ContainerInfo::Constructing(site)) = container else {
                    self.state = HarvesterState::Harvest;
                    return;
                };
                let err = creep.build(&site);
                if let Err(BuildErrorCode::NotInRange) = err {
                    path_finder.move_to(creep, &site, 3);
                }
            }
            HarvesterState::Stall => {}
        }
    }
}
