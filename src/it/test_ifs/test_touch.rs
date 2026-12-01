use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::WlTouchId;
use crate::wire::wl_touch::*;
use std::rc::Rc;

pub struct TestTouch {
    pub id: WlTouchId,
    pub client: Rc<Client>,
    pub down: TEEH<Down>,
    pub up: TEEH<Up>,
    pub motion: TEEH<Motion>,
    pub frame: TEEH<Frame>,
    pub cancel: TEEH<Cancel>,
}

impl TestTouch {
    pub fn release(&self) {
        self.client.send_wl_touch_release(self.id);
    }
}

synthetic_event_handler!(TestTouch);

impl WlTouchEventHandler for TestTouch {
    type Error = TestErrorError;

    fn down(&self, ev: Down, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.down.push(ev);
        Ok(())
    }

    fn up(&self, ev: Up, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.up.push(ev);
        Ok(())
    }

    fn motion(&self, ev: Motion, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.motion.push(ev);
        Ok(())
    }

    fn frame(&self, ev: Frame, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.frame.push(ev);
        Ok(())
    }

    fn cancel(&self, ev: Cancel, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.cancel.push(ev);
        Ok(())
    }

    fn shape(&self, _ev: Shape, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn orientation(&self, _ev: Orientation, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}
