use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_ifs::test_seat::TestSeat;
use crate::it::test_ifs::test_xdg_popup::TestXdgPopup;
use crate::wire::JayPopupExtV1Id;
use std::rc::Rc;

pub struct TestJayPopupExt {
    pub id: JayPopupExtV1Id,
    pub client: Rc<Client>,
}

impl TestJayPopupExt {
    pub fn destroy(&self) {
        self.client.send_jay_popup_ext_v1_destroy(self.id);
    }

    pub fn move_(&self, seat: &TestSeat, serial: u32) {
        self.client
            .send_jay_popup_ext_v1_move(self.id, seat.id, serial);
    }

    pub fn resize(&self, seat: &TestSeat, serial: u32, edges: u32) {
        self.client
            .send_jay_popup_ext_v1_resize(self.id, seat.id, serial, edges);
    }
}

impl TestClient {
    pub fn get_jay_popup_ext(&self, popup: &TestXdgPopup) -> Rc<TestJayPopupExt> {
        let id = self
            .client
            .send_jay_popup_ext_manager_v1_get_ext(popup.core.id);
        Rc::new(TestJayPopupExt {
            id,
            client: self.client.clone(),
        })
    }
}
