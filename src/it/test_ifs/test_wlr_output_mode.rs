use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_wlr_output_head::TestWlrOutputSize;
use crate::wire::ZwlrOutputModeV1Id;
use crate::wire::zwlr_output_mode_v1::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct TestWlrOutputMode {
    pub id: ZwlrOutputModeV1Id,
    pub client: Rc<Client>,
    pub size: Cell<Option<TestWlrOutputSize>>,
    pub refresh: Cell<Option<i32>>,
    pub preferred: Cell<bool>,
    pub finished: Cell<bool>,
}

impl TestWlrOutputMode {
    fn release(&self) {
        self.client.request(Release { self_id: self.id });
    }
}

synthetic_event_handler!(TestWlrOutputMode);

impl ZwlrOutputModeV1EventHandler for TestWlrOutputMode {
    type Error = TestErrorError;

    fn size(&self, ev: Size, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.size.set(Some(TestWlrOutputSize {
            width: ev.width,
            height: ev.height,
        }));
        Ok(())
    }

    fn refresh(&self, ev: Refresh, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.refresh.set(Some(ev.refresh));
        Ok(())
    }

    fn preferred(&self, _ev: Preferred, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.preferred.set(true);
        Ok(())
    }

    fn finished(&self, _ev: Finished, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        if !self.finished.replace(true) {
            self.release();
        }
        Ok(())
    }
}
