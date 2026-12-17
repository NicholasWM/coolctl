//! Qual tela está no ar e o que ela mostra.

use crate::config::{Barra, Config, Fonte, Unidade};
use crate::sensores::Leituras;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// O que vai para o display: 3 dígitos, unidade, barra e alarme.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Quadro {
    pub unidade: Unidade,
    pub valor: u16,
    /// 1 a 10 segmentos.
    pub barra: u8,
    pub alarme: bool,
}

fn para_f(c: f32) -> f32 {
    c * 9.0 / 5.0 + 32.0
}

fn segmentos(carga: f32) -> u8 {
    (carga / 10.0).round().clamp(1.0, 10.0) as u8
}

/// Monta o quadro da tela; `None` se a fonte não existe (ex.: GPU que sumiu).
pub fn quadro(cfg: &Config, tela: &crate::Tela, l: &Leituras) -> Option<Quadro> {
    let temp = |c: f32| {
        if cfg.fahrenheit {
            (para_f(c), Unidade::Fahrenheit)
        } else {
            (c, Unidade::Celsius)
        }
    };
    let gpu = |i: usize| l.gpus.get(i);
    let (valor, unidade, carga) = match &tela.fonte {
        Fonte::CpuTemp => {
            let (v, u) = temp(l.cpu_temp);
            (v, u, l.cpu_uso)
        }
        Fonte::CpuUso => (l.cpu_uso, Unidade::Porcento, l.cpu_uso),
        Fonte::GpuTemp { gpu: i } => {
            let g = gpu(*i)?;
            let (v, u) = temp(g.temp);
            (v, u, g.uso)
        }
        Fonte::GpuUso { gpu: i } => {
            let g = gpu(*i)?;
            (g.uso, Unidade::Porcento, g.uso)
        }
        Fonte::GpuVram { gpu: i } => {
            let g = gpu(*i)?;
            (g.vram, Unidade::Porcento, g.vram)
        }
        Fonte::Fixo { valor, unidade } => (*valor as f32, *unidade, *valor as f32),
    };
    let barra = match tela.barra {
        Barra::Auto => segmentos(carga),
        Barra::Fixa { segmentos } => segmentos.clamp(1, 10),
    };
    Some(Quadro {
        unidade,
        valor: valor.round().clamp(0.0, 999.0) as u16,
        barra,
        alarme: em_alarme(cfg, l),
    })
}

/// Alarme vale para a máquina toda, não só para a tela da vez:
/// GPU quente pisca o display mesmo durante a tela da CPU.
pub fn em_alarme(cfg: &Config, l: &Leituras) -> bool {
    let cpu = cfg.alarme_cpu.is_some_and(|lim| l.cpu_temp >= lim as f32);
    let gpu = cfg
        .alarme_gpu
        .is_some_and(|lim| l.gpus.iter().any(|g| g.temp >= lim as f32));
    cpu || gpu
}

/// Avança pelas telas ativas, cada uma pelo seu tempo.
#[derive(Default)]
pub struct Rodizio {
    indice: usize,
    desde: Option<Instant>,
}

impl Rodizio {
    /// Índice (em `cfg.telas`) da tela no ar; `None` se nenhuma tela utilizável.
    pub fn atual(&mut self, cfg: &Config, l: &Leituras, agora: Instant) -> Option<usize> {
        let usaveis: Vec<usize> = (0..cfg.telas.len())
            .filter(|&i| cfg.telas[i].ativa && quadro(cfg, &cfg.telas[i], l).is_some())
            .collect();
        if usaveis.is_empty() {
            return None;
        }
        let desde = *self.desde.get_or_insert(agora);
        let pos = usaveis.iter().position(|&i| i >= self.indice).unwrap_or(0);
        let mut atual = usaveis[pos];
        let duracao = Duration::from_secs(cfg.telas[atual].segundos.max(1) as u64);
        if self.indice != atual {
            // tela anterior foi desativada ou removida: começa a contar agora
            self.desde = Some(agora);
        } else if agora.duration_since(desde) >= duracao {
            atual = usaveis[(pos + 1) % usaveis.len()];
            self.desde = Some(agora);
        }
        self.indice = atual;
        Some(atual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Gpu, Tela};

    fn leituras() -> Leituras {
        Leituras {
            cpu_temp: 51.4,
            cpu_uso: 33.0,
            gpus: vec![Gpu {
                nome: "A5000".into(),
                temp: 86.0,
                uso: 97.0,
                vram: 50.0,
            }],
        }
    }

    #[test]
    fn gpu_ausente_sai_do_rodizio() {
        let cfg = Config::default();
        let gpu1 = cfg
            .telas
            .iter()
            .find(|t| t.fonte == Fonte::GpuTemp { gpu: 1 })
            .unwrap();
        assert!(quadro(&cfg, gpu1, &leituras()).is_none());
    }

    #[test]
    fn alarme_de_gpu_vale_na_tela_da_cpu() {
        let cfg = Config::default();
        let q = quadro(&cfg, &Tela::nova(Fonte::CpuTemp), &leituras()).unwrap();
        assert_eq!(
            (q.valor, q.unidade, q.barra, q.alarme),
            (51, Unidade::Celsius, 3, true)
        );
    }

    #[test]
    fn rodizio_avanca_e_pula_inutilizaveis() {
        let cfg = Config::default();
        let l = leituras();
        let t0 = Instant::now();
        let mut r = Rodizio::default();
        let seq: Vec<_> = (0..4)
            .map(|n| r.atual(&cfg, &l, t0 + Duration::from_secs(4 * n)).unwrap())
            .collect();
        // CPU °C, CPU %, GPU0 °C, GPU0 % — a GPU 1 não existe nas leituras
        assert_eq!(seq, vec![0, 1, 2, 3]);
        assert_eq!(r.atual(&cfg, &l, t0 + Duration::from_secs(16)), Some(0));
    }
}
