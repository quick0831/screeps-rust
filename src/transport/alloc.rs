use screeps::Creep;
use screeps::Part;
use screeps::Position;
use screeps::ResourceType;
use screeps::prelude::*;

use crate::transport::BidirTaskHandle;
use crate::transport::ExportTaskHandle;
use crate::transport::ImportTaskHandle;
use crate::transport::Priority;
use crate::transport::ResourceMap;
use crate::transport::Store;
use crate::transport::TransportTask;
use crate::transport::resource::ResourceExport;
use crate::transport::resource::ResourceImport;
use crate::transport::solver::solve;
use crate::transport::task::TransportAllocation;

pub struct TransportAllocator {
    id_counter: u16,
    pub(super) creeps: Vec<Info>,
    pub(super) imports: Vec<ImportInfo>,
    pub(super) exports: Vec<ExportInfo>,
}

#[derive(Debug)]
pub(super) enum TaskType {
    Bidir,
    Import(ResourceType),
    Export,
}

#[derive(Debug)]
pub(super) struct Info {
    pub task: Option<TransportTask>,
    pub size: u8,
    pub pos: Position,
    pub spawning: bool,
    pub task_type: TaskType,
    pub store: Store,
}

#[derive(Debug)]
pub(super) struct ImportInfo {
    pub target: ResourceImport,
    pub priority: Priority,
    pub res: Option<ResourceType>,
    pub amount: u32,
    pub pos: Position,
}

#[derive(Debug)]
pub(super) struct ExportInfo {
    pub target: ResourceExport,
    pub priority: Priority,
    pub resource: ResourceMap,
    pub pos: Position,
}

impl TransportAllocator {
    pub fn new() -> Self {
        TransportAllocator {
            id_counter: 0,
            creeps: Vec::new(),
            imports: Vec::new(),
            exports: Vec::new(),
        }
    }

    fn next_id(&mut self) -> u16 {
        let id = self.id_counter;
        self.id_counter += 1;
        id
    }

    #[must_use = "Task handle dropped before used"]
    pub fn register_hauler(
        &mut self,
        creep: &Creep,
        task: Option<TransportTask>,
    ) -> BidirTaskHandle {
        let size = creep
            .body()
            .into_iter()
            .map(|p| p.part())
            .filter(|p| *p == Part::Work)
            .count() as u8;
        self.creeps.push(Info {
            task,
            size,
            pos: creep.pos(),
            spawning: creep.spawning(),
            task_type: TaskType::Bidir,
            store: creep.store().into(),
        });

        BidirTaskHandle::new(self.next_id())
    }

    #[must_use = "Task handle dropped before used"]
    pub fn register_creep_import(
        &mut self,
        creep: &Creep,
        task: Option<TransportTask>,
        res: ResourceType,
    ) -> ImportTaskHandle {
        let size = creep
            .body()
            .into_iter()
            .map(|p| p.part())
            .filter(|p| *p == Part::Work)
            .count() as u8;
        self.creeps.push(Info {
            task,
            size,
            pos: creep.pos(),
            spawning: creep.spawning(),
            task_type: TaskType::Import(res),
            store: creep.store().into(),
        });

        ImportTaskHandle::new(self.next_id())
    }

    #[must_use = "Task handle dropped before used"]
    pub fn register_creep_export(
        &mut self,
        creep: &Creep,
        task: Option<TransportTask>,
    ) -> ExportTaskHandle {
        let size = creep
            .body()
            .into_iter()
            .map(|p| p.part())
            .filter(|p| *p == Part::Work)
            .count() as u8;
        self.creeps.push(Info {
            task,
            size,
            pos: creep.pos(),
            spawning: creep.spawning(),
            task_type: TaskType::Export,
            store: creep.store().into(),
        });

        ExportTaskHandle::new(self.next_id())
    }

    pub fn register_export(
        &mut self,
        export: impl Into<ResourceExport>,
        priority: Priority,
        res: Option<ResourceType>,
    ) {
        let target = export.into();
        let store: Store = target.store().into();
        let resource: ResourceMap;
        if let Some(res) = res {
            resource = (res, store.get(res)).into();
        } else {
            resource = store.into();
        };
        let pos = target.pos();
        if !resource.is_empty() {
            self.exports.push(ExportInfo {
                target,
                priority,
                resource,
                pos,
            });
        }
    }

    pub fn register_import(
        &mut self,
        import: impl Into<ResourceImport>,
        priority: Priority,
        res: Option<ResourceType>,
    ) {
        let target = import.into();
        let amount = target.store().get_free_capacity(res) as u32;
        let pos = target.pos();
        if amount > 0 {
            self.imports.push(ImportInfo {
                target,
                priority,
                res,
                amount,
                pos,
            });
        }
    }

    pub fn allocate(self) -> TransportAllocation {
        solve(self)
    }
}
