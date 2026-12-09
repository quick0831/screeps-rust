use log::error;
use screeps::ResourceType;
use screeps::StructureFactory;
use screeps::StructureStorage;

use crate::transport::Priority;
use crate::transport::ResourceMap;
use crate::transport::Store;
use crate::transport::TransportAllocator;

pub fn process_factory(
    factory: &StructureFactory,
    storage: &StructureStorage,
    transport: &mut TransportAllocator,
) {
    let store: Store = storage.store().into();
    let excess_resource = store.store_types().filter(|res| store.get(*res) >= 50000);
    let produce_type = excess_resource
        .filter_map(|res| match res {
            ResourceType::Hydrogen => Some(ResourceType::Reductant),
            ResourceType::Oxygen => Some(ResourceType::Oxidant),
            ResourceType::Utrium => Some(ResourceType::UtriumBar),
            ResourceType::Lemergium => Some(ResourceType::LemergiumBar),
            ResourceType::Zynthium => Some(ResourceType::ZynthiumBar),
            ResourceType::Keanium => Some(ResourceType::KeaniumBar),
            ResourceType::Catalyst => Some(ResourceType::Purifier),
            ResourceType::Ghodium => Some(ResourceType::GhodiumMelt),
            _ => None,
        })
        .next();
    if let Some(produce_type) = produce_type {
        let store: Store = factory.store().into();
        let recipe = produce_type.commodity_recipe().expect("No valid recipe");
        let unmet_requirement: ResourceMap = recipe
            .components
            .iter()
            .map(|(res, amount)| (*res, amount.saturating_sub(store.get(*res))))
            .collect();
        if unmet_requirement.is_empty() {
            if factory.cooldown() == 0
                && let Err(err) = factory.produce(produce_type)
            {
                error!("Err: {err}");
            }
        } else {
            for res in unmet_requirement.keys() {
                transport.register_import(factory.clone(), Priority::Low, Some(res));
            }
        }
        for res in store.store_types() {
            if !recipe.components.contains_key(&res) {
                transport.register_export(factory.clone(), Priority::Low, Some(res));
            }
        }
    } else {
        // Export all
        transport.register_export(factory.clone(), Priority::Low, None);
    }
}
