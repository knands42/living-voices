mod comfy_orchestrator;
mod fetch_source;
mod fetch_python;
mod create_venv;
mod assert_installed;

trait Step {
    fn new(step: Option<Step>) -> Self;
    fn exec(&self);
    fn next(&self) -> Option<Self>;
}


struct StepBase {
    steps: [Step]
}

impl StepBase {
    fn subscribe(step: Step) {
    }
}