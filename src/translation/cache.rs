//! Cache de traducciones con LRU y persistencia

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;
use lru::LruCache;
use parking_lot::RwLock;
use rmp_serde::{Deserializer, Serializer};
use serde::{Deserialize, Serialize};
use tracing::debug;

/// Estadísticas del cache
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    pub entries: usize,
    pub max_entries: usize,
    pub hits: u64,
    pub misses: u64,
    pub hit_rate: f64,
    pub memory_estimate_bytes: usize,
}

#[derive(Debug, Clone)]
struct CacheEntry {
    value: String,
    _created: Instant,
    last_accessed: Instant,
    access_count: u64,
    size_bytes: usize,
}

#[derive(Debug, Default)]
struct CacheStatsInternal {
    hits: u64,
    misses: u64,
}

/// Cache de traducciones thread-safe con LRU y persistencia opcional
pub struct TranslationCache {
    cache: RwLock<LruCache<String, CacheEntry>>,
    stats: RwLock<CacheStatsInternal>,
    persist_path: RwLock<Option<PathBuf>>,
    auto_save_interval: std::time::Duration,
    last_save: RwLock<Instant>,
}

impl TranslationCache {
    pub fn new(max_entries: usize) -> Arc<Self> {
        let capacity = NonZeroUsize::new(max_entries.max(1)).unwrap();
        Arc::new(Self {
            cache: RwLock::new(LruCache::new(capacity)),
            stats: RwLock::new(CacheStatsInternal::default()),
            persist_path: RwLock::new(None),
            auto_save_interval: std::time::Duration::from_secs(60),
            last_save: RwLock::new(Instant::now()),
        })
    }

    pub fn with_persistence(max_entries: usize, path: PathBuf) -> Arc<Self> {
        let cache = Self::new(max_entries);
        *cache.persist_path.write() = Some(path.clone());
        cache.load_from_disk(&path);
        cache
    }

    pub fn get(&self, key: &str) -> Option<String> {
        let mut cache = self.cache.write();
        let mut stats = self.stats.write();

        if let Some(entry) = cache.get_mut(key) {
            entry.last_accessed = Instant::now();
            entry.access_count += 1;
            stats.hits += 1;
            debug!("Cache hit: {} (accesses: {})", key, entry.access_count);
            Some(entry.value.clone())
        } else {
            stats.misses += 1;
            debug!("Cache miss: {}", key);
            None
        }
    }

    pub fn insert(&self, key: String, value: String) {
        let size = key.len() + value.len();
        let mut cache = self.cache.write();
        cache.put(
            key,
            CacheEntry {
                value,
                _created: Instant::now(),
                last_accessed: Instant::now(),
                access_count: 1,
                size_bytes: size,
            },
        );
    }

    pub fn remove(&self, key: &str) -> bool {
        self.cache.write().pop(key).is_some()
    }

    pub fn clear(&self) {
        self.cache.write().clear();
        *self.stats.write() = CacheStatsInternal::default();
    }

    pub fn stats(&self) -> CacheStats {
        let cache = self.cache.read();
        let stats = self.stats.read();
        let total = stats.hits + stats.misses;
        let memory: usize = cache.iter().map(|(_, v)| v.size_bytes).sum();

        CacheStats {
            entries: cache.len(),
            max_entries: cache.cap().get(),
            hits: stats.hits,
            misses: stats.misses,
            hit_rate: if total > 0 {
                stats.hits as f64 / total as f64
            } else {
                0.0
            },
            memory_estimate_bytes: memory,
        }
    }

    pub fn top_entries(&self, n: usize) -> Vec<(String, String, u64)> {
        let cache = self.cache.read();
        let mut entries: Vec<_> = cache
            .iter()
            .map(|(k, v)| (k.clone(), v.value.clone(), v.access_count))
            .collect();
        entries.sort_by_key(|a| std::cmp::Reverse(a.2));
        entries.into_iter().take(n).collect()
    }

    pub fn save_to_disk(&self) -> Result<()> {
        let path = self.persist_path.read().clone();
        if let Some(path) = path {
            let cache = self.cache.read();
            let entries: Vec<_> = cache
                .iter()
                .map(|(k, v)| (k.clone(), v.value.clone()))
                .collect();

            let mut buf = Vec::new();
            entries.serialize(&mut Serializer::new(&mut buf))?;
            std::fs::write(&path, buf)?;
            *self.last_save.write() = Instant::now();
            debug!("Cache guardado: {} entradas", entries.len());
        }
        Ok(())
    }

    fn load_from_disk(&self, path: &PathBuf) {
        if path.exists() {
            if let Ok(data) = std::fs::read(path) {
                let mut de = Deserializer::new(&data[..]);
                if let Ok(entries) = Vec::<(String, String)>::deserialize(&mut de) {
                    let mut cache = self.cache.write();
                    for (k, v) in entries {
                        cache.put(
                            k,
                            CacheEntry {
                                value: v,
                                _created: Instant::now(),
                                last_accessed: Instant::now(),
                                access_count: 0,
                                size_bytes: 0,
                            },
                        );
                    }
                    debug!("Cache cargado: {} entradas", cache.len());
                }
            }
        }
    }

    pub fn maybe_auto_save(&self) {
        let last = *self.last_save.read();
        if last.elapsed() >= self.auto_save_interval {
            self.save_to_disk().ok();
        }
    }

    pub fn set_persist_path(&self, path: PathBuf) {
        *self.persist_path.write() = Some(path);
    }

    pub fn set_auto_save_interval(&mut self, interval: std::time::Duration) {
        self.auto_save_interval = interval;
    }
}

impl Drop for TranslationCache {
    fn drop(&mut self) {
        self.save_to_disk().ok();
    }
}

/// Cache simple en memoria para casos sin persistencia
pub struct SimpleCache {
    cache: RwLock<HashMap<String, String>>,
    max_entries: usize,
}

impl SimpleCache {
    pub fn new(max_entries: usize) -> Self {
        Self {
            cache: RwLock::new(HashMap::with_capacity(max_entries)),
            max_entries,
        }
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.cache.read().get(key).cloned()
    }

    pub fn insert(&self, key: String, value: String) {
        let mut cache = self.cache.write();
        if cache.len() >= self.max_entries {
            if let Some(k) = cache.keys().next().cloned() {
                cache.remove(&k);
            }
        }
        cache.insert(key, value);
    }

    pub fn clear(&self) {
        self.cache.write().clear();
    }

    pub fn len(&self) -> usize {
        self.cache.read().len()
    }

    pub fn is_empty(&self) -> bool {
        self.cache.read().is_empty()
    }
}
