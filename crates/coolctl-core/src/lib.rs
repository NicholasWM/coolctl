//! Núcleo do coolctl: sensores, configuração, rodízio e o protocolo do display
//! do DeepCool AK620 DIGITAL. Daemon e GUI usam as mesmas peças.

pub mod ak620;
pub mod config;
pub mod rodizio;
pub mod sensores;
pub mod status;

pub use config::{Barra, Config, Fonte, Tela, Unidade};
pub use rodizio::{quadro, Quadro, Rodizio};
pub use sensores::{Amostrador, Gpu, Leituras};
pub use status::Status;
