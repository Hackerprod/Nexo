//! Insertion ordered map behind `Map<K,V>`.
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Bool(bool),
    Int(i64),
    Text(Rc<String>),
}

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bool(value) => write!(f, "{value}"),
            Self::Int(value) => write!(f, "{value}"),
            Self::Text(value) => f.write_str(value),
        }
    }
}

/// Removed entries leave a hole, so removal keeps the order in constant time;
/// holes are swept once they outnumber the live entries.
#[derive(Clone, Debug)]
pub struct OrderedMap<V> {
    entries: Vec<Option<(Key, V)>>,
    index: HashMap<Key, usize>,
}

impl<V> Default for OrderedMap<V> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }
}

impl<V> OrderedMap<V> {
    pub fn len(&self) -> usize {
        self.index.len()
    }
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
    pub fn get(&self, key: &Key) -> Option<&V> {
        let at = *self.index.get(key)?;
        self.entries[at].as_ref().map(|(_, value)| value)
    }
    /// Returns the replaced value. A replaced key keeps its place.
    pub fn set(&mut self, key: Key, value: V) -> Option<V> {
        if let Some(at) = self.index.get(&key) {
            let (_, slot) = self.entries[*at].as_mut().expect("indexed entry");
            return Some(std::mem::replace(slot, value));
        }
        self.index.insert(key.clone(), self.entries.len());
        self.entries.push(Some((key, value)));
        None
    }
    pub fn remove(&mut self, key: &Key) -> Option<V> {
        let at = self.index.remove(key)?;
        let (_, value) = self.entries[at].take().expect("indexed entry");
        if self.entries.len() > 2 * self.index.len() + 8 {
            self.entries.retain(Option::is_some);
            for (at, entry) in self.entries.iter().enumerate() {
                let (key, _) = entry.as_ref().expect("live entry");
                *self.index.get_mut(key).expect("indexed key") = at;
            }
        }
        Some(value)
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.index.clear();
    }
    pub fn iter(&self) -> impl Iterator<Item = (&Key, &V)> {
        self.entries.iter().flatten().map(|(key, value)| (key, value))
    }
}

/// Order does not take part in equality.
impl<V: PartialEq> PartialEq for OrderedMap<V> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().all(|(key, value)| other.get(key) == Some(value))
    }
}
