use screeps::Creep;
use screeps::ResourceType;
use screeps::RoomName;
use screeps::action_error_codes::UpgradeControllerErrorCode;
use screeps::action_error_codes::WithdrawErrorCode;
use screeps::prelude::*;
use serde::{Deserialize, Serialize};

use crate::creeps::RoleTrait;
use crate::path_finder::PathFinder;
use crate::shard::SharedData;
use crate::transport::ImportTaskHandle;
use crate::transport::TransportAllocation;
use crate::transport::TransportAllocator;
use crate::transport::TransportTask;

#[derive(Debug, Serialize, Deserialize)]
pub struct Upgrader {
    upgrading: bool,
    target: RoomName,
    task: Option<TransportTask>,
    #[serde(skip)]
    task_handle: Option<ImportTaskHandle>,
}

impl Upgrader {
    pub fn new(target: RoomName) -> Self {
        Self {
            upgrading: false,
            target,
            task: None,
            task_handle: None,
        }
    }
}

impl RoleTrait for Upgrader {
    fn register(&mut self, creep: &Creep, d: &mut SharedData, transport: &mut TransportAllocator) {
        d.upgrade_manager.register_upgrader(creep, self.target);
        if creep.store().get(ResourceType::Energy).unwrap_or(0) == 0 {
            self.upgrading = false;
        }
        if !self.upgrading && creep.store().get_free_capacity(None) == 0 {
            self.upgrading = true;
            self.task = None;
        }
        if !self.upgrading {
            self.task_handle =
                Some(transport.register_creep_import(creep, self.task, ResourceType::Energy));
        }
    }

    fn run(
        &mut self,
        creep: &Creep,
        d: &mut SharedData,
        path_finder: &mut PathFinder,
        transport: &TransportAllocation,
    ) {
        if let Some(handle) = &self.task_handle {
            self.task = handle.resolve(transport);
        }

        if self.upgrading {
            if let Some(controller) = d.upgrade_manager.get_site(self.target)
                && let Err(UpgradeControllerErrorCode::NotInRange) =
                    creep.upgrade_controller(&controller)
            {
                path_finder.move_to(creep, &controller, 3);
            }
        } else if let Some(TransportTask::Pickup { id, res: _ }) = self.task {
            if let Some(target) = id.resolve() {
                let err = creep.withdraw(&target, ResourceType::Energy, None);
                if let Err(WithdrawErrorCode::NotInRange) = err {
                    path_finder.move_to(creep, target.pos(), 1);
                } else {
                    self.task = None;
                }
            } else {
                // target failed to resolve, give up task
                self.task = None;
            }
        } else {
            // No task available, enter idle state
            self.task = None;
        }

        if !self.upgrading && self.task.is_none() {
            path_finder.idle(creep);
        }
    }
}
