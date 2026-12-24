//! Entity models: none.

use crate::options::Options;
use crate::plug::{Batch, EntityModels, HandAction, Session, WorldFrame};

pub struct NoModels;

impl EntityModels for NoModels {
    fn draw(&mut self, _: &WorldFrame, _: &Options, _: &mut Vec<Batch>) {}
    fn hand(&mut self, _: HandAction) {}
    fn tick(&mut self, _: &dyn Session) {}
}
