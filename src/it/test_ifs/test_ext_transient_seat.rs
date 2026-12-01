use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::wire::ExtTransientSeatV1Id;
use crate::wire::ext_transient_seat_v1::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct TestExtTransientSeat {
    pub id: ExtTransientSeatV1Id,
    pub client: Rc<Client>,
    pub ready: Cell<Option<u32>>,
    pub denied: Cell<bool>,
}

impl TestClient {
    pub fn create_transient_seat(&self) -> Rc<TestExtTransientSeat> {
        let id = self.client.send_ext_transient_seat_manager_v1_create();
        let slf = Rc::new(TestExtTransientSeat {
            id,
            client: self.client.clone(),
            ready: Cell::new(None),
            denied: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }

    pub fn destroy_transient_seat_manager(&self) {
        self.client.send_ext_transient_seat_manager_v1_destroy();
    }
}

impl TestExtTransientSeat {
    pub fn destroy(&self) {
        self.client.send_ext_transient_seat_v1_destroy(self.id);
    }
}

synthetic_event_handler!(TestExtTransientSeat);

impl ExtTransientSeatV1EventHandler for TestExtTransientSeat {
    type Error = TestErrorError;

    fn ready(&self, ev: Ready, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.ready.set(Some(ev.global_name));
        Ok(())
    }

    fn denied(&self, _ev: Denied, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.denied.set(true);
        Ok(())
    }
}
