use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::wire::WpDrmLeaseV1Id;
use crate::wire::wp_drm_lease_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use uapi::OwnedFd;

pub struct TestDrmLease {
    pub id: WpDrmLeaseV1Id,
    pub client: Rc<Client>,
    pub lease_fd: RefCell<Option<Rc<OwnedFd>>>,
    pub finished: Cell<bool>,
}

impl TestDrmLease {
    pub fn destroy(&self) {
        self.client.send_wp_drm_lease_v1_destroy(self.id);
    }
}

synthetic_event_handler!(TestDrmLease);

impl WpDrmLeaseV1EventHandler for TestDrmLease {
    type Error = TestErrorError;

    fn lease_fd(&self, ev: LeaseFd, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.lease_fd.borrow_mut() = Some(ev.leased_fd);
        Ok(())
    }

    fn finished(&self, _ev: Finished, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.finished.set(true);
        Ok(())
    }
}
