//! O mapa do recorte: onde cada pedaço da arte está na folha (e se foi girado para caber).

use crate::{bad, Result};
use std::collections::HashMap;

/// Um pedaço da folha, em px da página declarada.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Margem transparente cortada: à esquerda e embaixo, e o tamanho antes do corte.
    pub ox: f32,
    pub oy: f32,
    pub ow: f32,
    pub oh: f32,
    /// Giro na folha (0, 90, 180, 270).
    pub turn: u32,
}

#[derive(Debug, Default)]
pub struct Atlas {
    /// Tamanho declarado da folha (a imagem publicada pode ser menor, na mesma proporção). Com mais de uma
    /// página, é o das páginas empilhadas, a primeira em cima.
    pub page: (f32, f32),
    /// O arquivo de cada página, na ordem da pilha.
    pub pages: Vec<String>,
    pub regions: HashMap<String, Region>,
}

impl Region {
    /// Coordenada na arte original (0–1, y para baixo) → coordenada na folha (0–1).
    pub fn map(&self, page: (f32, f32), u: f32, v: f32) -> (f32, f32) {
        let qx = u * self.ow - self.ox;
        let qy = v * self.oh - (self.oh - self.oy - self.h);
        let (px, py) = match self.turn {
            90 => (qy, self.w - qx),
            180 => (self.w - qx, self.h - qy),
            270 => (self.h - qy, qx),
            _ => (qx, qy),
        };
        ((self.x + px) / page.0, (self.y + py) / page.1)
    }
}

impl Atlas {
    /// Lê todas as páginas como uma folha só, empilhada: quem carrega as imagens monta a mesma pilha.
    pub fn parse(text: &str) -> Result<Atlas> {
        let mut out = Atlas::default();
        let mut now: Option<(String, Region)> = None;
        let mut close = |r: Option<(String, Region)>| {
            if let Some((name, mut r)) = r {
                if r.ow == 0.0 && r.oh == 0.0 {
                    (r.ow, r.oh) = (r.w, r.h);
                }
                out.regions.insert(name, r);
            }
        };
        let mut lines = text.trim_start_matches('\u{feff}').lines().map(str::trim_end).skip_while(|l| l.trim().is_empty());
        let Some(first) = lines.next() else { return bad("recorte vazio") };
        let mut pages = vec![first.trim().to_owned()];
        // A página que está sendo lida, e a altura das que ficaram acima dela.
        let (mut page, mut above) = ((0.0, 0.0), 0.0);
        let mut width = 0.0;
        let mut turning = false;
        for line in lines {
            if line.trim().is_empty() {
                // Linha vazia separa as páginas.
                turning = now.is_some();
                continue;
            }
            if std::mem::take(&mut turning) {
                close(now.take());
                pages.push(line.trim().to_owned());
                above += page.1;
                page = (0.0, 0.0);
                continue;
            }
            let entry = line.split_once(':').map(|(k, v)| (k.trim(), v.trim()));
            let nums = |v: &str| -> Vec<f32> { v.split(',').filter_map(|n| n.trim().parse().ok()).collect() };
            match (entry, &mut now) {
                (Some(("size", v)), None) => {
                    if let [w, h] = nums(v)[..] {
                        page = (w, h);
                        if width != 0.0 && w != width {
                            return bad("páginas de larguras diferentes");
                        }
                        width = w;
                    }
                }
                (Some(("format" | "filter" | "repeat" | "pma" | "scale", _)), None) => {}
                (Some(("bounds", v)), Some((_, r))) => {
                    if let [x, y, w, h] = nums(v)[..] {
                        (r.x, r.y, r.w, r.h) = (x, y + above, w, h);
                    }
                }
                (Some(("offsets", v)), Some((_, r))) => {
                    if let [x, y, w, h] = nums(v)[..] {
                        (r.ox, r.oy, r.ow, r.oh) = (x, y, w, h);
                    }
                }
                (Some(("rotate", v)), Some((_, r))) => {
                    r.turn = match v {
                        "true" => 90,
                        "false" => 0,
                        n => n.parse().unwrap_or(0),
                    }
                }
                (Some(("index" | "split" | "pad", _)), Some(_)) => {}
                _ => close(now.replace((line.to_owned(), Region::default()))),
            }
        }
        close(now.take());
        if page.1 <= 0.0 {
            return bad("recorte sem o tamanho da página");
        }
        out.page = (width, above + page.1);
        out.pages = pages;
        if out.page.0 <= 0.0 || out.page.1 <= 0.0 {
            return bad("recorte sem o tamanho da página");
        }
        if out.regions.is_empty() {
            return bad("recorte sem pedaços");
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "folha.webp\nsize:100,200\nfilter:Linear,Linear\nscale:0.5\nmão ←\nbounds:10,20,30,40\ncorpo\nbounds:50,60,20,10\noffsets:2,3,24,16\nrotate:90\n";

    #[test]
    fn le_paginas_pedacos_e_giro() {
        let a = Atlas::parse(T).unwrap();
        assert_eq!(a.page, (100.0, 200.0));
        assert_eq!(a.regions["mão ←"], Region { x: 10.0, y: 20.0, w: 30.0, h: 40.0, ow: 30.0, oh: 40.0, ..Default::default() });
        assert_eq!(a.regions["corpo"].turn, 90);
    }

    #[test]
    fn canto_do_pedaco_cai_no_canto_da_folha() {
        let a = Atlas::parse(T).unwrap();
        assert_eq!(a.regions["mão ←"].map(a.page, 0.0, 0.0), (0.1, 0.1));
        assert_eq!(a.regions["mão ←"].map(a.page, 1.0, 1.0), (0.4, 0.3));
        // Girado: a esquerda da arte vai para baixo na folha.
        let r = a.regions["corpo"];
        let (u, v) = r.map(a.page, 2.0 / 24.0, (16.0 - 3.0 - 10.0) / 16.0);
        assert!((u - 0.5).abs() < 1e-6 && (v - 80.0 / 200.0).abs() < 1e-6, "{u} {v}");
    }

    #[test]
    fn a_segunda_pagina_fica_embaixo_da_primeira() {
        let a = Atlas::parse(&format!("{T}\nfolha_2.webp\nsize:100,50\nfilter:Linear,Linear\npé\nbounds:5,6,7,8\n")).unwrap();
        assert_eq!((a.page, a.pages.len()), ((100.0, 250.0), 2));
        assert_eq!(a.pages[1], "folha_2.webp");
        assert_eq!((a.regions["corpo"].y, a.regions["pé"].y), (60.0, 206.0));
        // Sem a mesma largura não há pilha.
        assert!(Atlas::parse(&format!("{T}\nb.webp\nsize:90,50\npé\nbounds:5,6,7,8\n")).is_err());
    }

    #[test]
    fn sem_tamanho_ou_vazio_e_erro() {
        assert!(Atlas::parse("").is_err());
        assert!(Atlas::parse("a.webp\nx\nbounds:0,0,1,1").is_err());
    }
}
