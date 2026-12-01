use crate::it::test_client::TestClient;
use crate::it::test_ifs::test_confined_pointer::TestConfinedPointer;
use crate::it::test_ifs::test_locked_pointer::TestLockedPointer;
use crate::it::test_ifs::test_pointer::TestPointer;
use crate::it::test_ifs::test_region::TestRegion;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::wire::WlRegionId;
use std::rc::Rc;

pub const LIFETIME_ONESHOT: u32 = 1;
pub const LIFETIME_PERSISTENT: u32 = 2;

fn region_id(region: Option<&TestRegion>) -> WlRegionId {
    region.map(|r| r.id).unwrap_or(WlRegionId::NONE)
}

impl TestClient {
    pub fn lock_pointer(
        &self,
        surface: &TestSurface,
        pointer: &TestPointer,
        region: Option<&TestRegion>,
        lifetime: u32,
    ) -> Rc<TestLockedPointer> {
        let client = &self.client;
        let id = client.send_zwp_pointer_constraints_v1_lock_pointer(
            surface.id,
            pointer.id,
            region_id(region),
            lifetime,
        );
        let lp = Rc::new(TestLockedPointer {
            id,
            client: client.clone(),
            locked: Default::default(),
            unlocked: Default::default(),
        });
        client.set_synthetic_event_handler(id, &lp);
        lp
    }

    pub fn confine_pointer(
        &self,
        surface: &TestSurface,
        pointer: &TestPointer,
        region: Option<&TestRegion>,
        lifetime: u32,
    ) -> Rc<TestConfinedPointer> {
        let client = &self.client;
        let id = client.send_zwp_pointer_constraints_v1_confine_pointer(
            surface.id,
            pointer.id,
            region_id(region),
            lifetime,
        );
        let cp = Rc::new(TestConfinedPointer {
            id,
            client: client.clone(),
            confined: Default::default(),
            unconfined: Default::default(),
        });
        client.set_synthetic_event_handler(id, &cp);
        cp
    }
}
