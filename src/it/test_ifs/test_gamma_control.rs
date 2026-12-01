use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_mem::TestMem;
use crate::wire::WlOutputId;
use crate::wire::ZwlrGammaControlV1Id;
use crate::wire::zwlr_gamma_control_v1::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct TestGammaControl {
    pub id: ZwlrGammaControlV1Id,
    pub client: Rc<Client>,
    pub size: Cell<Option<u32>>,
    pub failed: Cell<bool>,
}

impl TestGammaControl {
    pub fn set_gamma(&self, mem: &TestMem) {
        self.client
            .send_zwlr_gamma_control_v1_set_gamma(self.id, &mem.fd);
    }

    pub fn destroy(&self) {
        self.client.send_zwlr_gamma_control_v1_destroy(self.id);
    }
}

impl TestClient {
    pub fn get_gamma_control(&self, output: WlOutputId) -> Rc<TestGammaControl> {
        let id = self
            .client
            .send_zwlr_gamma_control_manager_v1_get_gamma_control(output);
        let slf = Rc::new(TestGammaControl {
            id,
            client: self.client.clone(),
            size: Cell::new(None),
            failed: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

synthetic_event_handler!(TestGammaControl);

impl ZwlrGammaControlV1EventHandler for TestGammaControl {
    type Error = TestErrorError;

    fn gamma_size(&self, ev: GammaSize, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.size.set(Some(ev.size));
        Ok(())
    }

    fn failed(&self, _ev: Failed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.failed.set(true);
        Ok(())
    }
}
