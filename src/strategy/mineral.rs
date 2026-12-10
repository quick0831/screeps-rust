use log::error;
use screeps::Creep;
use screeps::HasId;
use screeps::HasPosition;
use screeps::Mineral;
use screeps::ObjectId;
use screeps::Part;
use screeps::Room;
use screeps::RoomXY;
use screeps::StructureContainer;
use screeps::StructureObject;
use screeps::StructureType;
use screeps::Terrain;
use screeps::look::LookResult;

use crate::Map;
use crate::transport::Priority;
use crate::transport::TransportAllocator;

const MIN_OPERATING_RCL: u8 = 6;

#[derive(Default)]
pub struct MineralManager {
    sites: Map<ObjectId<Mineral>, SiteInfo>,
}

struct SiteInfo {
    size: u8,
    mineral: Mineral,
    container: Option<ContainerInfo>,
    extractor_ready: bool,
}

#[derive(Debug, Clone)]
enum ContainerInfo {
    Built(StructureContainer),
    Constructing,
}

#[derive(Debug, Clone)]
enum ExtractorInfo {
    Built,
    Constructing,
}

impl MineralManager {
    pub fn register_mineral(&mut self, mineral: Mineral, room: &Room) {
        let rcl = room.controller().unwrap().level();

        // Disable for this room
        if rcl < MIN_OPERATING_RCL {
            return;
        }

        let (x, y) = mineral.pos().coords();
        let nearby_area: Vec<_> = room.look_at_area(y - 1, x - 1, y + 1, x + 1);
        let mut container = None;
        let mut extractor = None;
        let mut area = Vec::new();
        for p in nearby_area {
            match p.look_result {
                LookResult::Structure(s) => match s.into() {
                    StructureObject::StructureContainer(c) => {
                        container = Some(ContainerInfo::Built(c));
                    }
                    StructureObject::StructureExtractor(_) => {
                        extractor = Some(ExtractorInfo::Built);
                    }
                    _ => {}
                },
                LookResult::ConstructionSite(s) => match s.structure_type() {
                    StructureType::Container => {
                        container = Some(ContainerInfo::Constructing);
                    }
                    StructureType::Extractor => {
                        extractor = Some(ExtractorInfo::Constructing);
                    }
                    _ => {}
                },
                LookResult::Terrain(Terrain::Plain | Terrain::Swamp) => {
                    area.push(RoomXY::checked_new(p.x, p.y).expect("coordinate not in range"));
                }
                _ => {}
            }
        }

        if container.is_none() {
            let new_container_pos = area
                .iter()
                .max_by_key(|a| area.iter().filter(|b| a.is_near_to(**b)).count())
                .copied();
            if let Some(p) = new_container_pos
                && let Err(err) = room.create_construction_site(
                    p.x.u8(),
                    p.y.u8(),
                    StructureType::Container,
                    None,
                )
            {
                error!("Failed to place construction site for container: {err}");
            }
        }

        if extractor.is_none()
            && let Err(err) = room.create_construction_site(x, y, StructureType::Extractor, None)
        {
            error!("Failed to place construction site for extractor: {err}");
        }

        let id = mineral.id();
        let extractor_ready = container.is_some() && extractor.is_some();

        self.sites.insert(
            id,
            SiteInfo {
                size: 0,
                mineral,
                container,
                extractor_ready,
            },
        );
    }

    pub fn register_miner(&mut self, creep: &Creep, target: ObjectId<Mineral>) {
        let size = creep
            .body()
            .into_iter()
            .filter(|p| p.part() == Part::Work)
            .count() as u8;
        if let Some(e) = self.sites.get_mut(&target) {
            e.size += size;
        }
    }

    pub fn get_site(&self, target: ObjectId<Mineral>) -> Option<(Mineral, StructureContainer)> {
        self.sites
            .get(&target)
            .and_then(|info| match &info.container {
                Some(ContainerInfo::Built(c)) => Some((info.mineral.clone(), c.clone())),
                _ => None,
            })
    }

    pub fn get_creep_spawn_info(&self) -> Option<(ObjectId<Mineral>, u8)> {
        for (id, info) in self.sites.iter() {
            let mineral_ready = info.mineral.ticks_to_regeneration().is_none_or(|t| t < 20);
            if info.size == 0 && info.extractor_ready && mineral_ready {
                return Some((*id, 5));
            }
        }
        None
    }

    pub fn export_containers(&self, transport: &mut TransportAllocator) {
        self.sites
            .values()
            .filter_map(|s| match &s.container {
                Some(ContainerInfo::Built(container)) => Some(container.clone()),
                _ => None,
            })
            .for_each(|c| {
                let amount = c.store().get_used_capacity(None);
                let priority = match amount {
                    0..500 => Priority::Passive,
                    500..900 => Priority::Low,
                    900..1300 => Priority::Medium,
                    1300.. => Priority::High,
                };
                transport.register_export(c, priority, None)
            });
    }
}
