//! SWARM-STUB: no worlds until the session adapter lands.

use crate::plug::*;
use std::path::PathBuf;

pub struct Worlds {
    pub saves: PathBuf,
}

struct Nothing;

impl SessionFactory for Worlds {
    fn start(&mut self, _: &StartRequest, _: &str) -> Box<dyn Loader> {
        Box::new(Nothing)
    }
}

impl Loader for Nothing {
    fn poll(&mut self) -> LoadStep {
        LoadStep::Failed { title: "No worlds".into(), reason: "The session adapter is missing".into() }
    }
}
