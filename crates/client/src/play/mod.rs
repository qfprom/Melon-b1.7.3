//! The running game behind the shell: single player on the core, and servers over the network.

pub mod events;
pub mod hands;
pub mod local;
pub mod records;
pub mod remote;
pub mod source;

use crate::options::Options;
use crate::plug::{Loader, SessionFactory, StartRequest};
use records::SharedRecords;
use std::path::PathBuf;

/// The way each block face looks, by face number.
pub const FACES: [(i32, i32, i32); 6] = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)];

/// How many chunks away from the player are loaded: as far as the renderer looks, and one more so that
/// the outermost ones have neighbours.
pub fn load_radius(options: &Options) -> i32 {
    let blocks = (64 << (3 - options.render_distance.clamp(0, 3))).min(400);
    (blocks / 16 + 1) / 2 + 1
}

/// Item the middle button looks for when it points at a block.
pub fn picked_item(block: u8) -> i16 {
    match block {
        2 => 3,
        43 => 44,
        7 => 1,
        id => id.into(),
    }
}

/// Starts games.
pub struct Worlds {
    pub saves: PathBuf,
    pub records: SharedRecords,
}

impl SessionFactory for Worlds {
    fn start(&mut self, request: &StartRequest, username: &str) -> Box<dyn Loader> {
        match request {
            StartRequest::Local { folder, name, seed } => Box::new(local::LocalLoader::start(
                self.saves.clone(), folder.clone(), name.clone(), *seed, username, self.records.clone(),
            )),
            StartRequest::Remote { host, port } => Box::new(remote::RemoteLoader::start(host, *port, username, self.records.clone())),
        }
    }

    fn save_stats(&mut self) {
        self.records.borrow_mut().save();
    }
}
