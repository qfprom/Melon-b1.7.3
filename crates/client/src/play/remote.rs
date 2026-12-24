//! placeholder
use super::records::SharedRecords;
use crate::plug::*;
pub struct RemoteLoader;
impl RemoteLoader { pub fn start(_: &str, _: u16, _: &str, _: SharedRecords) -> Self { Self } }
impl Loader for RemoteLoader {
    fn poll(&mut self) -> LoadStep { LoadStep::Failed { title: "connect.failed".into(), reason: "not ready".into() } }
}
