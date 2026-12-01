use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::wire::WpCommitTimerV1Id;
use std::rc::Rc;

pub struct TestCommitTimer {
    pub id: WpCommitTimerV1Id,
    pub client: Rc<Client>,
}

impl TestCommitTimer {
    pub fn set_timestamp(&self, nsec: u64) {
        self.client.send_wp_commit_timer_v1_set_timestamp(
            self.id,
            nsec / 1_000_000_000,
            (nsec % 1_000_000_000) as u32,
        );
    }
}

impl TestClient {
    pub fn get_commit_timer(&self, surface: &TestSurface) -> Rc<TestCommitTimer> {
        let id = self
            .client
            .send_wp_commit_timing_manager_v1_get_timer(surface.id);
        Rc::new(TestCommitTimer {
            id,
            client: self.client.clone(),
        })
    }
}
