use std::cmp::min;

use log::warn;
use screeps::ConstructionSite;
use screeps::Creep;
use screeps::ObjectId;
use screeps::Part;
use screeps::Room;
use screeps::RoomTerrain;
use screeps::RoomXY;
use screeps::Source;
use screeps::StructureContainer;
use screeps::StructureObject;
use screeps::StructureType;
use screeps::Terrain;
use screeps::look::LookResult;
use screeps::look::PositionedLookResult;
use screeps::prelude::*;

use crate::transport::Priority;
use crate::transport::TransportAllocator;
use crate::utils::CreepSizePlanner;

#[derive(Debug)]
pub struct SourceInfo {
    pub source: Source,
    pub id: ObjectId<Source>,
    pub container: Option<ContainerInfo>,
    room: Room,
    nearby_area: Vec<PositionedLookResult>,
    site: u8,
    alloced_sizes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub enum ContainerInfo {
    Built(ObjectId<StructureContainer>),
    Constructing(ObjectId<ConstructionSite>),
}

#[derive(Debug, Default)]
pub struct SourceAllocator {
    sources: Vec<SourceInfo>,
}

// required work part per source
// 0.5 is a rough estimate of deposit time loss
// ceil(3000 / 300 / 2 + 0.5) = 6
const SLOTS_PER_SOURCE: u8 = 6;

impl SourceAllocator {
    pub fn register_source(&mut self, sources: Vec<Source>, room: &Room) {
        for source in sources {
            self.sources.push(ananlyze_source(source, room));
        }
    }

    pub fn put_containers(&self) {
        self.sources.iter().for_each(put_containers);
    }

    pub fn source_info(&self) -> &[SourceInfo] {
        &self.sources
    }

    pub fn register_harvester(&mut self, creep: &Creep, target: ObjectId<Source>) {
        let size = creep
            .body()
            .into_iter()
            .filter(|p| p.part() == Part::Work)
            .count() as u8;

        if let Some(e) = self.sources.iter_mut().find(|s| s.id == target) {
            e.alloced_sizes.push(size);
        }
    }

    pub fn get_creep_spawn_info(&self, spawn_cap: u8) -> Option<(ObjectId<Source>, u8)> {
        let spawn_target = self
            .sources
            .iter()
            .filter(|s| (s.alloced_sizes.len() as u8) < s.site)
            .min_by_key(|s| s.alloced_sizes.len())?;

        let mut spawn_total = SLOTS_PER_SOURCE;

        let mut spawn_plan = Vec::new();
        while spawn_total > 0 {
            let size = min(spawn_total, spawn_cap);
            spawn_total -= size;
            spawn_plan.push(size);
        }

        let plan = CreepSizePlanner {
            current_sizes: &spawn_target.alloced_sizes,
            target_plan: &spawn_plan,
            max_creep_count: spawn_target.site,
        };

        let spawn_size = plan.solve()?;

        Some((spawn_target.id, spawn_size))
    }

    pub fn export_containers(&self, transport: &mut TransportAllocator) {
        self.sources
            .iter()
            .filter_map(|s| match s.container {
                Some(ContainerInfo::Built(id)) => Some(id),
                _ => None,
            })
            .filter_map(|id| id.resolve())
            .for_each(|c| transport.register_export(c, Priority::High));
    }
}

pub fn ananlyze_source(source: Source, room: &Room) -> SourceInfo {
    let pos = source.pos().xy();
    let x = pos.x.u8();
    let y = pos.y.u8();

    let nearby_area: Vec<_> = room.look_at_area(y - 1, x - 1, y + 1, x + 1);

    let container = nearby_area.iter().find_map(|p| match &p.look_result {
        LookResult::Structure(s) => {
            if let StructureObject::StructureContainer(c) = StructureObject::from(s.clone()) {
                Some(ContainerInfo::Built(c.id()))
            } else {
                None
            }
        }
        LookResult::ConstructionSite(s) if s.structure_type() == StructureType::Container => {
            s.try_id().map(ContainerInfo::Constructing)
        }
        _ => None,
    });

    let mut site = 0;
    if let Some(room_terrain) = RoomTerrain::new(room.name()) {
        for x in (x - 1)..=(x + 1) {
            for y in (y - 1)..=(y + 1) {
                match room_terrain.get(x, y) {
                    Terrain::Wall => {}
                    _ => {
                        site += 1;
                    }
                }
            }
        }
    }

    let id = source.id();
    let room = room.clone();

    SourceInfo {
        source,
        id,
        container,
        room,
        nearby_area,
        site,
        alloced_sizes: Vec::new(),
    }
}

pub fn put_containers(source: &SourceInfo) {
    if source.container.is_some() {
        return;
    }

    // Find a place to put container
    let area: Vec<_> = source
        .nearby_area
        .iter()
        .filter(|p| {
            matches!(
                p.look_result,
                LookResult::Terrain(Terrain::Plain | Terrain::Swamp)
            )
        })
        .map(|p| RoomXY::checked_new(p.x, p.y).expect("Result out of bound"))
        .collect();

    let new_container_pos = area
        .iter()
        .max_by_key(|a| area.iter().filter(|b| a.is_near_to(**b)).count())
        .copied();

    let Some(pos) = new_container_pos else {
        return;
    };

    if let Err(err) =
        source
            .room
            .create_construction_site(pos.x.u8(), pos.y.u8(), StructureType::Container, None)
    {
        warn!("Failed to place construction site for container ({pos}): {err}");
    }
}
