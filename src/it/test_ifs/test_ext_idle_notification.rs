use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_seat::TestSeat;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ExtIdleNotificationV1Id;
use crate::wire::ext_idle_notification_v1::*;
use std::rc::Rc;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TestIdleEvent {
    Idled,
    Resumed,
}

pub struct TestExtIdleNotification {
    pub id: ExtIdleNotificationV1Id,
    pub client: Rc<Client>,
    pub events: TEEH<TestIdleEvent>,
}

impl TestExtIdleNotification {
    pub fn destroy(&self) {
        self.client.send_ext_idle_notification_v1_destroy(self.id);
    }
}

synthetic_event_handler!(TestExtIdleNotification);

impl ExtIdleNotificationV1EventHandler for TestExtIdleNotification {
    type Error = TestErrorError;

    fn idled(&self, _ev: Idled, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.events.push(TestIdleEvent::Idled);
        Ok(())
    }

    fn resumed(&self, _ev: Resumed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.events.push(TestIdleEvent::Resumed);
        Ok(())
    }
}

impl TestClient {
    pub fn get_idle_notification(
        &self,
        seat: &TestSeat,
        timeout_ms: u32,
    ) -> Rc<TestExtIdleNotification> {
        let id = self
            .client
            .send_ext_idle_notifier_v1_get_idle_notification(timeout_ms, seat.id);
        self.create_test_idle_notification(id)
    }

    pub fn get_input_idle_notification(
        &self,
        seat: &TestSeat,
        timeout_ms: u32,
    ) -> Rc<TestExtIdleNotification> {
        let id = self
            .client
            .send_ext_idle_notifier_v1_get_input_idle_notification(timeout_ms, seat.id);
        self.create_test_idle_notification(id)
    }

    fn create_test_idle_notification(
        &self,
        id: ExtIdleNotificationV1Id,
    ) -> Rc<TestExtIdleNotification> {
        let notification = Rc::new(TestExtIdleNotification {
            id,
            client: self.client.clone(),
            events: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &notification);
        notification
    }
}
