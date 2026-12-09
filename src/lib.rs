use std::sync::Once;

use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use screeps::game;
use wasm_bindgen::prelude::*;

use log::warn;

use crate::memory::MemoryRoot;
use crate::shard::ShardMemory;

mod creeps;
mod factory;
mod logging;
mod manual;
mod memory;
mod metric;
mod path_finder;
mod room;
mod shard;
mod spawn;
mod strategy;
mod tower;
mod transport;
mod utils;

type Map<K, V> = FxHashMap<K, V>;
type Set<T> = FxHashSet<T>;

#[wasm_bindgen(js_name = loop)]
pub fn game_loop() {
    static INIT: Once = Once::new();
    INIT.call_once(init);
    tick();
}

fn init() {
    // show all output of Info level, adjust as needed
    logging::setup_logging(logging::Info);
}

fn tick() {
    let mut memory: MemoryRoot<ShardMemory> = MemoryRoot::get();
    let shard = memory.as_mut();
    shard.process();
    memory.store();

    let cpu_limit = game::cpu::limit();
    let cpu_usage = game::cpu::get_used();

    if cpu_usage.floor() as u32 > cpu_limit {
        warn!("Detect CPU spike: {cpu_usage:.2}/{cpu_limit}");
    }

    #[cfg(feature = "mmo")]
    if game::cpu::bucket() >= screeps::PIXEL_CPU_COST as i32 {
        match game::cpu::generate_pixel() {
            Ok(()) => log::info!("Generated pixel!"),
            Err(err) => log::warn!("Generate pixel failed: {err}"),
        }
    }
}
