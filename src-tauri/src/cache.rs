//! Cache de resultados em memória (moka): TTL por entrada, limite total em bytes e
//! deduplicação de execuções simultâneas da mesma chave.
//! O cache em disco (`result_cache`) entra na fase 2.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use moka::future::Cache;
use moka::Expiry;
use sha2::{Digest, Sha256};

use crate::error::{AppError, Result};
use crate::models::ResultSet;

#[derive(Debug)]
pub struct CachedResult {
    pub datasource_id: String,
    pub result: ResultSet,
    pub updated_at: i64,
    ttl: Duration,
}

struct PerEntryTtl;

impl Expiry<String, Arc<CachedResult>> for PerEntryTtl {
    fn expire_after_create(
        &self,
        _key: &String,
        value: &Arc<CachedResult>,
        _created_at: Instant,
    ) -> Option<Duration> {
        Some(value.ttl)
    }
}

pub struct ResultCache {
    inner: Cache<String, Arc<CachedResult>>,
}

/// `sha256(datasource_id + texto normalizado + parâmetros)`.
pub fn cache_key(datasource_id: &str, normalized_sql: &str, params: &[serde_json::Value]) -> String {
    let mut h = Sha256::new();
    h.update(datasource_id.as_bytes());
    h.update([0]);
    h.update(normalized_sql.as_bytes());
    h.update([0]);
    h.update(serde_json::to_vec(params).unwrap_or_default());
    hex::encode(h.finalize())
}

impl ResultCache {
    pub fn new(max_bytes: u64) -> Self {
        let inner = Cache::builder()
            .max_capacity(max_bytes)
            .weigher(|_k: &String, v: &Arc<CachedResult>| {
                v.result.approx_bytes().min(u32::MAX as usize) as u32
            })
            .expire_after(PerEntryTtl)
            .support_invalidation_closures()
            .build();
        Self { inner }
    }

    /// Devolve o resultado do cache ou executa `run`. Vários pedidos simultâneos da mesma
    /// chave esperam a mesma execução. `force` ignora (e substitui) o que estiver no cache.
    pub async fn get_or_run<F>(
        &self,
        key: String,
        datasource_id: &str,
        ttl: Duration,
        force: bool,
        run: F,
    ) -> Result<(Arc<CachedResult>, bool)>
    where
        F: std::future::Future<Output = Result<ResultSet>>,
    {
        if force {
            self.inner.invalidate(&key).await;
        }
        let executed = AtomicBool::new(false);
        let value = self
            .inner
            .try_get_with(key, async {
                executed.store(true, Ordering::Relaxed);
                let result = run.await?;
                Ok::<_, AppError>(Arc::new(CachedResult {
                    datasource_id: datasource_id.to_string(),
                    result,
                    updated_at: chrono::Utc::now().timestamp_millis(),
                    ttl: ttl.max(Duration::from_secs(1)),
                }))
            })
            .await
            .map_err(|e| (*e).clone())?;
        Ok((value, !executed.load(Ordering::Relaxed)))
    }

    /// Descarta tudo o que veio de uma conexão (ela foi editada ou removida).
    pub fn invalidate_datasource(&self, datasource_id: &str) {
        let id = datasource_id.to_string();
        let _ = self
            .inner
            .invalidate_entries_if(move |_k, v| v.datasource_id == id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn rs() -> ResultSet {
        ResultSet {
            columns: vec![],
            rows: vec![vec![serde_json::json!(1)]],
            truncated: false,
            elapsed_ms: 0,
        }
    }

    #[tokio::test]
    async fn caches_and_dedupes() {
        let cache = Arc::new(ResultCache::new(1024 * 1024));
        let runs = Arc::new(AtomicUsize::new(0));
        let key = cache_key("ds", "SELECT 1", &[]);

        let mut handles = vec![];
        for _ in 0..8 {
            let (cache, runs, key) = (cache.clone(), runs.clone(), key.clone());
            handles.push(tokio::spawn(async move {
                cache
                    .get_or_run(key, "ds", Duration::from_secs(60), false, async {
                        runs.fetch_add(1, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        Ok(rs())
                    })
                    .await
                    .unwrap()
            }));
        }
        for h in handles {
            h.await.unwrap();
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1);

        let (_, from_cache) = cache
            .get_or_run(key.clone(), "ds", Duration::from_secs(60), false, async { Ok(rs()) })
            .await
            .unwrap();
        assert!(from_cache);

        let (_, from_cache) = cache
            .get_or_run(key, "ds", Duration::from_secs(60), true, async { Ok(rs()) })
            .await
            .unwrap();
        assert!(!from_cache);
    }

    #[tokio::test]
    async fn errors_are_not_cached() {
        let cache = ResultCache::new(1024 * 1024);
        let key = cache_key("ds", "SELECT 1", &[]);
        let r = cache
            .get_or_run(key.clone(), "ds", Duration::from_secs(60), false, async {
                Err(AppError::Database("x".into()))
            })
            .await;
        assert!(r.is_err());
        let (_, from_cache) = cache
            .get_or_run(key, "ds", Duration::from_secs(60), false, async { Ok(rs()) })
            .await
            .unwrap();
        assert!(!from_cache);
    }

    #[test]
    fn key_depends_on_params_and_source() {
        let a = cache_key("ds1", "SELECT 1", &[]);
        assert_ne!(a, cache_key("ds2", "SELECT 1", &[]));
        assert_ne!(a, cache_key("ds1", "SELECT 1", &[serde_json::json!(1)]));
    }
}
