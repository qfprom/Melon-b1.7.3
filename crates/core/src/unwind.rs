//! Keeping things whole when the game panics, so that the world can still be saved.

use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

/// Run `body`, then `after`, which puts back what was taken out for `body`. `after` also runs when `body` panics.
/// The panic goes on after that.
pub fn finally<T: ?Sized, R>(on: &mut T, body: impl FnOnce(&mut T) -> R, after: impl FnOnce(&mut T)) -> R {
    let result = catch_unwind(AssertUnwindSafe(|| body(on)));
    after(on);
    result.unwrap_or_else(|panic| resume_unwind(panic))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    #[test]
    fn a_panic_leaves_the_entity_in_the_world() {
        let mut world = World::with_seed(1);
        let id = world.spawn_entity(crate::entity::new_player("A"));
        world.with_entity(id, |e, _| e.living.health = 7);
        let result = catch_unwind(AssertUnwindSafe(|| world.with_entity(id, |_, _| panic!("on purpose"))));
        assert!(result.is_err());
        assert_eq!(world.entity(id).map(|e| (e.is_player(), e.living.health)), Some((true, 7)));
    }
}
