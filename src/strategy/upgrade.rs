use std::cmp::min;

use screeps::CONTROLLER_MAX_UPGRADE_PER_TICK;
use screeps::Creep;
use screeps::HasPosition;
use screeps::Part;
use screeps::RoomName;
use screeps::StructureController;

use crate::Map;
use crate::utils::CreepSizePlanner;

#[derive(Default)]
pub struct UpgradeManager {
    sites: Map<RoomName, SiteInfo>,
}

struct SiteInfo {
    size: Vec<u8>,
    controller: StructureController,
}

impl UpgradeManager {
    pub fn register_controller(&mut self, controller: StructureController) {
        let room_name = controller.pos().room_name();
        self.sites.insert(
            room_name,
            SiteInfo {
                size: Vec::new(),
                controller,
            },
        );
    }

    pub fn register_upgrader(&mut self, creep: &Creep, target: RoomName) {
        let size = creep
            .body()
            .into_iter()
            .filter(|p| p.part() == Part::Work)
            .count() as u8;
        if let Some(e) = self.sites.get_mut(&target) {
            e.size.push(size);
        }
    }

    pub fn get_site(&self, target: RoomName) -> Option<StructureController> {
        self.sites.get(&target).map(|info| info.controller.clone())
    }

    pub fn get_creep_spawn_info(&self) -> Option<(RoomName, u8)> {
        let max_creep_count = 5;
        for (room_name, info) in &self.sites {
            if (info.size.len() as u8) >= max_creep_count {
                continue;
            }

            let mut spawn_total = if info.controller.level() == 8 {
                CONTROLLER_MAX_UPGRADE_PER_TICK as u8
            } else {
                30
            };

            if info.size.iter().sum::<u8>() >= spawn_total {
                continue;
            }

            let spawn_cap = 12;

            let mut spawn_plan = Vec::new();
            while spawn_total > 0 {
                let size = min(spawn_total, spawn_cap);
                spawn_total -= size;
                spawn_plan.push(size);
            }

            let plan = CreepSizePlanner {
                current_sizes: &info.size,
                target_plan: &spawn_plan,
                max_creep_count,
            };

            if let Some(spawn_size) = plan.solve() {
                let spawn_size = min(spawn_size, spawn_cap);
                return Some((*room_name, spawn_size));
            }
        }
        None
    }
}
