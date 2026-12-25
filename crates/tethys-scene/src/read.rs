//! Leitor dos bytes do esqueleto: números em big-endian, inteiros de tamanho variável (7 bits por
//! byte) e textos numa tabela.

use crate::{bad, Result};

pub struct Reader<'a> {
    b: &'a [u8],
    at: usize,
    pub strings: Vec<String>,
}

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Self {
        Self { b, at: 0, strings: vec![] }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        match self.at.checked_add(n).and_then(|end| self.b.get(self.at..end)) {
            Some(s) => {
                self.at += n;
                Ok(s)
            }
            None => bad(format!("arquivo acaba antes da hora (byte {})", self.at)),
        }
    }

    pub fn skip(&mut self, n: usize) -> Result<()> {
        self.take(n).map(|_| ())
    }

    pub fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn bool(&mut self) -> Result<bool> {
        Ok(self.byte()? != 0)
    }

    pub fn short(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn int(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn float(&mut self) -> Result<f32> {
        let v = f32::from_bits(self.int()?);
        if v.is_finite() { Ok(v) } else { bad(format!("número inválido (byte {})", self.at)) }
    }

    pub fn floats<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.float()?;
        }
        Ok(out)
    }

    /// Inteiro de tamanho variável.
    pub fn var(&mut self) -> Result<usize> {
        let mut v = 0u32;
        for k in 0..5 {
            let b = self.byte()?;
            v |= ((b & 0x7f) as u32) << (7 * k);
            if b & 0x80 == 0 {
                return Ok(v as usize);
            }
        }
        Ok(v as usize)
    }

    /// Quantidade de itens que vêm a seguir: cada um ocupa ao menos `min` bytes, então um número
    /// maior do que o arquivo comporta já é erro aqui (e não vira uma reserva gigante de memória).
    pub fn count(&mut self, min: usize) -> Result<usize> {
        let n = self.var()?;
        if n.saturating_mul(min.max(1)) > self.b.len() - self.at {
            return bad(format!("quantidade impossível: {n} (byte {})", self.at));
        }
        Ok(n)
    }

    /// Índice que precisa ser menor que `n`.
    pub fn index(&mut self, n: usize, what: &str) -> Result<usize> {
        let i = self.var()?;
        if i < n { Ok(i) } else { bad(format!("{what} {i} de {n}")) }
    }

    /// Texto escrito no lugar.
    pub fn string(&mut self) -> Result<Option<String>> {
        match self.var()? {
            0 => Ok(None),
            n => Ok(Some(String::from_utf8_lossy(self.take(n - 1)?).into_owned())),
        }
    }

    /// Texto da tabela (0 = nenhum).
    pub fn string_ref(&mut self) -> Result<Option<String>> {
        match self.var()? {
            0 => Ok(None),
            i => match self.strings.get(i - 1) {
                Some(s) => Ok(Some(s.clone())),
                None => bad(format!("texto {i} fora da tabela")),
            },
        }
    }

    /// Cor em 4 bytes (r, g, b, a) → 0–1.
    pub fn color(&mut self) -> Result<[f32; 4]> {
        let b = self.take(4)?;
        Ok([b[0], b[1], b[2], b[3]].map(|c| c as f32 / 255.0))
    }

    pub fn unit(&mut self) -> Result<f32> {
        Ok(self.byte()? as f32 / 255.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inteiros_variaveis_e_textos() {
        let mut r = Reader::new(&[0x7f, 0x80, 0x01, 0x03, b'o', b'i', 0x00]);
        assert_eq!(r.var().unwrap(), 127);
        assert_eq!(r.var().unwrap(), 128);
        assert_eq!(r.string().unwrap().as_deref(), Some("oi"));
        assert_eq!(r.string().unwrap(), None);
        assert!(r.byte().is_err());
    }

    #[test]
    fn quantidade_maior_que_o_arquivo_e_erro() {
        assert!(Reader::new(&[0xff, 0xff, 0x7f, 0, 0]).count(4).is_err());
    }
}
