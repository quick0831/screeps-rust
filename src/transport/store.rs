use screeps::ResourceType;
use screeps::Store as JsStore;

use crate::transport::ResourceMap;

#[derive(Debug, Clone)]
pub enum Store {
    Generic(GenericStore),
    //Limited(LimitedStore),
}

#[derive(Debug, Clone)]
pub struct GenericStore {
    total_capacity: u32,
    map: ResourceMap,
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
            Self::Generic(store) => store.map.keys(),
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
            Self::Generic(store) => store.map.get(res),
        }
    }

    pub fn saturating_sub(&mut self, res: ResourceType, amount: u32) {
        match self {
            Self::Generic(store) => {
                store.map.saturating_sub(res, amount);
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
        let map: ResourceMap = store
            .store_types()
            .into_iter()
            .map(|r| (r, store.get_used_capacity(Some(r))))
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

impl From<Store> for ResourceMap {
    fn from(store: Store) -> Self {
        match store {
            Store::Generic(store) => store.map,
        }
    }
}
