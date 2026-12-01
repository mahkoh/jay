use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ZwpPrimarySelectionSourceV1Id;
use crate::wire::zwp_primary_selection_source_v1::*;
use std::cell::Cell;
use std::rc::Rc;
use uapi::OwnedFd;

pub struct TestPrimarySelectionSource {
    pub id: ZwpPrimarySelectionSourceV1Id,
    pub client: Rc<Client>,
    pub cancelled: Cell<bool>,
    pub sends: TEEH<(String, Rc<OwnedFd>)>,
}

impl TestPrimarySelectionSource {
    pub fn offer(&self, mime_type: &str) {
        self.client
            .send_zwp_primary_selection_source_v1_offer(self.id, mime_type);
    }
}

synthetic_event_handler!(TestPrimarySelectionSource);

impl ZwpPrimarySelectionSourceV1EventHandler for TestPrimarySelectionSource {
    type Error = TestErrorError;

    fn send(&self, ev: Send<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.sends.push((ev.mime_type.to_string(), ev.fd));
        Ok(())
    }

    fn cancelled(&self, _ev: Cancelled, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.cancelled.set(true);
        Ok(())
    }
}

impl TestClient {
    pub fn create_primary_selection_source(&self) -> Rc<TestPrimarySelectionSource> {
        let client = &self.client;
        let id = client.send_zwp_primary_selection_device_manager_v1_create_source();
        let source = Rc::new(TestPrimarySelectionSource {
            id,
            client: client.clone(),
            cancelled: Cell::new(false),
            sends: Default::default(),
        });
        client.set_synthetic_event_handler(id, &source);
        source
    }
}
