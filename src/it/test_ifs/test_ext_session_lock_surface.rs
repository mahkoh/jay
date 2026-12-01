use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ExtSessionLockSurfaceV1Id;
use crate::wire::ext_session_lock_surface_v1::*;
use std::rc::Rc;

pub struct TestExtSessionLockSurface {
    pub id: ExtSessionLockSurfaceV1Id,
    pub client: Rc<Client>,
    pub configure: TEEH<Configure>,
}

impl TestExtSessionLockSurface {
    pub fn ack_configure(&self, serial: u32) {
        self.client
            .send_ext_session_lock_surface_v1_ack_configure(self.id, serial);
    }
}

synthetic_event_handler!(TestExtSessionLockSurface);

impl ExtSessionLockSurfaceV1EventHandler for TestExtSessionLockSurface {
    type Error = TestErrorError;

    fn configure(&self, ev: Configure, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.configure.push(ev);
        Ok(())
    }
}
