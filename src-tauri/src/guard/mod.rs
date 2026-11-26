//! Camada 2 do somente leitura: validação estática da query antes de chegar ao banco.
//!
//! O guard nunca é a única defesa (ver ARQUITETURA.md → "Somente leitura em camadas"),
//! mas é a que rejeita mais cedo e com a melhor mensagem de erro.

mod sql;

#[cfg(test)]
mod tests;

pub use sql::{validate_sql, ValidatedQuery};
