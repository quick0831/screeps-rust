use std::arch::wasm32::unreachable;
use std::cmp::max;
use std::cmp::min;

use num::Rational32;
use screeps::ResourceType;

use crate::Set;
use crate::transport::Priority;
use crate::transport::ResourceMap;
use crate::transport::TransportAllocator;
use crate::transport::TransportTask;
use crate::transport::alloc::Info;
use crate::transport::alloc::TaskType;
use crate::transport::task::TransportAllocation;
use crate::utils::PriorityQueue;

pub fn solve(mut allocator: TransportAllocator) -> TransportAllocation {
    let mut alloc = vec![None; allocator.creeps.len()];

    let all_res_types: Set<ResourceType> = allocator
        .exports
        .iter()
        .flat_map(|info| info.store.store_types())
        .collect();
    let all_res_types: Vec<_> = all_res_types.iter().copied().collect();

    // Remove corresponded amount already queued
    for (id, info) in allocator.creeps.iter().enumerate() {
        let Some(task) = info.task else { continue };
        alloc[id] = Some(task);
        match task {
            TransportTask::Pickup { id, res } => {
                if let Some(export) = allocator.exports.iter_mut().find(|ex| ex.target.id() == id) {
                    export
                        .store
                        .saturating_sub(res, info.store.unused_capacity());
                }
            }
            TransportTask::Supply { id, res } => {
                if let Some(import) = allocator.imports.iter_mut().find(|im| im.target.id() == id)
                    && import.res.is_none_or(|r| r == res)
                {
                    import.amount = import.amount.saturating_sub(info.store.get(res));
                }
            }
        }
    }

    allocator.exports.retain(|info| !info.store.is_empty());
    allocator.imports.retain(|info| info.amount > 0);

    // exports
    let creep_export: ResourceMap = allocator
        .creeps
        .iter()
        .filter(|info| matches!(info.task_type, TaskType::Export))
        // Remove corresponded amount already queued
        .filter(|info| info.task.is_none())
        .map(|info| info.store.clone().into())
        .sum();
    let creep_bidir: ResourceMap = allocator
        .creeps
        .iter()
        .filter(|info| matches!(info.task_type, TaskType::Bidir))
        .map(|info| info.store.clone().into())
        .sum();
    let structure_export: ResourceMap = allocator
        .exports
        .iter()
        .map(|info| info.store.clone().into())
        .sum();
    let structure_export_active: ResourceMap = allocator
        .exports
        .iter()
        .filter(|info| info.priority != Priority::Passive)
        .map(|info| info.store.clone().into())
        .sum();

    // imports
    let creep_import: ResourceMap = allocator
        .creeps
        .iter()
        // Remove corresponded amount already queued
        .filter(|info| info.task.is_none())
        .filter_map(|info| match info.task_type {
            TaskType::Import(res) => Some((res, info.store.unused_capacity()).into()),
            _ => None,
        })
        .sum();
    let structure_import: ResourceMap = allocator
        .imports
        .iter()
        .map(|info| {
            if let Some(r) = info.res {
                (r, info.amount).into()
            } else {
                all_res_types.iter().map(|r| (*r, info.amount).into()).sum()
            }
        })
        .sum();
    let structure_import_active: ResourceMap = allocator
        .imports
        .iter()
        .filter(|info| info.priority != Priority::Passive)
        .filter_map(|info| Some((info.res?, info.amount).into()))
        .sum();

    // sum of all network flow
    let total_export = &creep_export + &creep_bidir + &structure_export;
    let active_export = &creep_export + &creep_bidir + &structure_export_active;
    let total_import = &creep_import + &structure_import;
    let active_import = &creep_import + &structure_import_active;

    let network_cap = ResourceMap::min(&total_export, &total_import);
    let mut export_requested = ResourceMap::min(
        &network_cap,
        &ResourceMap::max(&structure_export_active, &active_import),
    );
    let mut import_requested = ResourceMap::min(
        &network_cap,
        &ResourceMap::max(&active_export, &structure_import_active),
    );

    let infos: PriorityQueue<_, (usize, &Info)> = allocator
        .creeps
        .iter()
        .enumerate()
        .filter(|(_, info)| info.task.is_none())
        .filter(|(_, info)| !info.spawning)
        .map(|(id, info)| {
            let single_sided = matches!(info.task_type, TaskType::Import(_) | TaskType::Export);
            ((single_sided, info.size), (id, info))
        })
        .collect();

    // dispatch task for creeps without a task
    for (_, (id, info)) in infos {
        let can_import = matches!(info.task_type, TaskType::Bidir | TaskType::Export);
        let import_candidate = if can_import && !import_requested.is_empty() {
            allocator
                .imports
                .iter()
                .enumerate()
                .filter_map(|(idx, import)| {
                    let res = match import.res {
                        Some(res) => res,
                        None => info.store.store_types().next()?,
                    };
                    let amount = min(import.amount, info.store.get(res));
                    if amount != 0 {
                        let distance = max(1, import.pos.get_range_to(info.pos));
                        let score = Rational32::new(amount as i32, distance as i32);
                        Some((idx, (import.priority, score), res))
                    } else {
                        None
                    }
                })
                .max_by_key(|(_, score, _)| *score)
        } else {
            None
        };

        let can_export = matches!(info.task_type, TaskType::Bidir | TaskType::Import(_));
        let export_candidate = if can_export && !export_requested.is_empty() {
            allocator
                .exports
                .iter()
                .enumerate()
                .filter_map(|(idx, export)| {
                    let store = ResourceMap::min(&export.store.clone().into(), &export_requested);
                    let res = match info.task_type {
                        TaskType::Import(res) => res,
                        _ => store.keys().next()?,
                    };
                    let amount = min(store.get(res), info.store.unused_capacity());
                    if amount != 0 {
                        let distance = max(1, export.pos.get_range_to(info.pos));
                        let score = Rational32::new(amount as i32, distance as i32);
                        Some((idx, (export.priority, score), res))
                    } else {
                        None
                    }
                })
                .max_by_key(|(_, score, _)| *score)
        } else {
            None
        };

        let task = match (import_candidate, export_candidate) {
            (Some((id, im, res)), ex) if ex.is_none_or(|(_, ex, _)| im > ex) => {
                let mut import = allocator.imports.swap_remove(id);
                let id = import.target.id();
                let amount = min(import.amount, info.store.used_capacity());
                import_requested -= (res, amount);
                import.amount -= amount;
                if import.amount > 0 {
                    allocator.imports.push(import);
                }
                TransportTask::Supply { id, res }
            }
            (_, Some((id, _, res))) => {
                let mut export = allocator.exports.swap_remove(id);
                let id = export.target.id();
                let amount = min(export.store.get(res), info.store.unused_capacity());
                export_requested -= (res, amount);
                export.store.saturating_sub(res, amount);
                if !export.store.is_empty() {
                    allocator.exports.push(export);
                }
                TransportTask::Pickup { id, res }
            }
            (None, None) => continue,
            (Some(_), None) => unreachable(),
        };
        alloc[id] = Some(task);
    }

    TransportAllocation::new(alloc)
}
