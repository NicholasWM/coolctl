//! Estado publicado pelo daemon em `$XDG_RUNTIME_DIR/coolctl/status.json`; a GUI só lê.

use crate::rodizio::Quadro;
use crate::sensores::Leituras;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Status {
    pub atualizado_ms: u64,
    pub leituras: Leituras,
    /// Índice em `Config::telas` da tela no ar.
    pub tela: Option<usize>,
    pub quadro: Option<Quadro>,
    /// `None` = display conectado; senão o motivo de não estar.
    pub erro_display: Option<String>,
    /// Erro ao ler a configuração (o daemon segue com a última válida).
    pub erro_config: Option<String>,
}

pub fn agora_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub fn caminho() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("coolctl").join("status.json")
}

impl Status {
    pub fn ler() -> Option<Status> {
        serde_json::from_str(&fs::read_to_string(caminho()).ok()?).ok()
    }

    /// Mais velho que isso, o daemon é considerado parado.
    pub fn vivo(&self) -> bool {
        agora_ms().saturating_sub(self.atualizado_ms) < 3_000
    }

    pub fn gravar(&self) -> io::Result<()> {
        let destino = caminho();
        fs::create_dir_all(destino.parent().unwrap())?;
        let tmp = destino.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(tmp, destino)
    }
}
