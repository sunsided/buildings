//! Work that takes longer than a frame, one order at a time: on a thread, or in the browser, whose
//! build has none, right in the frame that asks for the result.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{Receiver, Sender, channel};

/// Turns orders into results.
#[cfg(not(target_arch = "wasm32"))]
pub(super) struct Worker<O, R> {
    /// To the thread, which ends when this is dropped.
    orders: Sender<O>,
    /// From the thread.
    results: Receiver<R>,
    /// It has an order whose result nobody has got yet.
    busy: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl<O: Send + 'static, R: Send + 'static> Worker<O, R> {
    /// Start one that does `work`.
    ///
    /// # Panics
    ///
    /// If the system has no threads left.
    pub fn new(name: &str, mut work: impl FnMut(O) -> R + Send + 'static) -> Self {
        let (orders, inbox) = channel();
        let (outbox, results) = channel();
        std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                for order in inbox {
                    if outbox.send(work(order)).is_err() {
                        return;
                    }
                }
            })
            .expect("a thread for the city");

        Self {
            orders,
            results,
            busy: false,
        }
    }

    /// Begin with `order`.
    ///
    /// # Panics
    ///
    /// If the last one made the thread panic.
    pub fn begin(&mut self, order: O) {
        self.orders.send(order).expect("a thread for the city");
        self.busy = true;
    }

    /// The result, once it is there.
    pub fn finished(&mut self) -> Option<R> {
        let result = self.results.try_recv().ok()?;
        self.busy = false;

        Some(result)
    }
}

/// Turns orders into results.
#[cfg(target_arch = "wasm32")]
pub(super) struct Worker<O, R> {
    /// What it does.
    work: Box<dyn FnMut(O) -> R>,
    /// What it has to do next.
    order: Option<O>,
}

#[cfg(target_arch = "wasm32")]
impl<O, R> Worker<O, R> {
    /// One that does `work`.
    pub fn new(_name: &str, work: impl FnMut(O) -> R + 'static) -> Self {
        Self {
            work: Box::new(work),
            order: None,
        }
    }

    /// Note `order`.
    pub fn begin(&mut self, order: O) {
        self.order = Some(order);
    }

    /// Do what was ordered, if anything.
    pub fn finished(&mut self) -> Option<R> {
        self.order.take().map(&mut self.work)
    }
}

impl<O, R> Worker<O, R> {
    /// Whether it has an order whose result nobody has got yet.
    pub const fn is_busy(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.busy;
        #[cfg(target_arch = "wasm32")]
        return self.order.is_some();
    }
}
