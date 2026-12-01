use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_xdg_toplevel::TestXdgToplevel;
use crate::wire::ZxdgToplevelDecorationV1Id;
use crate::wire::zxdg_toplevel_decoration_v1::*;
use std::cell::RefCell;
use std::rc::Rc;

pub const CLIENT_SIDE: u32 = 1;
pub const SERVER_SIDE: u32 = 2;

pub struct TestXdgToplevelDecoration {
    pub id: ZxdgToplevelDecorationV1Id,
    pub client: Rc<Client>,
    pub modes: RefCell<Vec<u32>>,
}

impl TestXdgToplevelDecoration {
    pub fn destroy(&self) {
        self.client
            .send_zxdg_toplevel_decoration_v1_destroy(self.id);
    }

    pub fn set_mode(&self, mode: u32) {
        self.client
            .send_zxdg_toplevel_decoration_v1_set_mode(self.id, mode);
    }

    pub fn unset_mode(&self) {
        self.client
            .send_zxdg_toplevel_decoration_v1_unset_mode(self.id);
    }
}

synthetic_event_handler!(TestXdgToplevelDecoration);

impl ZxdgToplevelDecorationV1EventHandler for TestXdgToplevelDecoration {
    type Error = TestErrorError;

    fn configure(&self, ev: Configure, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.modes.borrow_mut().push(ev.mode);
        Ok(())
    }
}

impl TestClient {
    pub fn destroy_decoration_manager(&self) {
        self.client.send_zxdg_decoration_manager_v1_destroy();
    }

    pub fn get_toplevel_decoration(
        &self,
        toplevel: &TestXdgToplevel,
    ) -> Rc<TestXdgToplevelDecoration> {
        let id = self
            .client
            .send_zxdg_decoration_manager_v1_get_toplevel_decoration(toplevel.core.id);
        let decoration = Rc::new(TestXdgToplevelDecoration {
            id,
            client: self.client.clone(),
            modes: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &decoration);
        decoration
    }
}
