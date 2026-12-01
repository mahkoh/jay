use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::wire::OrgKdeKwinServerDecorationId;
use crate::wire::org_kde_kwin_server_decoration::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestServerDecoration {
    pub id: OrgKdeKwinServerDecorationId,
    pub client: Rc<Client>,
    pub modes: RefCell<Vec<u32>>,
}

impl TestServerDecoration {
    pub fn release(&self) {
        self.client.request(Release { self_id: self.id });
    }

    pub fn request_mode(&self, mode: u32) {
        self.client.request(RequestMode {
            self_id: self.id,
            mode,
        });
    }

    pub fn take_modes(&self) -> Vec<u32> {
        self.modes.take()
    }
}

synthetic_event_handler!(TestServerDecoration);

impl OrgKdeKwinServerDecorationEventHandler for TestServerDecoration {
    type Error = TestErrorError;

    fn mode(&self, ev: Mode, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.modes.borrow_mut().push(ev.mode);
        Ok(())
    }
}
