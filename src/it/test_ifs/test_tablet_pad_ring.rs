use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ZwpTabletPadRingV2Id;
use crate::wire::zwp_tablet_pad_ring_v2::*;
use std::rc::Rc;

pub struct TestTabletPadRing {
    pub id: ZwpTabletPadRingV2Id,
    pub client: Rc<Client>,
    pub source: TEEH<Source>,
    pub angle: TEEH<Angle>,
    pub stop: TEEH<Stop>,
    pub frame: TEEH<Frame>,
}

impl TestTabletPadRing {
    pub fn destroy(&self) {
        self.client.send_zwp_tablet_pad_ring_v2_destroy(self.id);
    }
}

synthetic_event_handler!(TestTabletPadRing);

impl ZwpTabletPadRingV2EventHandler for TestTabletPadRing {
    type Error = TestErrorError;

    fn source(&self, ev: Source, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.source.push(ev);
        Ok(())
    }

    fn angle(&self, ev: Angle, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.angle.push(ev);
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
