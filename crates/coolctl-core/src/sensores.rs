//! Leitura de CPU (`/proc/stat` + `coretemp`) e GPUs NVIDIA (`nvidia-smi`).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Gpu {
    pub nome: String,
    pub temp: f32,
    pub uso: f32,
    pub vram: f32,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Leituras {
    pub cpu_temp: f32,
    pub cpu_uso: f32,
    pub gpus: Vec<Gpu>,
}

pub struct Amostrador {
    sensor: Option<PathBuf>,
    anterior: (u64, u64),
}

impl Default for Amostrador {
    fn default() -> Self {
        Self::new()
    }
}

impl Amostrador {
    pub fn new() -> Self {
        Amostrador {
            sensor: sensor_coretemp(),
            anterior: tempos_cpu(),
        }
    }

    pub fn ler(&mut self) -> Leituras {
        let (total, ocioso) = tempos_cpu();
        let (dt, di) = (
            total.saturating_sub(self.anterior.0),
            ocioso.saturating_sub(self.anterior.1),
        );
        self.anterior = (total, ocioso);
        let cpu_uso = if dt == 0 {
            0.0
        } else {
            100.0 * (dt - di) as f32 / dt as f32
        };
        let cpu_temp = self
            .sensor
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| s.trim().parse::<f32>().ok())
            .map_or(0.0, |m| m / 1000.0);
        Leituras {
            cpu_temp,
            cpu_uso,
            gpus: ler_gpus(),
        }
    }
}

/// `temp1` do `coretemp` é o "Package id 0".
fn sensor_coretemp() -> Option<PathBuf> {
    fs::read_dir("/sys/class/hwmon")
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find_map(|d| {
            let nome = fs::read_to_string(d.join("name")).ok()?;
            (nome.trim() == "coretemp").then(|| d.join("temp1_input"))
        })
}

fn tempos_cpu() -> (u64, u64) {
    let stat = fs::read_to_string("/proc/stat").unwrap_or_default();
    let campos: Vec<u64> = stat
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .skip(1)
        .filter_map(|x| x.parse().ok())
        .collect();
    let ocioso = campos.get(3).copied().unwrap_or(0) + campos.get(4).copied().unwrap_or(0);
    (campos.iter().sum(), ocioso)
}

fn ler_gpus() -> Vec<Gpu> {
    let saida = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,temperature.gpu,utilization.gpu,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output();
    let Ok(saida) = saida else { return Vec::new() };
    String::from_utf8_lossy(&saida.stdout)
        .lines()
        .filter_map(linha_gpu)
        .collect()
}

/// Lê da direita para a esquerda: o nome é o único campo que pode ter vírgula.
fn linha_gpu(linha: &str) -> Option<Gpu> {
    let mut partes = linha.rsplitn(5, ',').map(str::trim);
    let total: f32 = partes.next()?.parse().ok()?;
    let usada: f32 = partes.next()?.parse().ok()?;
    let uso = partes.next()?.parse().ok()?;
    let temp = partes.next()?.parse().ok()?;
    let nome = partes.next()?.trim_start_matches("NVIDIA ").to_string();
    let vram = if total > 0.0 {
        100.0 * usada / total
    } else {
        0.0
    };
    Some(Gpu {
        nome,
        temp,
        uso,
        vram,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_linha_do_nvidia_smi() {
        let g = linha_gpu("NVIDIA RTX A5000, 51, 7, 12288, 24564").unwrap();
        assert_eq!(g.nome, "RTX A5000");
        assert_eq!((g.temp, g.uso), (51.0, 7.0));
        assert!((g.vram - 50.02).abs() < 0.1);
    }
}
