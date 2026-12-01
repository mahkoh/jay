use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::wire::WpTearingControlV1Id;
use std::rc::Rc;

pub const PRESENTATION_HINT_VSYNC: u32 = 0;
pub const PRESENTATION_HINT_ASYNC: u32 = 1;

pub struct TestTearingControl {
    pub id: WpTearingControlV1Id,
    pub client: Rc<Client>,
}

impl TestTearingControl {
    pub fn set_presentation_hint(&self, hint: u32) {
        self.client
            .send_wp_tearing_control_v1_set_presentation_hint(self.id, hint);
    }

    pub fn destroy(&self) {
        self.client.send_wp_tearing_control_v1_destroy(self.id);
    }
}

impl TestClient {
    pub fn get_tearing_control(&self, surface: &TestSurface) -> Rc<TestTearingControl> {
        let id = self
            .client
            .send_wp_tearing_control_manager_v1_get_tearing_control(surface.id);
        Rc::new(TestTearingControl {
            id,
            client: self.client.clone(),
        })
    }
}
