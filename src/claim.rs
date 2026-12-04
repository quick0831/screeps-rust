use screeps::Creep;
use screeps::Part;
use screeps::Position;
use screeps::Room;
use screeps::RoomName;
use screeps::StructureController;

use crate::Map;

#[derive(Default)]
pub struct ClaimManager {
    goals: Map<Position, GoalInfo>,
}

#[derive(Default)]
struct GoalInfo {
    size: u8,
    controller: Option<StructureController>,
}

impl ClaimManager {
    pub fn register_command(&mut self, goals: &[Position], rooms: &Map<RoomName, Room>) {
        for goal in goals {
            let controller = rooms
                .get(&goal.room_name())
                .and_then(|room| room.controller());
            self.goals.insert(
                *goal,
                GoalInfo {
                    size: 0,
                    controller,
                },
            );
        }
    }

    pub fn register_claimer(&mut self, creep: &Creep, target: Position) {
        let size = creep
            .body()
            .into_iter()
            .filter(|p| p.part() == Part::Claim)
            .count() as u8;
        if let Some(e) = self.goals.get_mut(&target) {
            e.size += size;
        }
    }

    pub fn get_site(&self, target: Position) -> Option<StructureController> {
        self.goals
            .get(&target)
            .and_then(|info| info.controller.clone())
    }

    pub fn get_creep_spawn_info(&self) -> Option<(Position, u8)> {
        for (pos, info) in self.goals.iter() {
            let not_claimed = info.controller.as_ref().is_none_or(|c| c.level() == 0);
            if info.size == 0 && not_claimed {
                return Some((*pos, 5));
            }
        }
        None
    }
}
