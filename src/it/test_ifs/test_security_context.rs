use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::wire::WpSecurityContextV1Id;
use std::rc::Rc;
use uapi::OwnedFd;

pub struct TestSecurityContext {
    pub id: WpSecurityContextV1Id,
    pub client: Rc<Client>,
}

impl TestSecurityContext {
    pub fn destroy(&self) {
        self.client.send_wp_security_context_v1_destroy(self.id);
    }

    pub fn set_sandbox_engine(&self, name: &str) {
        self.client
            .send_wp_security_context_v1_set_sandbox_engine(self.id, name);
    }

    pub fn set_app_id(&self, app_id: &str) {
        self.client
            .send_wp_security_context_v1_set_app_id(self.id, app_id);
    }

    pub fn set_instance_id(&self, instance_id: &str) {
        self.client
            .send_wp_security_context_v1_set_instance_id(self.id, instance_id);
    }

    pub fn commit(&self) {
        self.client.send_wp_security_context_v1_commit(self.id);
    }
}

impl TestClient {
    pub fn create_security_context_listener(
        &self,
        listen_fd: &Rc<OwnedFd>,
        close_fd: &Rc<OwnedFd>,
    ) -> Rc<TestSecurityContext> {
        let id = self
            .client
            .send_wp_security_context_manager_v1_create_listener(listen_fd, close_fd);
        Rc::new(TestSecurityContext {
            id,
            client: self.client.clone(),
        })
    }
}
