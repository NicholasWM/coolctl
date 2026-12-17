//! coolctld: lê sensores, escolhe a tela do rodízio e escreve no AK620.
//! Relê `config.toml` quando o arquivo muda e publica o estado para a GUI.

use coolctl_core::ak620::Ak620;
use coolctl_core::{config, quadro, Amostrador, Config, Rodizio, Status};
use std::fs;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

const RECONEXAO: Duration = Duration::from_secs(5);

fn mtime_config() -> Option<SystemTime> {
    fs::metadata(config::caminho())
        .and_then(|m| m.modified())
        .ok()
}

fn main() {
    let mut cfg = Config::carregar().unwrap_or_else(|e| {
        eprintln!("config inválida ({e}); usando o padrão");
        Config::default()
    });
    let mut erro_config = None;
    let mut visto = mtime_config();
    let mut amostrador = Amostrador::new();
    let mut rodizio = Rodizio::default();
    let mut display: Option<Ak620> = None;
    let mut erro_display: Option<String> = None;
    let mut proxima_conexao = Instant::now();

    loop {
        sleep(Duration::from_millis(cfg.intervalo_ms.clamp(250, 10_000)));

        let mtime = mtime_config();
        if mtime != visto {
            visto = mtime;
            match Config::carregar() {
                Ok(nova) => {
                    cfg = nova;
                    erro_config = None;
                }
                Err(e) => {
                    eprintln!("config inválida, mantendo a anterior: {e}");
                    erro_config = Some(e.to_string());
                }
            }
        }

        if display.is_none() && Instant::now() >= proxima_conexao {
            match Ak620::abrir() {
                Ok(ak) => {
                    eprintln!("display conectado em {}", ak.caminho.display());
                    display = Some(ak);
                    erro_display = None;
                }
                Err(e) => {
                    if erro_display.as_deref() != Some(&e.to_string()) {
                        eprintln!("display indisponível: {e}");
                    }
                    erro_display = Some(e.to_string());
                    proxima_conexao = Instant::now() + RECONEXAO;
                }
            }
        }

        let leituras = amostrador.ler();
        let tela = rodizio.atual(&cfg, &leituras, Instant::now());
        let q = tela.and_then(|i| quadro(&cfg, &cfg.telas[i], &leituras));

        if let (Some(ak), Some(q)) = (display.as_mut(), q.as_ref()) {
            if let Err(e) = ak.mostrar(q) {
                eprintln!("falha ao escrever no display: {e}; reconectando");
                erro_display = Some(e.to_string());
                display = None;
                proxima_conexao = Instant::now() + RECONEXAO;
            }
        }

        let status = Status {
            atualizado_ms: coolctl_core::status::agora_ms(),
            leituras,
            tela,
            quadro: q,
            erro_display: erro_display.clone(),
            erro_config: erro_config.clone(),
        };
        if let Err(e) = status.gravar() {
            eprintln!("falha ao gravar status: {e}");
        }
    }
}
