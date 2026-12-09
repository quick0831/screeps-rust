use log::warn;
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
use screeps::prelude::*;
use serde::Deserialize;
use serde::Serialize;

use crate::creeps::RoleCount;
use crate::factory;
use crate::shard::SharedData;
use crate::tower;
use crate::transport::Priority;
use crate::transport::TransportAllocator;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomMemory {}

#[derive(Debug, Default)]
pub struct EnergyStatus {
    pub available: u32,
    pub capacity: u32,
}

pub fn process_room(
    room: Room,
    _room_memory: &mut RoomMemory,
    spawns: Vec<StructureSpawn>,
    d: &mut SharedData,
    transport: &mut TransportAllocator,
) {
    let Some(controller) = room.controller() else {
        return;
    };
    if !controller.my() {
        return;
    }

    let sources: Vec<_> = room.find(find::SOURCES, None);
    d.source_alloc.register_source(sources, &room);

    let construction_sites = room.find(find::MY_CONSTRUCTION_SITES, None);
    let my_structures = room.find(find::MY_STRUCTURES, None);
    let structures = room.find(find::STRUCTURES, None);
    let repairables = structures
        .iter()
        .cloned()
        .flat_map(|s| s.try_into())
        .collect();
    d.construction_alloc
        .register(construction_sites, repairables);

    let mineral = room.find(find::MINERALS, None).pop();
    let Some(mineral) = mineral else {
        warn!("Mineral not found in room {}", room.name());
        return;
    };
    d.mineral_manager.register_mineral(mineral, &room);
    d.upgrade_manager.register_controller(controller);

    let towers: Vec<StructureTower> = my_structures
        .iter()
        .filter_map(|s| match s {
            StructureObject::StructureTower(tower) => Some(tower.clone()),
            _ => None,
        })
        .collect();
    tower::run(&towers, &room, transport);

    let storage: Option<StructureStorage> = my_structures
        .iter()
        .cloned()
        .find_map(|s| s.try_into().ok());
    if let Some(s) = &storage {
        transport.register_import(s.clone(), Priority::Passive, None);
        transport.register_export(s.clone(), Priority::Passive, None);
    }

    spawns.iter().cloned().for_each(|s| {
        transport.register_import(s, Priority::High, Some(ResourceType::Energy));
    });

    my_structures
        .iter()
        .cloned()
        .filter_map(|s| -> Option<StructureExtension> { s.try_into().ok() })
        .for_each(|s| {
            transport.register_import(s, Priority::High, Some(ResourceType::Energy));
        });

    let factory = my_structures.iter().find_map(|s| match s {
        StructureObject::StructureFactory(factory) => Some(factory),
        _ => None,
    });

    if let Some(factory) = factory
        && let Some(storage) = &storage
    {
        factory::process_factory(factory, storage, transport);
    }
}

pub fn display_visual(
    room: &Room,
    _room_memory: &mut RoomMemory,
    role_count: &RoleCount,
    time: u32,
) {
    let controller = room.controller().unwrap();
    let rcl = controller.level();
    let rcl_progress = controller.progress().unwrap_or(0);
    let rcl_progress_total = controller.progress_total().unwrap_or(0);
    let rcl_ratio = rcl_progress as f32 * 100. / rcl_progress_total as f32;

    let energy = EnergyStatus {
        available: room.energy_available(),
        capacity: room.energy_capacity_available(),
    };

    let texts: [String; _] = [
        format!("Time: {time}"),
        format!("Energy: {} / {}", energy.available, energy.capacity),
        format!("RCL {rcl}: {rcl_progress} / {rcl_progress_total} ({rcl_ratio:.2}%)"),
        format!("Haulers: {}", role_count.haulers),
        format!("Harvesters: {}", role_count.harvesters),
        format!("Upgraders: {}", role_count.upgraders),
        format!("Builders: {}", role_count.builders),
        format!("MineralMiner: {}", role_count.mineral_miner),
    ];

    let style = TextStyle::default().align(TextAlign::Left);
    let visual = room.visual();
    for (idx, text) in texts.into_iter().enumerate() {
        visual.text(0., (idx + 1) as f32, text, Some(style.clone()));
    }
}
