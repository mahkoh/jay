use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::wire::ZwpIdleInhibitorV1Id;
use std::rc::Rc;

pub struct TestIdleInhibitor {
    pub id: ZwpIdleInhibitorV1Id,
    pub client: Rc<Client>,
}

impl TestIdleInhibitor {
    pub fn destroy(&self) {
        self.client.send_zwp_idle_inhibitor_v1_destroy(self.id);
    }
}

impl TestClient {
    pub fn create_idle_inhibitor(&self, surface: &TestSurface) -> Rc<TestIdleInhibitor> {
        let id = self
            .client
            .send_zwp_idle_inhibit_manager_v1_create_inhibitor(surface.id);
        Rc::new(TestIdleInhibitor {
            id,
            client: self.client.clone(),
        })
    }
}
