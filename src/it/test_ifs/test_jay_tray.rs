use crate::client::Client;
use crate::globals::GlobalName;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_registry::TestRegistry;
use crate::wire::JayTrayItemV1Id;
use crate::wire::JayTrayV1;
use crate::wire::JayTrayV1Id;
use crate::wire::WlSurfaceId;
use crate::wire::jay_tray_item_v1::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct TestJayTray {
    pub id: JayTrayV1Id,
    pub client: Rc<Client>,
}

pub struct TestJayTrayItem {
    pub id: JayTrayItemV1Id,
    pub client: Rc<Client>,
    pub configure_size: Cell<Option<(i32, i32)>>,
    pub preferred_anchor: Cell<Option<u32>>,
    pub preferred_gravity: Cell<Option<u32>>,
    pub configure: Cell<Option<u32>>,
    pub num_configures: Cell<usize>,
}

pub trait TestJayTrayExt {
    fn bind_jay_tray(self: &Rc<Self>, registry: &TestRegistry) -> TestResult<Rc<TestJayTray>>;
}

impl TestJayTrayExt for Client {
    fn bind_jay_tray(self: &Rc<Self>, registry: &TestRegistry) -> TestResult<Rc<TestJayTray>> {
        let mut names = vec![];
        for (name, global) in registry.globals.lock().iter() {
            if global.interface == JayTrayV1.name() {
                names.push(*name);
            }
        }
        if names.len() != 1 {
            bail!(
                "Expected exactly one jay_tray_v1 global, found {}",
                names.len()
            );
        }
        let id = self.bind_global(GlobalName::from_raw(names[0]), JayTrayV1, 1);
        Ok(Rc::new(TestJayTray {
            id,
            client: self.clone(),
        }))
    }
}

impl TestJayTray {
    pub fn get_tray_item(&self, surface: WlSurfaceId) -> Rc<TestJayTrayItem> {
        let id = self.client.send_jay_tray_v1_get_tray_item(self.id, surface);
        let item = Rc::new(TestJayTrayItem {
            id,
            client: self.client.clone(),
            configure_size: Default::default(),
            preferred_anchor: Default::default(),
            preferred_gravity: Default::default(),
            configure: Default::default(),
            num_configures: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &item);
        item
    }

    pub fn destroy(&self) {
        self.client.send_jay_tray_v1_destroy(self.id);
    }
}

impl TestJayTrayItem {
    pub fn destroy(&self) {
        self.client.send_jay_tray_item_v1_destroy(self.id);
    }
}

synthetic_event_handler!(TestJayTrayItem);

impl JayTrayItemV1EventHandler for TestJayTrayItem {
    type Error = TestErrorError;

    fn configure_size(&self, ev: ConfigureSize, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.configure_size.set(Some((ev.width, ev.height)));
        Ok(())
    }

    fn preferred_anchor(&self, ev: PreferredAnchor, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.preferred_anchor.set(Some(ev.anchor));
        Ok(())
    }

    fn preferred_gravity(&self, ev: PreferredGravity, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.preferred_gravity.set(Some(ev.gravity));
        Ok(())
    }

    fn configure(&self, ev: Configure, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.client
            .send_jay_tray_item_v1_ack_configure(self.id, ev.serial);
        self.configure.set(Some(ev.serial));
        self.num_configures.set(self.num_configures.get() + 1);
        Ok(())
    }
}
