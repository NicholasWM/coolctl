//! Ícones desenhados à mão: a fonte padrão do egui não traz ●, ↑, ↓ nem ✕.

use crate::theme;
use eframe::egui::{self, pos2, vec2, Response, Sense, Stroke, Ui};

pub enum Icone {
    Cima,
    Baixo,
    Remover,
}

/// Botão quadrado com o ícone pintado.
pub fn botao(ui: &mut Ui, icone: Icone, habilitado: bool) -> Response {
    let sentido = if habilitado {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), sentido);
    if ui.is_rect_visible(rect) {
        let fundo = if habilitado && resp.hovered() {
            theme::CARD_EDGE
        } else {
            theme::FIELD
        };
        ui.painter().rect_filled(rect, 8.0, fundo);
        let cor = if habilitado {
            theme::TEXT
        } else {
            theme::CARD_EDGE
        };
        let c = rect.center();
        let r = 5.0;
        match icone {
            Icone::Cima | Icone::Baixo => {
                let s = if matches!(icone, Icone::Cima) {
                    -1.0
                } else {
                    1.0
                };
                let pontos = vec![
                    pos2(c.x - r, c.y - s * r * 0.5),
                    pos2(c.x + r, c.y - s * r * 0.5),
                    pos2(c.x, c.y + s * r * 0.7),
                ];
                ui.painter()
                    .add(egui::Shape::convex_polygon(pontos, cor, Stroke::NONE));
            }
            Icone::Remover => {
                let traco = Stroke::new(
                    1.8,
                    if habilitado && resp.hovered() {
                        theme::LIVE
                    } else {
                        cor
                    },
                );
                ui.painter()
                    .line_segment([c + vec2(-r, -r), c + vec2(r, r)], traco);
                ui.painter()
                    .line_segment([c + vec2(-r, r), c + vec2(r, -r)], traco);
            }
        }
    }
    if habilitado {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Bolinha que marca a tela no ar.
pub fn no_ar(ui: &mut Ui, aceso: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    let cor = if aceso { theme::ACCENT } else { theme::FIELD };
    ui.painter().circle_filled(rect.center(), 4.5, cor);
}
