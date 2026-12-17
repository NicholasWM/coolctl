//! coolctl-gui: monta o rodízio do display e mostra o que está no ar.
//! Toda mudança é gravada em `config.toml` na hora; o daemon relê sozinho.

mod icone;
mod lcd;
#[allow(dead_code)]
mod theme;

use coolctl_core::{
    quadro, Amostrador, Barra, Config, Fonte, Leituras, Rodizio, Status, Tela, Unidade,
};
use eframe::egui::{self, RichText};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const SERVICO: &str = "coolctld";

/// O que o worker entrega a cada meio segundo.
#[derive(Default, Clone)]
struct Painel {
    /// Estado do daemon, se ele está vivo.
    daemon: Option<Status>,
    /// Leituras do daemon, ou próprias quando ele está parado.
    leituras: Leituras,
}

fn iniciar_worker(ctx: egui::Context) -> Arc<Mutex<Painel>> {
    let painel = Arc::new(Mutex::new(Painel::default()));
    let saida = painel.clone();
    thread::spawn(move || {
        let mut amostrador: Option<Amostrador> = None;
        loop {
            let daemon = Status::ler().filter(Status::vivo);
            let leituras = match &daemon {
                Some(s) => {
                    amostrador = None;
                    s.leituras.clone()
                }
                None => amostrador.get_or_insert_with(Amostrador::new).ler(),
            };
            *saida.lock().unwrap() = Painel { daemon, leituras };
            ctx.request_repaint();
            thread::sleep(Duration::from_millis(500));
        }
    });
    painel
}

struct App {
    cfg: Config,
    salvo: Config,
    aviso: Option<String>,
    painel: Arc<Mutex<Painel>>,
    /// Simulação do rodízio quando o daemon está parado.
    simulacao: Rodizio,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        theme::apply(&cc.egui_ctx);
        let (cfg, aviso) = match Config::carregar() {
            Ok(c) => (c, None),
            Err(e) => (
                Config::default(),
                Some(format!("config.toml inválido ({e}); abrindo o padrão")),
            ),
        };
        App {
            salvo: cfg.clone(),
            cfg,
            aviso,
            painel: iniciar_worker(cc.egui_ctx.clone()),
            simulacao: Rodizio::default(),
        }
    }
}

fn nome_gpu(gpus: &[coolctl_core::Gpu], i: usize) -> String {
    gpus.get(i).map_or(format!("GPU {i}"), |g| g.nome.clone())
}

fn rotulo(f: &Fonte, gpus: &[coolctl_core::Gpu]) -> String {
    match f {
        Fonte::CpuTemp => "CPU · temperatura".into(),
        Fonte::CpuUso => "CPU · uso".into(),
        Fonte::GpuTemp { gpu } => format!("{} · temperatura", nome_gpu(gpus, *gpu)),
        Fonte::GpuUso { gpu } => format!("{} · uso", nome_gpu(gpus, *gpu)),
        Fonte::GpuVram { gpu } => format!("{} · VRAM", nome_gpu(gpus, *gpu)),
        Fonte::Fixo { .. } => "Número fixo".into(),
    }
}

fn candidatas(cfg: &Config, gpus: &[coolctl_core::Gpu]) -> Vec<Fonte> {
    let usadas = cfg
        .telas
        .iter()
        .filter_map(|t| match t.fonte {
            Fonte::GpuTemp { gpu } | Fonte::GpuUso { gpu } | Fonte::GpuVram { gpu } => {
                Some(gpu + 1)
            }
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let mut v = vec![Fonte::CpuTemp, Fonte::CpuUso];
    for gpu in 0..gpus.len().max(usadas) {
        v.extend([
            Fonte::GpuTemp { gpu },
            Fonte::GpuUso { gpu },
            Fonte::GpuVram { gpu },
        ]);
    }
    v.push(Fonte::Fixo {
        valor: 0,
        unidade: Unidade::Porcento,
    });
    v
}

fn servico(acao: &str) {
    let _ = Command::new("systemctl")
        .args(["--user", acao, SERVICO])
        .status();
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let painel = self.painel.lock().unwrap().clone();
        let gpus = painel.leituras.gpus.clone();

        // O que está no display: o do daemon, ou a simulação local quando ele está parado.
        let (no_ar, q) = match &painel.daemon {
            Some(s) => (s.tela, s.quadro),
            None => {
                let i = self
                    .simulacao
                    .atual(&self.cfg, &painel.leituras, Instant::now());
                (
                    i,
                    i.and_then(|i| quadro(&self.cfg, &self.cfg.telas[i], &painel.leituras)),
                )
            }
        };
        if painel.daemon.is_none() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        egui::SidePanel::left("prévia")
            .exact_width(380.0)
            .show(ctx, |ui| {
                ui.add_space(12.0);
                ui.heading("coolctl");
                ui.label(RichText::new("DeepCool AK620 DIGITAL").color(theme::MUTED));
                ui.add_space(8.0);
                theme::card(ui, "No display agora", |ui| {
                    lcd::mostrar(ui, q.as_ref());
                    ui.add_space(6.0);
                    let txt = no_ar.map_or("nenhuma tela ativa".to_string(), |i| {
                        rotulo(&self.cfg.telas[i].fonte, &gpus)
                    });
                    ui.label(RichText::new(txt).strong());
                });
                ui.add_space(8.0);
                theme::card(ui, "Serviço", |ui| match &painel.daemon {
                    Some(s) => {
                        ui.horizontal(|ui| {
                            icone::no_ar(ui, true);
                            ui.label(RichText::new("rodando").color(theme::ACCENT));
                            if ui.button("Parar").clicked() {
                                servico("stop");
                            }
                            if ui.button("Reiniciar").clicked() {
                                servico("restart");
                            }
                        });
                        if let Some(e) = &s.erro_display {
                            ui.label(RichText::new(format!("display: {e}")).color(theme::WARN));
                        }
                        if let Some(e) = &s.erro_config {
                            ui.label(RichText::new(format!("config: {e}")).color(theme::WARN));
                        }
                    }
                    None => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("parado (prévia simulada)").color(theme::WARN));
                            if ui.button("Iniciar").clicked() {
                                servico("start");
                            }
                        });
                    }
                });
                ui.add_space(8.0);
                theme::card(ui, "Sensores", |ui| {
                    let l = &painel.leituras;
                    egui::Grid::new("sensores")
                        .num_columns(4)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("").small());
                            for h in ["temp", "uso", "VRAM"] {
                                ui.label(RichText::new(h).small().color(theme::MUTED));
                            }
                            ui.end_row();
                            ui.label("CPU");
                            ui.label(format!("{:.0} °C", l.cpu_temp));
                            ui.label(format!("{:.0} %", l.cpu_uso));
                            ui.label("");
                            ui.end_row();
                            for g in &l.gpus {
                                ui.label(&g.nome);
                                ui.label(format!("{:.0} °C", g.temp));
                                ui.label(format!("{:.0} %", g.uso));
                                ui.label(format!("{:.0} %", g.vram));
                                ui.end_row();
                            }
                        });
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(12.0);
                if let Some(a) = &self.aviso {
                    ui.label(RichText::new(a).color(theme::WARN));
                }
                theme::card(ui, "Rodízio", |ui| self.ui_telas(ui, &gpus, no_ar));
                ui.add_space(8.0);
                theme::card(ui, "Geral", |ui| self.ui_geral(ui));
            });
        });

        if self.cfg != self.salvo {
            match self.cfg.salvar() {
                Ok(()) => {
                    self.salvo = self.cfg.clone();
                    self.aviso = None;
                }
                Err(e) => self.aviso = Some(format!("não consegui salvar: {e}")),
            }
        }
    }
}

impl App {
    fn ui_telas(&mut self, ui: &mut egui::Ui, gpus: &[coolctl_core::Gpu], no_ar: Option<usize>) {
        let opcoes = candidatas(&self.cfg, gpus);
        let mut mover: Option<(usize, isize)> = None;
        let mut remover = None;
        let total = self.cfg.telas.len();
        for (i, tela) in self.cfg.telas.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                icone::no_ar(ui, no_ar == Some(i));
                theme::switch(ui, &mut tela.ativa);
                egui::ComboBox::from_id_salt(("fonte", i))
                    .width(190.0)
                    .selected_text(rotulo(&tela.fonte, gpus))
                    .show_ui(ui, |ui| {
                        for f in &opcoes {
                            if ui
                                .selectable_label(tela.fonte.mesmo_tipo(f), rotulo(f, gpus))
                                .clicked()
                                && !tela.fonte.mesmo_tipo(f)
                            {
                                tela.fonte = f.clone();
                            }
                        }
                    });
                if let Fonte::Fixo { valor, unidade } = &mut tela.fonte {
                    ui.add(egui::DragValue::new(valor).range(0..=999));
                    egui::ComboBox::from_id_salt(("unidade", i))
                        .width(56.0)
                        .selected_text(match unidade {
                            Unidade::Celsius => "°C",
                            Unidade::Fahrenheit => "°F",
                            Unidade::Porcento => "%",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(unidade, Unidade::Celsius, "°C");
                            ui.selectable_value(unidade, Unidade::Fahrenheit, "°F");
                            ui.selectable_value(unidade, Unidade::Porcento, "%");
                        });
                }
                ui.add(
                    egui::DragValue::new(&mut tela.segundos)
                        .range(1..=600)
                        .suffix(" s"),
                )
                .on_hover_text("Tempo desta tela no ar");
                let mut fixa = matches!(tela.barra, Barra::Fixa { .. });
                egui::ComboBox::from_id_salt(("barra", i))
                    .width(110.0)
                    .selected_text(if fixa { "barra fixa" } else { "barra = carga" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut fixa, false, "barra = carga");
                        ui.selectable_value(&mut fixa, true, "barra fixa");
                    });
                match (&mut tela.barra, fixa) {
                    (Barra::Fixa { segmentos }, true) => {
                        ui.add(egui::DragValue::new(segmentos).range(1..=10));
                    }
                    (Barra::Auto, true) => tela.barra = Barra::Fixa { segmentos: 5 },
                    (Barra::Fixa { .. }, false) => tela.barra = Barra::Auto,
                    (Barra::Auto, false) => {}
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icone::botao(ui, icone::Icone::Remover, true)
                        .on_hover_text("Remover")
                        .clicked()
                    {
                        remover = Some(i);
                    }
                    if icone::botao(ui, icone::Icone::Baixo, i + 1 < total)
                        .on_hover_text("Descer")
                        .clicked()
                    {
                        mover = Some((i, 1));
                    }
                    if icone::botao(ui, icone::Icone::Cima, i > 0)
                        .on_hover_text("Subir")
                        .clicked()
                    {
                        mover = Some((i, -1));
                    }
                });
            });
        }
        if let Some((i, d)) = mover {
            self.cfg.telas.swap(i, (i as isize + d) as usize);
        }
        if let Some(i) = remover {
            self.cfg.telas.remove(i);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("+ Adicionar tela").clicked() {
                // a primeira fonte que ainda não está no rodízio; se todas estão, repete a CPU
                let nova = opcoes
                    .iter()
                    .find(|f| {
                        !matches!(f, Fonte::Fixo { .. })
                            && !self.cfg.telas.iter().any(|t| &t.fonte == *f)
                    })
                    .cloned()
                    .unwrap_or(Fonte::CpuTemp);
                self.cfg.telas.push(Tela::nova(nova));
            }
            if ui.button("Restaurar padrão").clicked() {
                self.cfg.telas = Config::default().telas;
            }
        });
    }

    fn ui_geral(&mut self, ui: &mut egui::Ui) {
        let mut ms = self.cfg.intervalo_ms as i32;
        if theme::slider_row(
            ui,
            "Atualização do display",
            &mut ms,
            250..=5000,
            250,
            true,
            " ms",
        ) {
            self.cfg.intervalo_ms = ms as u64;
        }
        theme::switch_row(
            ui,
            "Fahrenheit",
            Some("Temperaturas em °F em vez de °C"),
            &mut self.cfg.fahrenheit,
        );
        alarme(ui, "Alarme da CPU", &mut self.cfg.alarme_cpu, 90);
        alarme(ui, "Alarme das GPUs", &mut self.cfg.alarme_gpu, 85);
    }
}

/// Switch liga/desliga e, ligado, o limite em °C. O display inteiro pisca ao passar.
fn alarme(ui: &mut egui::Ui, nome: &str, limite: &mut Option<u16>, padrao: u16) {
    let mut ligado = limite.is_some();
    if theme::switch_row(
        ui,
        nome,
        Some("Pisca o display ao passar do limite"),
        &mut ligado,
    ) {
        *limite = ligado.then_some(padrao);
    }
    if let Some(lim) = limite {
        let mut v = *lim as i32;
        if theme::slider_row(ui, "Limite", &mut v, 50..=110, 1, true, " °C") {
            *lim = v as u16;
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("coolctl")
            .with_inner_size([1180.0, 720.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "coolctl",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
