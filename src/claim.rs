use log::error;
use screeps::Color;
use screeps::Creep;
use screeps::Part;
use screeps::Position;
use screeps::Room;
use screeps::RoomName;
use screeps::StructureController;
use screeps::StructureObject;
use screeps::StructureType;
use screeps::look::CONSTRUCTION_SITES;
use screeps::look::FLAGS;
use screeps::look::STRUCTURES;
use screeps::prelude::*;

use crate::Map;

#[derive(Default)]
pub struct ClaimManager {
    goals: Map<Position, GoalInfo>,
}

#[derive(Default)]
struct GoalInfo {
    size: u8,
    controller: Option<StructureController>,
    claimed: bool,
}

impl ClaimManager {
    pub fn register_command(&mut self, goals: &[Position], rooms: &Map<RoomName, Room>) {
        for goal in goals {
            let controller = rooms
                .get(&goal.room_name())
                .and_then(|room| room.controller());
            let claimed = controller.as_ref().is_some_and(|c| c.my());
            self.goals.insert(
                *goal,
                GoalInfo {
                    size: 0,
                    controller,
                    claimed,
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
        for (pos, info) in &self.goals {
            if info.size == 0 && !info.claimed {
                return Some((*pos, 5));
            }
        }
        None
    }

    pub fn process_new_room(&self) {
        for (pos, info) in &self.goals {
            if !info.claimed {
                continue;
            }
            if let Ok(s) = pos.look_for(CONSTRUCTION_SITES)
                && !s.is_empty()
            {
                continue;
            }
            if let Ok(s) = pos.look_for(STRUCTURES)
                && s.iter()
                    .find(|s| matches!(s, StructureObject::StructureSpawn(_)))
                    .is_some()
            {
                if let Ok(flags) = pos.look_for(FLAGS) {
                    flags
                        .into_iter()
                        .filter(|f| f.color() == Color::Cyan)
                        .for_each(|f| {
                            f.remove();
                        });
                }
                continue;
            }
            let err = pos.create_construction_site(StructureType::Spawn, None);
            if let Err(err) = err {
                error!("Failed to create spawn: {err}");
            }
        }
    }
}
