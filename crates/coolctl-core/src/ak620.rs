//! Display do DeepCool AK620 DIGITAL (USB 3633:0002), escrito cru no hidraw.
//!
//! Report 0x10 de 64 bytes: `[1]` modo (170 init, 19 °C, 35 °F, 76 %), `[2]` barra 1..10,
//! `[3..=5]` centena/dezena/unidade, `[6]` alarme. Referência:
//! github.com/Nortank12/deepcool-digital-linux (src/devices/ak_series.rs).

use crate::config::Unidade;
use crate::rodizio::Quadro;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;

const HID_ID: &str = "00003633:00000002";
const INIT: u8 = 170;

pub struct Ak620 {
    arquivo: File,
    pub caminho: PathBuf,
}

/// Procura o hidraw do AK620 pelo `HID_ID` do uevent.
pub fn localizar() -> Option<PathBuf> {
    fs::read_dir("/sys/class/hidraw")
        .ok()?
        .flatten()
        .find_map(|e| {
            let uevent = fs::read_to_string(e.path().join("device/uevent")).ok()?;
            uevent
                .to_uppercase()
                .contains(HID_ID)
                .then(|| PathBuf::from("/dev").join(e.file_name()))
        })
}

impl Ak620 {
    pub fn abrir() -> io::Result<Ak620> {
        let caminho = localizar().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "AK620 não encontrado no USB")
        })?;
        let arquivo = OpenOptions::new().write(true).open(&caminho)?;
        let mut ak = Ak620 { arquivo, caminho };
        let mut init = [0u8; 64];
        init[0] = 0x10;
        init[1] = INIT;
        ak.arquivo.write_all(&init)?;
        Ok(ak)
    }

    pub fn mostrar(&mut self, q: &Quadro) -> io::Result<()> {
        self.arquivo.write_all(&pacote(q))
    }
}

pub fn pacote(q: &Quadro) -> [u8; 64] {
    let mut d = [0u8; 64];
    let v = q.valor.min(999);
    d[0] = 0x10;
    d[1] = match q.unidade {
        Unidade::Celsius => 19,
        Unidade::Fahrenheit => 35,
        Unidade::Porcento => 76,
    };
    d[2] = q.barra.clamp(1, 10);
    d[3] = (v / 100) as u8;
    d[4] = (v % 100 / 10) as u8;
    d[5] = (v % 10) as u8;
    d[6] = q.alarme as u8;
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pacote_de_temperatura() {
        let q = Quadro {
            unidade: Unidade::Celsius,
            valor: 51,
            barra: 9,
            alarme: false,
        };
        assert_eq!(&pacote(&q)[..7], &[0x10, 0x13, 9, 0, 5, 1, 0]);
    }
}
