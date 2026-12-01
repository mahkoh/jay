use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ZwpConfinedPointerV1Id;
use crate::wire::zwp_confined_pointer_v1::*;
use std::rc::Rc;

pub struct TestConfinedPointer {
    pub id: ZwpConfinedPointerV1Id,
    pub client: Rc<Client>,
    pub confined: TEEH<Confined>,
    pub unconfined: TEEH<Unconfined>,
}

impl TestConfinedPointer {
    pub fn destroy(&self) {
        self.client.send_zwp_confined_pointer_v1_destroy(self.id);
    }
}

synthetic_event_handler!(TestConfinedPointer);

impl ZwpConfinedPointerV1EventHandler for TestConfinedPointer {
    type Error = TestErrorError;

    fn confined(&self, ev: Confined, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.confined.push(ev);
        Ok(())
    }

    fn unconfined(&self, ev: Unconfined, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.unconfined.push(ev);
        Ok(())
    }
}
