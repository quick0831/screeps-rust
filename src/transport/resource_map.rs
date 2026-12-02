use std::cmp::{max, min};
use std::collections::HashMap;
use std::iter::Sum;
use std::ops::{Add, SubAssign};

use screeps::ResourceType;

#[derive(Debug, Default, Clone)]
pub struct ResourceMap(HashMap<ResourceType, u32>);

impl ResourceMap {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn keys(&self) -> impl Iterator<Item = ResourceType> {
        self.0.keys().copied()
    }

    pub fn values(&self) -> impl Iterator<Item = u32> {
        self.0.values().copied()
    }

    pub fn get(&self, res: ResourceType) -> u32 {
        self.0.get(&res).copied().unwrap_or(0)
    }

    pub fn set(&mut self, res: ResourceType, amount: u32) {
        *self.0.entry(res).or_default() = amount;
    }

    pub fn saturating_sub(&mut self, res: ResourceType, amount: u32) {
        if let Some(num) = self.0.get_mut(&res) {
            *num = num.saturating_sub(amount);
            if *num == 0 {
                self.0.remove(&res);
            }
        }
    }
}

impl ResourceMap {
    pub fn min(v1: &Self, v2: &Self) -> Self {
        let mut m = v1.0.clone();
        m.retain(|k, _| v2.0.contains_key(k));
        for (res, amount) in &v2.0 {
            if let Some(num) = m.get_mut(res) {
                *num = min(*num, *amount);
                if *num == 0 {
                    m.remove(res);
                }
            }
        }
        Self(m)
    }

    pub fn max(v1: &Self, v2: &Self) -> Self {
        let mut m = v1.0.clone();
        for (res, amount) in &v2.0 {
            let num = m.entry(*res).or_default();
            *num = max(*num, *amount);
        }
        Self(m)
    }
}

impl From<(ResourceType, u32)> for ResourceMap {
    fn from(value: (ResourceType, u32)) -> Self {
        let (res, amount) = value;
        let mut s = Self::default();
        s.set(res, amount);
        s
    }
}

impl FromIterator<(ResourceType, u32)> for ResourceMap {
    fn from_iter<T: IntoIterator<Item = (ResourceType, u32)>>(iter: T) -> Self {
        Self(
            iter.into_iter()
                .filter(|(_, amount)| *amount != 0)
                .collect(),
        )
    }
}

impl Add for ResourceMap {
    type Output = ResourceMap;

    fn add(self, rhs: Self) -> Self::Output {
        &self + &rhs
    }
}

impl Add<&Self> for ResourceMap {
    type Output = ResourceMap;

    fn add(self, rhs: &Self) -> Self::Output {
        &self + rhs
    }
}

impl Add for &ResourceMap {
    type Output = ResourceMap;

    fn add(self, rhs: Self) -> Self::Output {
        let mut m = self.0.clone();
        for (res, amount) in &rhs.0 {
            *m.entry(*res).or_default() += *amount;
        }
        ResourceMap(m)
    }
}

impl SubAssign<(ResourceType, u32)> for ResourceMap {
    fn sub_assign(&mut self, rhs: (ResourceType, u32)) {
        let (res, amount) = rhs;
        self.saturating_sub(res, amount);
    }
}

impl Sum for ResourceMap {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::default(), Self::add)
    }
}
