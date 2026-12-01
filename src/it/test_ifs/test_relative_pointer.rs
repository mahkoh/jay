use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_pointer::TestPointer;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ZwpRelativePointerV1Id;
use crate::wire::zwp_relative_pointer_v1::*;
use std::rc::Rc;

pub struct TestRelativePointer {
    pub id: ZwpRelativePointerV1Id,
    pub client: Rc<Client>,
    pub relative_motion: TEEH<RelativeMotion>,
}

impl TestRelativePointer {
    pub fn destroy(&self) {
        self.client.send_zwp_relative_pointer_v1_destroy(self.id);
    }
}

impl TestClient {
    pub fn get_relative_pointer(&self, pointer: &TestPointer) -> Rc<TestRelativePointer> {
        let id = self
            .client
            .send_zwp_relative_pointer_manager_v1_get_relative_pointer(pointer.id);
        let rp = Rc::new(TestRelativePointer {
            id,
            client: self.client.clone(),
            relative_motion: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &rp);
        rp
    }
}

synthetic_event_handler!(TestRelativePointer);

impl ZwpRelativePointerV1EventHandler for TestRelativePointer {
    type Error = TestErrorError;

    fn relative_motion(&self, ev: RelativeMotion, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.relative_motion.push(ev);
        Ok(())
    }
}
