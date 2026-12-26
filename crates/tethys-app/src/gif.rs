//! Grava um GIF que repete para sempre, para uma animação com fundo que quase não muda.
//!
//! Duas escolhas o deixam leve e sem tremer:
//! - **uma paleta só** para a volta inteira ([`palette`]): com uma por quadro, as cores piscam;
//! - em cada quadro, **só os pontos que mudaram de verdade**; o resto fica transparente e quase não pesa.
//!
//! A imagem pode ser dada aos pedaços ([`Gif::rows`]): na web não há outra thread, e um quadro inteiro de
//! uma vez travaria a página.

/// O índice que quer dizer "igual ao que já está na tela".
const CLEAR: u8 = 255;
/// Quanto um ponto precisa mudar para ser gravado de novo (soma dos quadrados, com o verde pesando mais).
const KEEP: i32 = 420;
/// Força do pontilhado que esconde os degraus da paleta.
const GRAIN: f32 = 7.0;
const BAYER: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];

pub struct Gif {
    size: [usize; 2],
    /// Centésimos de segundo por quadro.
    pace: u16,
    colors: Vec<[u8; 3]>,
    /// Cor de 6 bits por canal → posição na paleta + 1 (0 = ainda não procurada).
    near: Vec<u16>,
    /// O que está na tela depois do último quadro.
    shown: Vec<u8>,
    frame: Vec<u8>,
    /// Linhas do quadro atual já prontas.
    row: usize,
    /// Onde houve mudança: esquerda, topo, direita e pé (os dois últimos, de fora).
    dirty: [usize; 4],
    first: bool,
    out: gif::Encoder<Vec<u8>>,
}

impl Gif {
    pub fn new(size: [usize; 2], pace: u16, colors: Vec<[u8; 3]>) -> Result<Gif, String> {
        let mut global: Vec<u8> = colors.iter().flatten().copied().collect();
        global.resize(256 * 3, 0);
        let side = |v: usize| u16::try_from(v).map_err(|_| "imagem grande demais para um GIF".to_owned());
        let mut out = gif::Encoder::new(Vec::new(), side(size[0])?, side(size[1])?, &global).map_err(|e| e.to_string())?;
        out.set_repeat(gif::Repeat::Infinite).map_err(|e| e.to_string())?;
        let n = size[0] * size[1];
        Ok(Gif { size, pace, colors, near: vec![0; 1 << 18], shown: vec![CLEAR; n], frame: vec![CLEAR; n], row: 0, dirty: [size[0], size[1], 0, 0], first: true, out })
    }

    /// Bytes gravados até aqui.
    pub fn len(&self) -> usize {
        self.out.get_ref().len()
    }

    /// Prepara mais `n` linhas do quadro `rgba` e devolve `true` quando ele acabou e foi gravado.
    pub fn rows(&mut self, rgba: &[u8], n: usize) -> Result<bool, String> {
        let [w, h] = self.size;
        let end = (self.row + n).min(h);
        for y in self.row..end {
            for x in 0..w {
                let i = y * w + x;
                let px = &rgba[i * 4..i * 4 + 3];
                let was = self.shown[i];
                if was != CLEAR {
                    let c = self.colors[was as usize];
                    let d = |k: usize| px[k] as i32 - c[k] as i32;
                    let (r, g, b) = (d(0), d(1), d(2));
                    if 2 * r * r + 4 * g * g + 3 * b * b < KEEP {
                        self.frame[i] = CLEAR;
                        continue;
                    }
                }
                let grain = (BAYER[(y & 3) * 4 + (x & 3)] / 16.0 - 0.47) * GRAIN;
                let c = nearest(&mut self.near, &self.colors, [0, 1, 2].map(|k| (px[k] as f32 + grain).clamp(0.0, 255.0) as u8));
                if c == was {
                    self.frame[i] = CLEAR;
                    continue;
                }
                self.frame[i] = c;
                self.shown[i] = c;
                let d = &mut self.dirty;
                *d = [d[0].min(x), d[1].min(y), d[2].max(x + 1), d[3].max(y + 1)];
            }
        }
        self.row = end;
        if end < h {
            return Ok(false);
        }
        self.write()?;
        Ok(true)
    }

    /// Grava o quadro pronto: só o retângulo em que algo mudou.
    fn write(&mut self) -> Result<(), String> {
        let w = self.size[0];
        let [x0, y0, x1, y1] = if self.dirty[2] == 0 { [0, 0, 1, 1] } else { self.dirty };
        let part: Vec<u8> = (y0..y1).flat_map(|y| self.frame[y * w + x0..y * w + x1].iter().copied()).collect();
        let f = gif::Frame {
            delay: self.pace,
            dispose: gif::DisposalMethod::Keep,
            transparent: (!self.first).then_some(CLEAR),
            left: x0 as u16,
            top: y0 as u16,
            width: (x1 - x0) as u16,
            height: (y1 - y0) as u16,
            buffer: part.into(),
            ..Default::default()
        };
        self.out.write_frame(&f).map_err(|e| e.to_string())?;
        self.first = false;
        self.row = 0;
        self.dirty = [self.size[0], self.size[1], 0, 0];
        Ok(())
    }

    pub fn finish(self) -> Result<Vec<u8>, String> {
        self.out.into_inner().map_err(|e| e.to_string())
    }
}

/// A cor da paleta mais parecida aos olhos (a diferença de vermelho e azul pesa conforme o tom).
fn nearest(near: &mut [u16], colors: &[[u8; 3]], [r, g, b]: [u8; 3]) -> u8 {
    let key = ((r as usize >> 2) << 12) | ((g as usize >> 2) << 6) | (b as usize >> 2);
    if near[key] > 0 {
        return (near[key] - 1) as u8;
    }
    let dist = |c: &[u8; 3]| {
        let (dr, dg, db) = (r as i32 - c[0] as i32, g as i32 - c[1] as i32, b as i32 - c[2] as i32);
        let mid = (r as i32 + c[0] as i32) >> 1;
        (((512 + mid) * dr * dr) >> 8) + 4 * dg * dg + (((767 - mid) * db * db) >> 8)
    };
    let best = colors.iter().enumerate().min_by_key(|(_, c)| dist(c)).map_or(0, |(i, _)| i);
    near[key] = best as u16 + 1;
    best as u8
}

// ---------------------------------------------------------------------------
// Paleta
// ---------------------------------------------------------------------------

/// Um grupo de cores parecidas.
#[derive(Clone, Copy, Default)]
struct Bin {
    c: [f64; 3],
    n: f64,
    /// O grupo mais barato de juntar a este, e quanto custa.
    near: usize,
    cost: f64,
    next: usize,
    prev: usize,
    /// Quando o vizinho foi procurado, e quando este grupo mudou (`GONE` = foi juntado a outro).
    seen: usize,
    changed: usize,
}

const GONE: usize = usize::MAX;

/// Procura o vizinho mais barato de `i` entre os que vêm depois dele.
fn seek(bins: &mut [Bin], i: usize) {
    let me = bins[i];
    let (mut best, mut near) = (f64::INFINITY, 0);
    let mut j = me.next;
    while j != 0 {
        let b = &bins[j];
        let w = me.n * b.n / (me.n + b.n);
        let mut cost = 0.0;
        for k in 0..3 {
            cost += w * (b.c[k] - me.c[k]).powi(2);
            if cost >= best {
                break;
            }
        }
        if cost < best {
            (best, near) = (cost, j);
        }
        j = b.next;
    }
    (bins[i].cost, bins[i].near) = (best, near);
}

/// Até `max` cores que representam `rgba`: junta, aos pares, os grupos mais parecidos (o método
/// "pairwise nearest neighbor", como no gifenc). A quantidade entra pela raiz: um detalhe pequeno e vivo
/// não some diante de um fundo enorme.
pub fn palette(rgba: &[u8], max: usize) -> Vec<[u8; 3]> {
    let mut grid = vec![Bin::default(); 1 << 15];
    for p in rgba.as_chunks::<4>().0 {
        let b = &mut grid[((p[0] as usize >> 3) << 10) | ((p[1] as usize >> 3) << 5) | (p[2] as usize >> 3)];
        for k in 0..3 {
            b.c[k] += p[k] as f64;
        }
        b.n += 1.0;
    }
    let mut bins: Vec<Bin> = grid.into_iter().filter(|b| b.n > 0.0).map(|b| Bin { c: b.c.map(|v| v / b.n), n: b.n.sqrt(), ..b }).collect();
    let len = bins.len();
    if len == 0 {
        return vec![[0; 3]];
    }
    for (i, b) in bins.iter_mut().enumerate() {
        b.next = if i + 1 < len { i + 1 } else { 0 };
        b.prev = i.saturating_sub(1);
    }
    // Um monte com o par mais barato no topo (a posição 0 não é usada).
    let mut heap = vec![0usize];
    for i in 0..len {
        seek(&mut bins, i);
        heap.push(i);
        let mut at = heap.len() - 1;
        while at > 1 && bins[heap[at / 2]].cost > bins[i].cost {
            heap[at] = heap[at / 2];
            at /= 2;
        }
        heap[at] = i;
    }
    let mut turn = 0;
    while turn + max < len {
        let top = loop {
            let mut i = heap[1];
            let b = bins[i];
            if b.changed != GONE && b.seen >= b.changed && bins[b.near].changed != GONE && bins[b.near].changed <= b.seen {
                break i;
            }
            if b.changed == GONE {
                let Some(last) = heap.pop() else { break i };
                i = last;
            } else {
                seek(&mut bins, i);
                bins[i].seen = turn;
            }
            let (mut at, end) = (1, heap.len() - 1);
            while at * 2 <= end {
                let mut kid = at * 2;
                if kid < end && bins[heap[kid]].cost > bins[heap[kid + 1]].cost {
                    kid += 1;
                }
                if bins[i].cost <= bins[heap[kid]].cost {
                    break;
                }
                heap[at] = heap[kid];
                at = kid;
            }
            heap[at] = i;
        };
        let near = bins[top].near;
        let (a, b) = (bins[top], bins[near]);
        turn += 1;
        let t = &mut bins[top];
        t.c = [0, 1, 2].map(|k| (a.n * a.c[k] + b.n * b.c[k]) / (a.n + b.n));
        t.n += b.n;
        t.changed = turn;
        bins[b.prev].next = b.next;
        bins[b.next].prev = b.prev;
        bins[near].changed = GONE;
    }
    let mut out: Vec<[u8; 3]> = vec![];
    let mut i = 0;
    loop {
        let c = bins[i].c.map(|v| v.round().clamp(0.0, 255.0) as u8);
        if !out.contains(&c) {
            out.push(c);
        }
        i = bins[i].next;
        if i == 0 {
            return out;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um fundo em degradê com um quadrado claro que anda.
    fn picture(w: usize, h: usize, at: usize) -> Vec<u8> {
        (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                if (at..at + 6).contains(&x) && (4..10).contains(&y) { [250, 240, 200, 255] } else { [(x * 3) as u8, (y * 4) as u8, 60, 255] }
            })
            .collect()
    }

    fn write(frames: &[Vec<u8>], size: [usize; 2], step: usize) -> Vec<u8> {
        let mut g = Gif::new(size, 5, palette(&frames[0], 255)).unwrap();
        for f in frames {
            while !g.rows(f, step).unwrap() {}
        }
        g.finish().unwrap()
    }

    #[test]
    fn o_gif_abre_e_mostra_o_que_foi_gravado() {
        let size = [64, 40];
        let frames: Vec<_> = [0, 10, 20].map(|x| picture(64, 40, x)).into();
        let file = write(&frames, size, 7);
        let mut o = gif::DecodeOptions::new();
        o.set_color_output(gif::ColorOutput::RGBA);
        let mut d = o.read_info(&file[..]).unwrap();
        let mut screen = vec![0u8; 64 * 40 * 4];
        let mut n = 0;
        while let Some(f) = d.read_next_frame().unwrap() {
            assert_eq!(f.delay, 5);
            for y in 0..f.height as usize {
                for x in 0..f.width as usize {
                    let s = (y * f.width as usize + x) * 4;
                    if f.buffer[s + 3] > 0 {
                        let t = ((y + f.top as usize) * 64 + x + f.left as usize) * 4;
                        screen[t..t + 4].copy_from_slice(&f.buffer[s..s + 4]);
                    }
                }
            }
            let far = screen.iter().zip(&frames[n]).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            assert!(far < 24, "quadro {n} saiu {far} longe do pedido");
            // Depois do primeiro, só a faixa em que algo mudou.
            assert!(n == 0 || (f.width < 30 && f.height < 12), "quadro {n} regravou {}x{}", f.width, f.height);
            n += 1;
        }
        assert_eq!(n, 3);
        // Aos pedaços ou de uma vez, o arquivo é o mesmo.
        assert_eq!(file, write(&frames, size, 1000));
    }

    #[test]
    fn a_paleta_guarda_o_detalhe_vivo() {
        // Um milhar de cinzas e um ponto vermelho.
        let mut px: Vec<u8> = (0..4000).flat_map(|i| [(i % 200) as u8, (i % 200) as u8, (i % 200) as u8, 255]).collect();
        px.extend([230, 20, 30, 255].repeat(6));
        let p = palette(&px, 16);
        assert!(p.len() <= 16 && p.iter().any(|c| c[0] > 180 && c[1] < 80), "{p:?}");
        assert_eq!(palette(&[9, 9, 9, 255], 255), vec![[9, 9, 9]]);
    }
}
