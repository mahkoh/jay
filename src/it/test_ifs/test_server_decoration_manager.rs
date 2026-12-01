use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_server_decoration::TestServerDecoration;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::wire::OrgKdeKwinServerDecorationManagerId;
use crate::wire::org_kde_kwin_server_decoration_manager::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestServerDecorationManager {
    pub id: OrgKdeKwinServerDecorationManagerId,
    pub client: Rc<Client>,
    pub default_modes: RefCell<Vec<u32>>,
}

impl TestClient {
    pub fn new_server_decoration_manager(&self) -> Rc<TestServerDecorationManager> {
        let id = self
            .client
            .bind(Singleton::OrgKdeKwinServerDecorationManager);
        let slf = Rc::new(TestServerDecorationManager {
            id,
            client: self.client.clone(),
            default_modes: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestServerDecorationManager {
    pub fn create(&self, surface: &TestSurface) -> Rc<TestServerDecoration> {
        let id = self.client.new_synthetic_id();
        self.client.request(Create {
            self_id: self.id,
            id,
            surface: surface.id,
        });
        let slf = Rc::new(TestServerDecoration {
            id,
            client: self.client.clone(),
            modes: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

synthetic_event_handler!(TestServerDecorationManager);

impl OrgKdeKwinServerDecorationManagerEventHandler for TestServerDecorationManager {
    type Error = TestErrorError;

    fn default_mode(&self, ev: DefaultMode, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.default_modes.borrow_mut().push(ev.mode);
        Ok(())
    }
}
