use std::cmp::max;
use std::cmp::min;

use log::error;
use screeps::Part;
use screeps::ResourceType;
use screeps::Room;
use screeps::StructureSpawn;
use screeps::TextAlign;
use screeps::TextStyle;
use screeps::game;
use screeps::prelude::*;

use crate::creeps::*;
use crate::room::EnergyStatus;
use crate::shard::SharedData;
use crate::strategy::source::ContainerInfo;

pub struct NewCreepInfo {
    pub name: String,
    pub mem: CreepMemory,
}

pub fn process_spawning(
    d: &SharedData,
    room: &Room,
    spawns: &[StructureSpawn],
    role_count: &RoleCount,
) -> Vec<NewCreepInfo> {
    let time = game::time();

    let energy = EnergyStatus {
        available: room.energy_available(),
        capacity: room.energy_capacity_available(),
    };

    let container_energy: u32 = d
        .source_alloc
        .source_info()
        .filter_map(|s| match &s.container {
            Some(ContainerInfo::Built(container)) => container.store().get(ResourceType::Energy),
            _ => None,
        })
        .sum();

    let cold_start = role_count.harvesters == 0 || role_count.haulers == 0;

    let harvester_unit_part = [Part::Move, Part::Work, Part::Carry];
    let harvester_unit_cost: u32 = harvester_unit_part.map(Part::cost).into_iter().sum();
    let harvester_spawn_cap = (energy.capacity / harvester_unit_cost) as u8;
    let harvester_spawn_cap = if cold_start { 1 } else { harvester_spawn_cap };
    let upgrader_unit_part = [Part::Move, Part::Move, Part::Work, Part::Carry];
    let upgrader_unit_cost: u32 = upgrader_unit_part.map(Part::cost).into_iter().sum();
    let upgrader_spawn_cap = (max(300, energy.capacity - 300) / upgrader_unit_cost) as u8;
    let upgrader_spawn_cap = min(12, upgrader_spawn_cap);

    for spawn in spawns {
        let body;
        let name;
        let mem;
        let cost;

        if let Some(spawning) = spawn.spawning() {
            if let Some(name) = spawning.name().as_string() {
                show_text(room, spawn, format!("🛠️ {name}"));
            }
            continue;
        } else if container_energy > 300 && role_count.haulers < 5 {
            let unit_part = [Part::Move, Part::Carry];
            let unit_cost: u32 = unit_part.map(Part::cost).into_iter().sum();
            let spawn_cap = (max(300, energy.capacity - 300) / unit_cost) as u8;
            let spawn_cap = if cold_start { 2 } else { spawn_cap };
            let spawn_size = min(10, spawn_cap) as usize;
            cost = unit_cost * spawn_size as u32;
            body = unit_part.repeat(spawn_size);
            name = format!("Hauler{time}");
            mem = Hauler::default().into();
        } else if let Some((target, spawn_size)) =
            d.source_alloc.get_creep_spawn_info(harvester_spawn_cap)
        {
            cost = harvester_unit_cost * spawn_size as u32;
            body = harvester_unit_part.repeat(spawn_size as usize);
            name = format!("Harvester{time}");
            mem = Harvester::new(target).into();
        } else if cold_start {
            // Inhibit spawning other creeps during cold start
            break;
        } else if d.construction_alloc.get_creep_spawn_info(role_count) {
            body = vec![Part::Move, Part::Move, Part::Work, Part::Carry];
            cost = body.iter().cloned().map(Part::cost).sum();
            name = format!("Builder{time}");
            mem = Builder::default().into();
        } else if let Some((target, spawn_size)) =
            d.upgrade_manager.get_creep_spawn_info(upgrader_spawn_cap)
        {
            cost = upgrader_unit_cost * spawn_size as u32;
            body = upgrader_unit_part.repeat(spawn_size as usize);
            name = format!("Upgrader{time}");
            mem = Upgrader::new(target).into();
        } else if let Some((target, spawn_size)) = d.mineral_manager.get_creep_spawn_info() {
            let mut b = vec![Part::Work; spawn_size as usize];
            b.push(Part::Move);
            b.push(Part::Move);
            b.push(Part::Carry);
            body = b;
            cost = body.iter().cloned().map(Part::cost).sum();
            name = format!("MineralMiner{time}");
            mem = MineralMiner::new(target).into();
        } else if let Some((target, spawn_size)) = d.claim_manager.get_creep_spawn_info() {
            let unit_part = [Part::Move, Part::Claim];
            body = unit_part.repeat(spawn_size as usize);
            cost = body.iter().cloned().map(Part::cost).sum();
            name = format!("Claimer{time}");
            mem = Claimer::new(target).into();
        } else {
            break;
        }

        if energy.available >= cost {
            if let Err(err) = spawn.spawn_creep(&body, &name) {
                error!("Spawning error: {err}");
            } else {
                return vec![NewCreepInfo { name, mem }];
            }
        } else {
            show_text(room, spawn, format!("Need {}/{}", energy.available, cost));
        }

        break;
    }
    Vec::new()
}

fn show_text(room: &Room, spawn: &StructureSpawn, text: String) {
    let visual = room.visual();
    let pos = spawn.pos();
    let style = TextStyle::default().align(TextAlign::Left);
    visual.text(pos.x().u8() as f32, pos.y().u8() as f32, text, Some(style));
}
