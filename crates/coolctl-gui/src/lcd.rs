//! Prévia do display do AK620: 3 dígitos de 7 segmentos, unidade e barra de 10 segmentos.

use crate::theme;
use coolctl_core::{Quadro, Unidade};
use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense, Ui};

const ACESO: Color32 = Color32::from_rgb(0xf2, 0xf6, 0xff);
const APAGADO: Color32 = Color32::from_rgb(0x2a, 0x2e, 0x34);
const FUNDO: Color32 = Color32::from_rgb(0x0b, 0x0c, 0x0e);

/// Segmentos a..g de cada dígito (bit 0 = a).
const DIGITOS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];

pub fn mostrar(ui: &mut Ui, quadro: Option<&Quadro>) {
    let largura = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(largura, largura * 0.52), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 14.0, FUNDO);

    // alarme pisca 2x por segundo, como no aparelho
    let piscando = quadro.is_some_and(|q| q.alarme) && (ui.input(|i| i.time) * 2.0) as i64 % 2 == 0;
    if quadro.is_some_and(|q| q.alarme) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
    }

    let area = rect.shrink(rect.width() * 0.07);
    let alto = area.height() * 0.72;
    let larg_dig = alto * 0.55;
    let espaco = larg_dig * 0.28;
    for i in 0..3 {
        let x = area.left() + i as f32 * (larg_dig + espaco);
        let r = Rect::from_min_size(pos2(x, area.top()), vec2(larg_dig, alto));
        let segs = match quadro {
            Some(q) if !piscando => digito(q.valor, i),
            _ => 0,
        };
        desenhar_digito(&p, r, segs);
    }

    // unidades à direita dos dígitos
    let x_un = area.left() + 3.0 * (larg_dig + espaco);
    let unidades = [
        (Unidade::Celsius, "°C"),
        (Unidade::Fahrenheit, "°F"),
        (Unidade::Porcento, "%"),
    ];
    for (n, (u, txt)) in unidades.iter().enumerate() {
        let on = quadro.is_some_and(|q| q.unidade == *u) && !piscando;
        p.text(
            pos2(x_un, area.top() + n as f32 * alto / 3.0),
            egui::Align2::LEFT_TOP,
            txt,
            egui::FontId::proportional(alto * 0.24),
            if on { ACESO } else { APAGADO },
        );
    }

    // barra de 10 segmentos
    let y = area.bottom() - area.height() * 0.13;
    let total = area.width();
    let w = total / 10.0;
    for s in 0..10u8 {
        let on = quadro.is_some_and(|q| s < q.barra);
        let r = Rect::from_min_size(
            pos2(area.left() + s as f32 * w, y),
            vec2(w * 0.8, area.height() * 0.11),
        );
        let cor = if !on {
            APAGADO
        } else if s >= 8 {
            theme::LIVE
        } else if s >= 6 {
            theme::WARN
        } else {
            theme::ACCENT
        };
        p.rect_filled(r, 3.0, cor);
    }
}

/// Segmentos do dígito `pos` (0 = centena); zero à esquerda fica apagado.
fn digito(valor: u16, pos: usize) -> u8 {
    let d = [valor / 100, valor / 10 % 10, valor % 10][pos] as usize;
    let zero_a_esquerda = (pos == 0 && valor < 100) || (pos == 1 && valor < 10);
    if zero_a_esquerda {
        0
    } else {
        DIGITOS[d]
    }
}

fn desenhar_digito(p: &egui::Painter, r: Rect, segs: u8) {
    let t = r.width() * 0.17;
    let (l, rr, top, bot) = (r.left(), r.right(), r.top(), r.bottom());
    let meio = r.center().y;
    let horiz = |y: f32| Rect::from_min_max(pos2(l + t, y - t / 2.0), pos2(rr - t, y + t / 2.0));
    let vert = |x: f32, y0: f32, y1: f32| {
        Rect::from_min_max(
            pos2(x - t / 2.0, y0 + t * 0.6),
            pos2(x + t / 2.0, y1 - t * 0.6),
        )
    };
    let x_esq = l + t / 2.0;
    let x_dir = rr - t / 2.0;
    let segmentos = [
        horiz(top + t / 2.0),   // a
        vert(x_dir, top, meio), // b
        vert(x_dir, meio, bot), // c
        horiz(bot - t / 2.0),   // d
        vert(x_esq, meio, bot), // e
        vert(x_esq, top, meio), // f
        horiz(meio),            // g
    ];
    for (i, s) in segmentos.iter().enumerate() {
        let cor = if segs & (1 << i) != 0 { ACESO } else { APAGADO };
        p.rect_filled(*s, t / 2.0, cor);
    }
}
