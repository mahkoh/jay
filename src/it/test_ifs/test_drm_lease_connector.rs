use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::utils::numcell::NumCell;
use crate::wire::WpDrmLeaseConnectorV1Id;
use crate::wire::wp_drm_lease_connector_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestDrmLeaseConnector {
    pub id: WpDrmLeaseConnectorV1Id,
    pub client: Rc<Client>,
    pub name: RefCell<Option<String>>,
    pub description: RefCell<Option<String>>,
    pub connector_id: Cell<Option<u32>>,
    pub done: NumCell<u32>,
    pub withdrawn: Cell<bool>,
}

impl TestDrmLeaseConnector {
    pub fn destroy(&self) {
        self.client.send_wp_drm_lease_connector_v1_destroy(self.id);
    }
}

synthetic_event_handler!(TestDrmLeaseConnector);

impl WpDrmLeaseConnectorV1EventHandler for TestDrmLeaseConnector {
    type Error = TestErrorError;

    fn name(&self, ev: Name<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.name.borrow_mut() = Some(ev.name.to_string());
        Ok(())
    }

    fn description(&self, ev: Description<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.description.borrow_mut() = Some(ev.description.to_string());
        Ok(())
    }

    fn connector_id(&self, ev: ConnectorId, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.connector_id.set(Some(ev.connector_id));
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.fetch_add(1);
        Ok(())
    }

    fn withdrawn(&self, _ev: Withdrawn, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.withdrawn.set(true);
        Ok(())
    }
}
