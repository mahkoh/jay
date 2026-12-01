use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::wire::XdgPositionerId;
use std::rc::Rc;

pub struct TestXdgPositioner {
    pub id: XdgPositionerId,
    pub client: Rc<Client>,
}

impl TestXdgPositioner {
    pub fn set_size(&self, width: i32, height: i32) {
        self.client
            .send_xdg_positioner_set_size(self.id, width, height);
    }

    pub fn set_anchor_rect(&self, x: i32, y: i32, width: i32, height: i32) {
        self.client
            .send_xdg_positioner_set_anchor_rect(self.id, x, y, width, height);
    }

    pub fn set_anchor(&self, anchor: u32) {
        self.client.send_xdg_positioner_set_anchor(self.id, anchor);
    }

    pub fn set_gravity(&self, gravity: u32) {
        self.client
            .send_xdg_positioner_set_gravity(self.id, gravity);
    }

    pub fn destroy(&self) {
        self.client.send_xdg_positioner_destroy(self.id);
    }
}

impl TestClient {
    pub fn create_xdg_positioner(&self) -> Rc<TestXdgPositioner> {
        let id = self.client.send_xdg_wm_base_create_positioner();
        Rc::new(TestXdgPositioner {
            id,
            client: self.client.clone(),
        })
    }
}
