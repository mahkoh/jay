use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ZwpTabletPadStripV2Id;
use crate::wire::zwp_tablet_pad_strip_v2::*;
use std::rc::Rc;

pub struct TestTabletPadStrip {
    pub id: ZwpTabletPadStripV2Id,
    pub client: Rc<Client>,
    pub source: TEEH<Source>,
    pub position: TEEH<Position>,
    pub stop: TEEH<Stop>,
    pub frame: TEEH<Frame>,
}

impl TestTabletPadStrip {
    pub fn destroy(&self) {
        self.client.send_zwp_tablet_pad_strip_v2_destroy(self.id);
    }
}

synthetic_event_handler!(TestTabletPadStrip);

impl ZwpTabletPadStripV2EventHandler for TestTabletPadStrip {
    type Error = TestErrorError;

    fn source(&self, ev: Source, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.source.push(ev);
        Ok(())
    }

    fn position(&self, ev: Position, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.position.push(ev);
        Ok(())
    }

    fn stop(&self, ev: Stop, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.stop.push(ev);
        Ok(())
    }

    fn frame(&self, ev: Frame, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.frame.push(ev);
        Ok(())
    }
}
