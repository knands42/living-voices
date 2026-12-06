use crate::chain::{Base, Link, Step, StepFuture};
use crate::release::stage;

/// The one step both release workflows start with: build the app and lay the
/// payload out in `dist/`. Everything after it reads from there.
pub struct PrepareStep {
    base: Base,
}

impl PrepareStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for PrepareStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "prepare"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { stage().map(|_| ()) })
    }
}
