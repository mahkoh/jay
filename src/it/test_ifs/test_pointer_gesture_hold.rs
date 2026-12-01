use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_pointer::TestPointer;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::zwp_pointer_gesture_hold_v1::*;
use std::rc::Rc;

pub struct TestPointerGestureHold {
    pub begin: TEEH<Begin>,
    pub end: TEEH<End>,
}

impl TestClient {
    pub fn get_hold_gesture(&self, pointer: &TestPointer) -> Rc<TestPointerGestureHold> {
        let id = self
            .client
            .send_zwp_pointer_gestures_v1_get_hold_gesture(pointer.id);
        let gesture = Rc::new(TestPointerGestureHold {
            begin: Default::default(),
            end: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &gesture);
        gesture
    }
}

synthetic_event_handler!(TestPointerGestureHold);

impl ZwpPointerGestureHoldV1EventHandler for TestPointerGestureHold {
    type Error = TestErrorError;

    fn begin(&self, ev: Begin, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.begin.push(ev);
        Ok(())
    }

    fn end(&self, ev: End, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.end.push(ev);
        Ok(())
    }
}
