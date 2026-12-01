use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_pointer::TestPointer;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ZwpPointerGestureSwipeV1Id;
use crate::wire::zwp_pointer_gesture_swipe_v1::*;
use std::rc::Rc;

pub struct TestPointerGestureSwipe {
    pub id: ZwpPointerGestureSwipeV1Id,
    pub client: Rc<Client>,
    pub begin: TEEH<Begin>,
    pub update: TEEH<Update>,
    pub end: TEEH<End>,
}

impl TestPointerGestureSwipe {
    pub fn destroy(&self) {
        self.client
            .send_zwp_pointer_gesture_swipe_v1_destroy(self.id);
    }
}

impl TestClient {
    pub fn get_swipe_gesture(&self, pointer: &TestPointer) -> Rc<TestPointerGestureSwipe> {
        let id = self
            .client
            .send_zwp_pointer_gestures_v1_get_swipe_gesture(pointer.id);
        let gesture = Rc::new(TestPointerGestureSwipe {
            id,
            client: self.client.clone(),
            begin: Default::default(),
            update: Default::default(),
            end: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &gesture);
        gesture
    }
}

synthetic_event_handler!(TestPointerGestureSwipe);

impl ZwpPointerGestureSwipeV1EventHandler for TestPointerGestureSwipe {
    type Error = TestErrorError;

    fn begin(&self, ev: Begin, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.begin.push(ev);
        Ok(())
    }

    fn update(&self, ev: Update, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.update.push(ev);
        Ok(())
    }

    fn end(&self, ev: End, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.end.push(ev);
        Ok(())
    }
}
