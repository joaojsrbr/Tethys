//! Um pedido em thread própria. A tela guarda o [`Job`], consulta a cada quadro e nunca espera a rede;
//! largar o [`Job`] para o pedido.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use tokio::sync::Notify;

/// "Parar", que vale na hora mesmo com a rede em silêncio.
#[derive(Clone, Default)]
pub struct Stop(Arc<(AtomicBool, Notify)>);

impl Stop {
    pub fn stop(&self) {
        self.0 .0.store(true, Ordering::SeqCst);
        // `notify_one` guarda o aviso para quem ainda não começou a esperar.
        self.0 .1.notify_one();
    }

    pub fn stopped(&self) -> bool {
        self.0 .0.load(Ordering::SeqCst)
    }

    /// Volta quando alguém parar.
    pub async fn wait(&self) {
        while !self.stopped() {
            self.0 .1.notified().await;
        }
    }
}

pub struct Job<T> {
    rx: Receiver<T>,
    stop: Stop,
}

impl<T: Send + 'static> Job<T> {
    /// Começa `work`; `wake` acorda a tela quando ele termina.
    pub fn start<F>(wake: impl FnOnce() + Send + 'static, work: impl FnOnce(Stop) -> F + Send + 'static) -> Job<T>
    where
        F: Future<Output = T>,
    {
        let (tx, rx) = channel();
        let stop = Stop::default();
        let s = stop.clone();
        // Sem thread ou sem rede de threads, `tx` cai e a tela recebe `Gone`.
        let _ = std::thread::Builder::new().name("tethys-agente".into()).spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                let _ = tx.send(rt.block_on(work(s)));
            }
            wake();
        });
        Job { rx, stop }
    }

    pub fn poll(&self) -> Poll<T> {
        match self.rx.try_recv() {
            Ok(v) => Poll::Ready(v),
            Err(TryRecvError::Empty) => Poll::Pending,
            Err(TryRecvError::Disconnected) => Poll::Gone,
        }
    }

    /// Pede para parar; o resultado (o que já tinha chegado) ainda vem em [`Job::poll`].
    pub fn stop(&self) {
        self.stop.stop();
    }
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

pub enum Poll<T> {
    Pending,
    Ready(T),
    /// A thread acabou sem resultado.
    Gone,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait<T: Send + 'static>(j: &Job<T>) -> T {
        let t = Instant::now();
        loop {
            match j.poll() {
                Poll::Ready(v) => return v,
                Poll::Gone => panic!("a thread sumiu"),
                Poll::Pending => assert!(t.elapsed() < Duration::from_secs(5), "não terminou"),
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn parar_interrompe_uma_espera_longa() {
        let j = Job::start(|| {}, |stop| async move {
            tokio::select! {
                _ = stop.wait() => "parou",
                _ = tokio::time::sleep(Duration::from_secs(60)) => "esperou",
            }
        });
        j.stop();
        assert_eq!(wait(&j), "parou");
    }
}
