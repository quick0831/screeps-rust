use std::collections::HashMap;

use screeps::ResourceType;
use screeps::Store as JsStore;

#[derive(Debug, Clone)]
pub enum Store {
    Generic(GenericStore),
    //Limited(LimitedStore),
}

#[derive(Debug, Clone)]
pub struct GenericStore {
    total_capacity: u32,
    map: HashMap<ResourceType, u32>,
}

#[allow(unused)]
#[derive(Debug, Clone)]
pub struct LimitedStore {}

impl Store {
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Generic(store) => store.map.is_empty(),
        }
    }

    #[allow(unused)]
    pub fn store_types(&self) -> impl Iterator<Item = ResourceType> {
        match self {
            Self::Generic(store) => store.map.keys().copied(),
        }
    }

    pub fn used_capacity(&self) -> u32 {
        match self {
            Self::Generic(store) => store.map.values().sum::<u32>(),
        }
    }

    pub fn unused_capacity(&self) -> u32 {
        match self {
            Self::Generic(store) => store.total_capacity - self.used_capacity(),
        }
    }

    pub fn get(&self, res: ResourceType) -> u32 {
        match self {
            Self::Generic(store) => store.map.get(&res).copied().unwrap_or(0),
        }
    }

    pub fn saturating_sub(&mut self, res: ResourceType, amount: u32) {
        match self {
            Self::Generic(store) => {
                if let Some(num) = store.map.get_mut(&res) {
                    *num = num.saturating_sub(amount);
                    if *num == 0 {
                        store.map.remove(&res);
                    }
                }
            }
        }
    }
}

impl From<JsStore> for Store {
    fn from(value: JsStore) -> Self {
        Self::Generic(value.into())
    }
}

impl From<JsStore> for GenericStore {
    fn from(store: JsStore) -> Self {
        let map: HashMap<ResourceType, u32> = store
            .store_types()
            .into_iter()
            .map(|r| (r, store.get_used_capacity(Some(r))))
            .filter(|(_, amount)| *amount != 0)
            .collect();

        let mut total_capacity = store.get_capacity(None);
        if total_capacity == 0 {
            total_capacity = store.get_capacity(Some(ResourceType::Energy));
        }

        GenericStore {
            total_capacity,
            map,
        }
    }
}
