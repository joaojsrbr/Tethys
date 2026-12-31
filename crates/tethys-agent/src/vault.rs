//! A chave no Gerenciador de Credenciais do Windows, uma entrada por provedor. É o único lugar dela:
//! `conta.db` é exportado pela pessoa e `app.ron` é texto aberto.

use crate::{Fault, Provider, Secret};
use keyring::{Entry, Error};

/// O nome sob o qual as entradas aparecem no Windows.
const SERVICE: &str = "TETHYS";

fn entry(service: &str, p: Provider) -> Result<Entry, Fault> {
    Entry::new(service, p.slug()).map_err(|_| Fault::Vault)
}

/// A chave guardada; `Ok(None)` quando não há.
pub fn get(p: Provider) -> Result<Option<Secret>, Fault> {
    read(SERVICE, p)
}

pub fn set(p: Provider, key: &Secret) -> Result<(), Fault> {
    write(SERVICE, p, key)
}

/// Apaga a chave. Já não haver nenhuma também serve.
pub fn forget(p: Provider) -> Result<(), Fault> {
    erase(SERVICE, p)
}

fn read(service: &str, p: Provider) -> Result<Option<Secret>, Fault> {
    match entry(service, p)?.get_password() {
        Ok(s) => Ok(Secret::new(&s)),
        Err(Error::NoEntry) => Ok(None),
        // O erro do cofre pode trazer os bytes guardados: não sai daqui.
        Err(_) => Err(Fault::Vault),
    }
}

fn write(service: &str, p: Provider, key: &Secret) -> Result<(), Fault> {
    entry(service, p)?.set_password(key.expose()).map_err(|_| Fault::Vault)
}

fn erase(service: &str, p: Provider) -> Result<(), Fault> {
    match entry(service, p)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(_) => Err(Fault::Vault),
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn guarda_le_e_apaga_no_cofre() {
        // Entrada só do teste: nunca toca na chave de verdade.
        let service = format!("TETHYS-teste-{}", std::process::id());
        let p = Provider::OpenRouter;
        assert_eq!(read(&service, p), Ok(None));
        let key = Secret::new("chave-falsa-de-teste").unwrap();
        write(&service, p, &key).unwrap();
        let back = read(&service, p);
        let gone = erase(&service, p);
        assert_eq!(back, Ok(Some(key)));
        assert_eq!(gone, Ok(()));
        assert_eq!(read(&service, p), Ok(None));
        assert_eq!(erase(&service, p), Ok(()), "apagar duas vezes não é erro");
    }
}
