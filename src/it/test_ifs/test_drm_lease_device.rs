use crate::backend::DrmDeviceId;
use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestError;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_drm_lease::TestDrmLease;
use crate::it::test_ifs::test_drm_lease_connector::TestDrmLeaseConnector;
use crate::utils::numcell::NumCell;
use crate::wire::WpDrmLeaseConnectorV1Id;
use crate::wire::WpDrmLeaseDeviceV1;
use crate::wire::WpDrmLeaseDeviceV1Id;
use crate::wire::wp_drm_lease_device_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use uapi::OwnedFd;

pub struct TestDrmLeaseDevice {
    pub id: WpDrmLeaseDeviceV1Id,
    pub client: Rc<Client>,
    pub drm_fd: RefCell<Option<Rc<OwnedFd>>>,
    pub connectors: RefCell<Vec<Rc<TestDrmLeaseConnector>>>,
    pub done: NumCell<u32>,
    pub released: Cell<bool>,
}

impl TestClient {
    pub fn new_drm_lease_device(
        &self,
        dev: DrmDeviceId,
    ) -> Result<Rc<TestDrmLeaseDevice>, TestError> {
        let Some(dev) = self.run.state.drm_devs.get(&dev) else {
            bail!("DRM device {:?} does not exist", dev);
        };
        let id = self
            .client
            .bind_global(dev.lease_global.name, WpDrmLeaseDeviceV1, 1);
        let slf = Rc::new(TestDrmLeaseDevice {
            id,
            client: self.client.clone(),
            drm_fd: Default::default(),
            connectors: Default::default(),
            done: NumCell::new(0),
            released: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        Ok(slf)
    }
}

impl TestDrmLeaseDevice {
    pub fn release(&self) {
        self.client.send_wp_drm_lease_device_v1_release(self.id);
    }

    pub fn create_lease(&self, connectors: &[WpDrmLeaseConnectorV1Id]) -> Rc<TestDrmLease> {
        let request = self
            .client
            .send_wp_drm_lease_device_v1_create_lease_request(self.id);
        for &connector in connectors {
            self.client
                .send_wp_drm_lease_request_v1_request_connector(request, connector);
        }
        let id = self.client.send_wp_drm_lease_request_v1_submit(request);
        let lease = Rc::new(TestDrmLease {
            id,
            client: self.client.clone(),
            lease_fd: Default::default(),
            finished: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(id, &lease);
        lease
    }
}

synthetic_event_handler!(TestDrmLeaseDevice);

impl WpDrmLeaseDeviceV1EventHandler for TestDrmLeaseDevice {
    type Error = TestErrorError;

    fn drm_fd(&self, ev: DrmFd, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.drm_fd.borrow_mut() = Some(ev.fd);
        Ok(())
    }

    fn connector(&self, ev: Connector, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let connector = Rc::new(TestDrmLeaseConnector {
            id: ev.id,
            client: self.client.clone(),
            name: Default::default(),
            description: Default::default(),
            connector_id: Default::default(),
            done: NumCell::new(0),
            withdrawn: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(ev.id, &connector);
        self.connectors.borrow_mut().push(connector);
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.fetch_add(1);
        Ok(())
    }

    fn released(&self, _ev: Released, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.released.set(true);
        Ok(())
    }
}
