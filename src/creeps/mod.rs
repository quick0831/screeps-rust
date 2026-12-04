use enum_dispatch::enum_dispatch;
use screeps::Creep;
use serde::{Deserialize, Serialize};
use strum::EnumDiscriminants;

use crate::path_finder::PathFinder;
use crate::shard::SharedData;
use crate::transport::TransportAllocation;
use crate::transport::TransportAllocator;

mod builder;
mod claimer;
mod harvester;
mod hauler;
mod mineral_miner;
mod upgrader;

pub use builder::Builder;
pub use claimer::Claimer;
pub use harvester::Harvester;
pub use hauler::Hauler;
pub use mineral_miner::MineralMiner;
pub use upgrader::Upgrader;

#[enum_dispatch]
pub trait RoleTrait {
    fn register(&mut self, creep: &Creep, d: &mut SharedData, transport: &mut TransportAllocator);
    fn run(
        &mut self,
        creep: &Creep,
        d: &mut SharedData,
        path_finder: &mut PathFinder,
        transport: &TransportAllocation,
    );
}

#[enum_dispatch(RoleTrait)]
#[derive(Debug, Serialize, Deserialize, EnumDiscriminants)]
#[serde(rename_all = "snake_case", tag = "role")]
#[strum_discriminants(name(CreepRole))]
#[strum_discriminants(derive(strum::Display))]
pub enum CreepMemory {
    Hauler,
    Harvester,
    Upgrader,
    Builder,
    MineralMiner,
    Claimer,
}

#[derive(Debug, Default)]
pub struct RoleCount {
    pub haulers: usize,
    pub harvesters: usize,
    pub upgraders: usize,
    pub builders: usize,
    pub mineral_miner: usize,
    pub claimer: usize,
}
