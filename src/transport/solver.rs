use std::arch::wasm32::unreachable;
use std::cmp::max;
use std::cmp::min;

use num::Rational32;

use crate::transport::Priority;
use crate::transport::TransportAllocator;
use crate::transport::TransportTask;
use crate::transport::alloc::Info;
use crate::transport::alloc::TaskType;
use crate::transport::task::TransportAllocation;
use crate::utils::PriorityQueue;

pub fn solve(mut allocator: TransportAllocator) -> TransportAllocation {
    let mut alloc = vec![None; allocator.creeps.len()];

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
                if let Some(import) = allocator.imports.iter_mut().find(|ex| ex.target.id() == id)
                    && import.res == res
                {
                    import.amount = import.amount.saturating_sub(info.store.get(res));
                }
            }
        }
    }

    allocator.exports.retain(|info| !info.store.is_empty());
    allocator.imports.retain(|info| info.amount > 0);

    // exports
    let creep_export: u32 = allocator
        .creeps
        .iter()
        .filter(|info| matches!(info.task_type, TaskType::Export))
        // Remove corresponded amount already queued
        .filter(|info| info.task.is_none())
        .map(|info| info.store.used_capacity())
        .sum();
    let creep_bidir: u32 = allocator
        .creeps
        .iter()
        .filter(|info| matches!(info.task_type, TaskType::Bidir))
        .map(|info| info.store.used_capacity())
        .sum();
    let structure_export: u32 = allocator
        .exports
        .iter()
        .map(|info| info.store.used_capacity())
        .sum();
    let structure_export_active: u32 = allocator
        .exports
        .iter()
        .filter(|info| info.priority != Priority::Passive)
        .map(|info| info.store.used_capacity())
        .sum();

    // imports
    let creep_import: u32 = allocator
        .creeps
        .iter()
        .filter(|info| matches!(info.task_type, TaskType::Import))
        // Remove corresponded amount already queued
        .filter(|info| info.task.is_none())
        .map(|info| info.store.unused_capacity())
        .sum();
    let structure_import: u32 = allocator.imports.iter().map(|info| info.amount).sum();
    let structure_import_active: u32 = allocator
        .imports
        .iter()
        .filter(|info| info.priority != Priority::Passive)
        .map(|info| info.amount)
        .sum();

    // sum of all network flow
    let total_export = creep_export + creep_bidir + structure_export;
    let active_export = creep_export + creep_bidir + structure_export_active;
    let total_import = creep_import + structure_import;
    let active_import = creep_import + structure_import_active;

    let network_cap = min(total_export, total_import);
    let mut export_requested = min(network_cap, max(structure_export_active, active_import));
    let mut import_requested = min(network_cap, max(active_export, structure_import_active));

    let infos: PriorityQueue<_, (usize, &Info)> = allocator
        .creeps
        .iter()
        .enumerate()
        .filter(|(_, info)| info.task.is_none())
        .filter(|(_, info)| !info.spawning)
        .map(|(id, info)| {
            let single_sided = matches!(info.task_type, TaskType::Import | TaskType::Export);
            ((single_sided, info.size), (id, info))
        })
        .collect();

    // dispatch task for creeps without a task
    for (_, (id, info)) in infos {
        let can_import = matches!(info.task_type, TaskType::Bidir | TaskType::Export);
        let import_candidate = if can_import && import_requested > 0 {
            allocator
                .imports
                .iter()
                .enumerate()
                .filter_map(|(idx, import)| {
                    let amount = min(import.amount, info.store.get(import.res));
                    if amount != 0 {
                        let distance = max(1, import.pos.get_range_to(info.pos));
                        let score = Rational32::new(amount as i32, distance as i32);
                        Some((idx, (import.priority, score)))
                    } else {
                        None
                    }
                })
                .max_by_key(|(_, score)| *score)
        } else {
            None
        };

        let can_export = matches!(info.task_type, TaskType::Bidir | TaskType::Import);
        let export_candidate = if can_export && export_requested > 0 {
            allocator
                .exports
                .iter()
                .enumerate()
                .filter_map(|(idx, export)| {
                    let amount = min(export.store.used_capacity(), info.store.unused_capacity());
                    if amount != 0 {
                        let distance = max(1, export.pos.get_range_to(info.pos));
                        let score = Rational32::new(amount as i32, distance as i32);
                        Some((idx, (export.priority, score)))
                    } else {
                        None
                    }
                })
                .max_by_key(|(_, score)| *score)
        } else {
            None
        };

        let task = match (import_candidate, export_candidate) {
            (Some((id, im)), ex) if ex.is_none_or(|(_, ex)| im > ex) => {
                let mut import = allocator.imports.swap_remove(id);
                let id = import.target.id();
                let res = import.res;
                let amount = min(import.amount, info.store.used_capacity());
                import_requested -= amount;
                import.amount -= amount;
                if import.amount > 0 {
                    allocator.imports.push(import);
                }
                TransportTask::Supply { id, res }
            }
            (_, Some((id, _))) => {
                let mut export = allocator.exports.swap_remove(id);
                let id = export.target.id();
                let res = export
                    .store
                    .store_types()
                    .next()
                    .expect("No Valid Resource");
                let amount = min(export.store.get(res), info.store.unused_capacity());
                export_requested -= amount;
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
