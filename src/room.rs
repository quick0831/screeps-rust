use log::warn;
use screeps::Creep;
use screeps::ResourceType;
use screeps::Room;
use screeps::StructureExtension;
use screeps::StructureObject;
use screeps::StructureSpawn;
use screeps::StructureStorage;
use screeps::StructureTower;
use screeps::TextAlign;
use screeps::TextStyle;
use screeps::find;
#[allow(unused)]
use screeps::prelude::*;
use serde::Deserialize;
use serde::Serialize;
use strum::IntoDiscriminant as _;

use crate::construction_alloc::ConstructionAllocator;
use crate::container::put_containers;
use crate::creeps::*;
use crate::metric::Metric;
use crate::mineral::MineralManager;
use crate::path_finder::PathFinder;
use crate::source::ContainerInfo;
use crate::source::SourceInfo;
use crate::source::ananlyze_source;
use crate::source_alloc::SourceAllocator;
use crate::spawn::NewCreepInfo;
use crate::spawn::process_spawning;
use crate::tower;
use crate::transport::Priority;
use crate::transport::TransportAllocator;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomMemory {
    pub energy_rate: Metric,
}

pub struct SharedData {
    pub spawns: Vec<StructureSpawn>,
    pub room: Room,
    pub sources: Vec<SourceInfo>,
    pub source_alloc: SourceAllocator,
    pub construction_alloc: ConstructionAllocator,
    pub role_count: RoleCount,
    pub energy: EnergyStatus,
    pub mineral_manager: MineralManager,
}

#[derive(Debug, Default)]
pub struct RoleCount {
    pub haulers: usize,
    pub harvesters: usize,
    pub upgraders: usize,
    pub builders: usize,
    pub mineral_miner: usize,
}

#[derive(Debug, Default)]
pub struct EnergyStatus {
    pub available: u32,
    pub capacity: u32,
}

pub fn process_room(
    room: Room,
    room_memory: &mut RoomMemory,
    spawns: Vec<StructureSpawn>,
    creep_mems: &mut [(Creep, &mut CreepMemory)],
    time: u32,
) -> Vec<NewCreepInfo> {
    if spawns.is_empty() {
        return Vec::new();
    }
    let sources: Vec<_> = room
        .find(find::SOURCES, None)
        .into_iter()
        .map(|s| ananlyze_source(s, &room))
        .collect();
    let source_alloc = SourceAllocator::new(&sources);
    let construction_sites = room.find(find::MY_CONSTRUCTION_SITES, None);
    let my_structures = room.find(find::MY_STRUCTURES, None);
    let structures = room.find(find::STRUCTURES, None);
    let repairables = structures
        .iter()
        .cloned()
        .flat_map(|s| s.try_into())
        .collect();
    let construction_alloc = ConstructionAllocator::new(construction_sites, repairables);
    let role_count = RoleCount::default();
    let energy = EnergyStatus {
        available: room.energy_available(),
        capacity: room.energy_capacity_available(),
    };
    let mineral = room.find(find::MINERALS, None).pop();
    let Some(mineral) = mineral else {
        warn!("Mineral not found in room {}", room.name());
        return Vec::new();
    };
    let mineral_manager = MineralManager::new(mineral, &room);

    let mut d = SharedData {
        spawns,
        room,
        sources,
        source_alloc,
        construction_alloc,
        role_count,
        energy,
        mineral_manager,
    };

    let mut transport = TransportAllocator::new();

    put_containers(&d);

    let towers: Vec<StructureTower> = my_structures
        .iter()
        .filter_map(|s| match s {
            StructureObject::StructureTower(tower) => Some(tower.clone()),
            _ => None,
        })
        .collect();
    tower::run(&towers, &d.room, &mut transport);

    for (_, memory) in creep_mems.iter_mut() {
        match memory.discriminant() {
            CreepRole::Hauler => d.role_count.haulers += 1,
            CreepRole::Harvester => d.role_count.harvesters += 1,
            CreepRole::Upgrader => d.role_count.upgraders += 1,
            CreepRole::Builder => d.role_count.builders += 1,
            CreepRole::MineralMiner => d.role_count.mineral_miner += 1,
        }
    }

    // Register stage
    for (creep, memory) in creep_mems.iter_mut() {
        memory.register(creep, &mut d, &mut transport);
    }

    // Add source containers as exporters
    d.sources
        .iter()
        .filter_map(|s| match s.container {
            ContainerInfo::Built(id) => Some(id),
            _ => None,
        })
        .filter_map(|id| id.resolve())
        .for_each(|c| transport.register_export(c, Priority::High));

    let mineral_type = d.mineral_manager.get_mineral().mineral_type();

    let storage: Option<StructureStorage> = my_structures
        .iter()
        .cloned()
        .find_map(|s| s.try_into().ok());
    if let Some(s) = storage {
        transport.register_import(s.clone(), Priority::Passive, ResourceType::Energy);
        transport.register_import(s.clone(), Priority::Passive, mineral_type);
        transport.register_export(s, Priority::Passive);
    }

    d.spawns.iter().cloned().for_each(|s| {
        transport.register_import(s, Priority::High, ResourceType::Energy);
    });

    my_structures
        .iter()
        .cloned()
        .filter_map(|s| -> Option<StructureExtension> { s.try_into().ok() })
        .for_each(|s| {
            transport.register_import(s, Priority::High, ResourceType::Energy);
        });

    if let Some(container) = d.mineral_manager.get_container() {
        transport.register_export(container, Priority::High);
    }

    // Allocation stage
    let transport = transport.allocate();
    d.construction_alloc.allocate();

    let mut path_finder = PathFinder::new(creep_mems.iter().map(|(creep, _)| creep));

    // Execute stage
    for (creep, memory) in creep_mems {
        memory.run(creep, &mut d, room_memory, &mut path_finder, &transport);
    }

    // Path find stage
    path_finder.process_movements();

    room_memory.energy_rate.record_finish();
    let stat_energy_rate = room_memory.energy_rate.calculate_output();

    let new_creep = process_spawning(&d);

    let controller = d.room.controller().unwrap();
    let rcl = controller.level();
    let rcl_progress = controller.progress().unwrap_or(0);
    let rcl_progress_total = controller.progress_total().unwrap_or(0);
    let rcl_ratio = rcl_progress as f32 * 100. / rcl_progress_total as f32;

    let texts: [String; _] = [
        format!("Time: {time}"),
        format!("Energy: {} / {}", d.energy.available, d.energy.capacity),
        format!("RCL {rcl}: {rcl_progress} / {rcl_progress_total} ({rcl_ratio:.2}%)"),
        format!("Haulers: {}", d.role_count.haulers),
        format!("Harvesters: {}", d.role_count.harvesters),
        format!("Upgraders: {}", d.role_count.upgraders),
        format!("Builders: {}", d.role_count.builders),
        format!("MineralMiner: {}", d.role_count.mineral_miner),
        format!("Energy rate: {:.3}", stat_energy_rate),
    ];

    let style = TextStyle::default().align(TextAlign::Left);
    let visual = d.room.visual();
    for (idx, text) in texts.into_iter().enumerate() {
        visual.text(0., (idx + 1) as f32, text, Some(style.clone()));
    }

    new_creep
}
