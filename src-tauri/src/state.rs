use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::RwLock;

use crate::cache::ResultCache;
use crate::datasource::{self, DataSource};
use crate::error::Result;
use crate::secrets::Secrets;
use crate::store::Store;

/// Limite total do cache em memória.
const CACHE_MAX_BYTES: u64 = 256 * 1024 * 1024;

pub struct AppState {
    pub store: Store,
    pub secrets: Secrets,
    pub cache: ResultCache,
    /// Um driver (com seu pool) por conexão, criado sob demanda.
    sources: RwLock<HashMap<String, Arc<dyn DataSource>>>,
}

impl AppState {
    pub fn new(store: Store, secrets: Secrets) -> Self {
        Self {
            store,
            secrets,
            cache: ResultCache::new(CACHE_MAX_BYTES),
            sources: RwLock::new(HashMap::new()),
        }
    }

    pub async fn source(&self, datasource_id: &str) -> Result<Arc<dyn DataSource>> {
        if let Some(s) = self.sources.read().await.get(datasource_id) {
            return Ok(s.clone());
        }
        let config = self.store.datasource_get(datasource_id).await?;
        let password = match &config.credential_id {
            Some(id) => self.secrets.get(id)?,
            None => None,
        };
        let built: Arc<dyn DataSource> = Arc::from(datasource::build(&config, password)?);
        let mut sources = self.sources.write().await;
        Ok(sources
            .entry(datasource_id.to_string())
            .or_insert(built)
            .clone())
    }

    /// Fecha o pool e limpa o cache de uma conexão editada ou removida.
    pub async fn drop_source(&self, datasource_id: &str) {
        let removed = self.sources.write().await.remove(datasource_id);
        if let Some(s) = removed {
            s.close().await;
        }
        self.cache.invalidate_datasource(datasource_id);
    }
}
