use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

pub enum Event {
    Started(&'static str),
    Message(String),
    Finished(&'static str),
}

pub type Link = Box<dyn Step>;
pub type Sink = Arc<dyn Fn(&Event) + Send + Sync>;
pub type StepFuture<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;
pub type Factory = fn(Option<Link>) -> Link;

pub struct Base {
    next: Option<Link>,
    sinks: Vec<Sink>,
}

impl Base {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            next,
            sinks: Vec::new(),
        }
    }

    pub fn notify(&self, event: Event) {
        for sink in &self.sinks {
            sink(&event);
        }
    }

    pub fn next_mut(&mut self) -> Option<&mut (dyn Step + 'static)> {
        self.next.as_deref_mut()
    }
}

pub trait Step: Send {
    fn base(&self) -> &Base;
    fn base_mut(&mut self) -> &mut Base;

    fn name(&self) -> &'static str;
    fn exec(&mut self) -> StepFuture<'_>;

    fn subscribe_callback(&mut self, synk: &Sink) {
        self.base_mut().sinks.push(synk.clone());

        if let Some(next) = self.base_mut().next_mut() {
            next.subscribe_callback(synk);
        }
    }

    fn notify(&self, event: Event) {
        self.base().notify(event);
    }
}

/// Steps take the tail of the chain, so fold from the back while the slice
/// still reads in execution order.
pub fn chain(factories: &[Factory]) -> Link {
    factories
        .iter()
        .rev()
        .fold(None, |next, make| Some(make(next)))
        .expect("a workflow has at least one step")
}

pub fn run_chain(step: &mut dyn Step) -> StepFuture<'_> {
    Box::pin(async move {
        step.notify(Event::Started(step.name()));
        step.exec().await?;
        step.notify(Event::Finished(step.name()));

        match step.base_mut().next_mut() {
            Some(next) => run_chain(next).await,
            None => Ok(()),
        }
    })
}
