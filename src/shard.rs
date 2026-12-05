use screeps::Creep;
use screeps::Room;
use screeps::RoomName;
use screeps::StructureSpawn;
use screeps::game;
use screeps::prelude::*;
use serde::Deserialize;
use serde::Serialize;
use strum::IntoDiscriminant as _;

use crate::Map;
use crate::creeps::*;
use crate::manual::ManualControl;
use crate::path_finder::PathFinder;
use crate::room;
use crate::room::RoomMemory;
use crate::spawn::NewCreepInfo;
use crate::spawn::process_spawning;
use crate::strategy::claim::ClaimManager;
use crate::strategy::construction::ConstructionAllocator;
use crate::strategy::mineral::MineralManager;
use crate::strategy::source::SourceAllocator;
use crate::strategy::upgrade::UpgradeManager;
use crate::transport::TransportAllocator;

#[derive(Default, Serialize, Deserialize)]
pub struct ShardMemory {
    room: Map<RoomName, RoomMemory>,
    creeps: Map<String, CreepMemory>,
}

#[derive(Default)]
pub struct SharedData {
    pub construction_alloc: ConstructionAllocator,
    pub source_alloc: SourceAllocator,
    pub mineral_manager: MineralManager,
    pub claim_manager: ClaimManager,
    pub upgrade_manager: UpgradeManager,
}

impl ShardMemory {
    pub fn process(&mut self) {
        let time = game::time();
        let spawns: Vec<StructureSpawn> = game::spawns().values().collect();

        let creep_refs: Map<String, Creep> = game::creeps().entries().collect();
        self.creeps.retain(|name, _| creep_refs.contains_key(name));
        let mut creep_mems: Vec<(Creep, &mut CreepMemory)> = self
            .creeps
            .iter_mut()
            .filter_map(|(name, mem)| {
                let creep = creep_refs.get(name)?.clone();
                Some((creep, mem))
            })
            .collect();

        let rooms: Map<RoomName, Room> = game::rooms().entries().collect();
        let manual_control = ManualControl::new(game::flags().values());

        let mut role_count = RoleCount::default();
        let mut transport = TransportAllocator::new();
        let mut d = SharedData::default();

        d.claim_manager
            .register_command(&manual_control.claim_room, &rooms);
        d.claim_manager.process_new_room();

        for (_, memory) in creep_mems.iter() {
            match memory.discriminant() {
                CreepRole::Hauler => role_count.haulers += 1,
                CreepRole::Harvester => role_count.harvesters += 1,
                CreepRole::Upgrader => role_count.upgraders += 1,
                CreepRole::Builder => role_count.builders += 1,
                CreepRole::MineralMiner => role_count.mineral_miner += 1,
                CreepRole::Claimer => role_count.claimer += 1,
            }
        }

        for room in rooms.values() {
            let room_memory: &mut RoomMemory = self.room.entry(room.name()).or_default();

            let spawns = spawns
                .iter()
                .filter(|&s| s.room().is_some_and(|r| r == *room))
                .cloned()
                .collect();

            room::display_visual(room, room_memory, &role_count, time);
            room::process_room(room.clone(), room_memory, spawns, &mut d, &mut transport);
        }

        d.source_alloc.put_containers();
        d.source_alloc.export_containers(&mut transport);
        d.mineral_manager.export_containers(&mut transport);

        // Register stage
        for (creep, memory) in creep_mems.iter_mut() {
            memory.register(creep, &mut d, &mut transport);
        }

        // Allocation stage
        let transport = transport.allocate();
        d.construction_alloc.allocate();

        let mut path_finder = PathFinder::new(creep_mems.iter().map(|(creep, _)| creep));

        // Execute stage
        for (creep, memory) in creep_mems {
            memory.run(&creep, &mut d, &mut path_finder, &transport);
        }

        // Path find stage
        path_finder.process_movements();

        let mut all_new_creeps = Vec::new();
        for room in rooms.values() {
            let spawns: Vec<StructureSpawn> = spawns
                .iter()
                .filter(|&s| s.room().is_some_and(|r| r == *room))
                .cloned()
                .collect();
            all_new_creeps.append(&mut process_spawning(&d, room, &spawns, &role_count));
        }
        for NewCreepInfo { name, mem } in all_new_creeps {
            self.creeps.insert(name, mem);
        }
    }
}
