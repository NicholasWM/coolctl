//! Configuração em `~/.config/coolctl/config.toml`. A GUI escreve, o daemon relê
//! quando o arquivo muda.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::{fs, io};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Unidade {
    Celsius,
    Fahrenheit,
    Porcento,
}

/// De onde sai o número da tela.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Fonte {
    CpuTemp,
    CpuUso,
    GpuTemp { gpu: usize },
    GpuUso { gpu: usize },
    GpuVram { gpu: usize },
    Fixo { valor: u16, unidade: Unidade },
}

impl Fonte {
    pub fn mesmo_tipo(&self, outra: &Fonte) -> bool {
        match (self, outra) {
            (Fonte::Fixo { .. }, Fonte::Fixo { .. }) => true,
            _ => self == outra,
        }
    }
}

/// O que a barra de 10 segmentos mostra.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Barra {
    /// Carga do dispositivo da tela (CPU ou a GPU escolhida).
    Auto,
    /// Número fixo de segmentos (1 a 10).
    Fixa { segmentos: u8 },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Tela {
    pub fonte: Fonte,
    #[serde(default = "padrao_segundos")]
    pub segundos: u32,
    #[serde(default = "verdadeiro")]
    pub ativa: bool,
    #[serde(default = "barra_auto")]
    pub barra: Barra,
}

fn padrao_segundos() -> u32 {
    4
}
fn verdadeiro() -> bool {
    true
}
fn barra_auto() -> Barra {
    Barra::Auto
}

impl Tela {
    pub fn nova(fonte: Fonte) -> Self {
        Tela {
            fonte,
            segundos: padrao_segundos(),
            ativa: true,
            barra: Barra::Auto,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    /// Intervalo entre atualizações do display.
    pub intervalo_ms: u64,
    pub fahrenheit: bool,
    /// O display pisca quando a CPU passa deste valor (°C). `None` desliga.
    pub alarme_cpu: Option<u16>,
    /// O display pisca quando qualquer GPU passa deste valor (°C). `None` desliga.
    pub alarme_gpu: Option<u16>,
    pub telas: Vec<Tela>,
}

impl Default for Config {
    fn default() -> Self {
        let mut telas = vec![Tela::nova(Fonte::CpuTemp), Tela::nova(Fonte::CpuUso)];
        for gpu in 0..2 {
            telas.push(Tela::nova(Fonte::GpuTemp { gpu }));
            telas.push(Tela::nova(Fonte::GpuUso { gpu }));
        }
        Config {
            intervalo_ms: 1000,
            fahrenheit: false,
            alarme_cpu: Some(90),
            alarme_gpu: Some(85),
            telas,
        }
    }
}

pub fn caminho() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
    base.join("coolctl").join("config.toml")
}

impl Config {
    /// Lê a configuração; arquivo ausente devolve o padrão, arquivo inválido é erro.
    pub fn carregar() -> io::Result<Config> {
        match fs::read_to_string(caminho()) {
            Ok(texto) => {
                toml::from_str(&texto).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e),
        }
    }

    /// Grava de forma atômica (arquivo temporário + rename), para o daemon nunca ler pela metade.
    pub fn salvar(&self) -> io::Result<()> {
        let destino = caminho();
        fs::create_dir_all(destino.parent().unwrap())?;
        let texto = toml::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let tmp = destino.with_extension("toml.tmp");
        fs::write(&tmp, texto)?;
        fs::rename(tmp, destino)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_e_volta_em_toml() {
        let mut cfg = Config::default();
        cfg.telas.push(Tela {
            barra: Barra::Fixa { segmentos: 5 },
            ..Tela::nova(Fonte::Fixo {
                valor: 42,
                unidade: Unidade::Porcento,
            })
        });
        let texto = toml::to_string_pretty(&cfg).unwrap();
        assert_eq!(toml::from_str::<Config>(&texto).unwrap(), cfg);
    }
}
