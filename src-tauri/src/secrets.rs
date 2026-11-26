//! Senhas das conexões. Ficam no keychain do sistema operacional (Windows Credential
//! Manager, macOS Keychain, Secret Service no Linux); o SQLite local guarda só o id.
//!
//! Em ambientes sem keychain (container Docker, CI) defina
//! `GRAPHLAB_SECRET_BACKEND=memory`: as senhas ficam só na memória do processo e somem
//! quando o app fecha. Nada é gravado em disco em nenhum dos modos.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::error::{AppError, Result};

const SERVICE: &str = "graphlab";

pub enum Secrets {
    Keyring,
    Memory(Mutex<HashMap<String, String>>),
}

impl Secrets {
    pub fn from_env() -> Self {
        match std::env::var("GRAPHLAB_SECRET_BACKEND").as_deref() {
            Ok("memory") => Secrets::Memory(Mutex::new(HashMap::new())),
            _ => Secrets::Keyring,
        }
    }

    pub fn backend_name(&self) -> &'static str {
        match self {
            Secrets::Keyring => "keyring",
            Secrets::Memory(_) => "memory",
        }
    }

    pub fn set(&self, credential_id: &str, password: &str) -> Result<()> {
        match self {
            Secrets::Keyring => entry(credential_id)?
                .set_password(password)
                .map_err(|e| AppError::Secret(e.to_string())),
            Secrets::Memory(map) => {
                map.lock()
                    .unwrap()
                    .insert(credential_id.to_string(), password.to_string());
                Ok(())
            }
        }
    }

    pub fn get(&self, credential_id: &str) -> Result<Option<String>> {
        match self {
            Secrets::Keyring => match entry(credential_id)?.get_password() {
                Ok(p) => Ok(Some(p)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(e) => Err(AppError::Secret(e.to_string())),
            },
            Secrets::Memory(map) => Ok(map.lock().unwrap().get(credential_id).cloned()),
        }
    }

    pub fn delete(&self, credential_id: &str) -> Result<()> {
        match self {
            Secrets::Keyring => match entry(credential_id)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(AppError::Secret(e.to_string())),
            },
            Secrets::Memory(map) => {
                map.lock().unwrap().remove(credential_id);
                Ok(())
            }
        }
    }
}

fn entry(credential_id: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, credential_id).map_err(|e| AppError::Secret(e.to_string()))
}
