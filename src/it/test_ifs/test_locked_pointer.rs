use crate::client::Client;
use crate::fixed::Fixed;
use crate::it::test_error::TestErrorError;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ZwpLockedPointerV1Id;
use crate::wire::zwp_locked_pointer_v1::*;
use std::rc::Rc;

pub struct TestLockedPointer {
    pub id: ZwpLockedPointerV1Id,
    pub client: Rc<Client>,
    pub locked: TEEH<Locked>,
    pub unlocked: TEEH<Unlocked>,
}

impl TestLockedPointer {
    pub fn destroy(&self) {
        self.client.send_zwp_locked_pointer_v1_destroy(self.id);
    }

    pub fn set_cursor_position_hint(&self, x: Fixed, y: Fixed) {
        self.client
            .send_zwp_locked_pointer_v1_set_cursor_position_hint(self.id, x, y);
    }
}

synthetic_event_handler!(TestLockedPointer);

impl ZwpLockedPointerV1EventHandler for TestLockedPointer {
    type Error = TestErrorError;

    fn locked(&self, ev: Locked, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.locked.push(ev);
        Ok(())
    }

    fn unlocked(&self, ev: Unlocked, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.unlocked.push(ev);
        Ok(())
    }
}
