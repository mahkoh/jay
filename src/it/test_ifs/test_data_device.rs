use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_data_offer::TestDataOffer;
use crate::it::test_ifs::test_data_source::TestDataSource;
use crate::it::test_ifs::test_seat::TestSeat;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::utils::clonecell::CloneCell;
use crate::wire::WlDataDeviceId;
use crate::wire::WlDataSourceId;
use crate::wire::WlSurfaceId;
use crate::wire::wl_data_device::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct TestDataDevice {
    pub id: WlDataDeviceId,
    pub client: Rc<Client>,
    pub keep_offers: Cell<bool>,
    pub offer: CloneCell<Option<Rc<TestDataOffer>>>,
    pub enter: TEEH<Enter>,
    pub leave: TEEH<Leave>,
    pub motion: TEEH<Motion>,
    pub drop: TEEH<Drop>,
}

impl TestDataDevice {
    pub fn start_drag(
        &self,
        source: &TestDataSource,
        origin: &TestSurface,
        icon: Option<&TestSurface>,
        serial: u32,
    ) {
        self.client.send_wl_data_device_start_drag(
            self.id,
            source.id,
            origin.id,
            icon.map(|i| i.id).unwrap_or(WlSurfaceId::NONE),
            serial,
        );
    }

    pub fn start_drag_without_source(
        &self,
        origin: &TestSurface,
        icon: Option<&TestSurface>,
        serial: u32,
    ) {
        self.client.send_wl_data_device_start_drag(
            self.id,
            WlDataSourceId::NONE,
            origin.id,
            icon.map(|i| i.id).unwrap_or(WlSurfaceId::NONE),
            serial,
        );
    }

    pub fn set_selection(&self, source: &TestDataSource, serial: u32) {
        self.client
            .send_wl_data_device_set_selection(self.id, source.id, serial);
    }
}

synthetic_event_handler!(TestDataDevice);

impl WlDataDeviceEventHandler for TestDataDevice {
    type Error = TestErrorError;

    fn data_offer(&self, ev: DataOffer, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let offer = Rc::new(TestDataOffer {
            id: ev.id,
            client: self.client.clone(),
        });
        if ev.id.raw() > u32::MAX as u64 {
            self.client.set_synthetic_event_handler(ev.id, &offer);
        }
        if self.keep_offers.get() {
            self.offer.set(Some(offer));
        } else {
            offer.destroy();
        }
        Ok(())
    }

    fn enter(&self, ev: Enter, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.enter.push(ev);
        Ok(())
    }

    fn leave(&self, ev: Leave, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.leave.push(ev);
        Ok(())
    }

    fn motion(&self, ev: Motion, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.motion.push(ev);
        Ok(())
    }

    fn drop_(&self, ev: Drop, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.drop.push(ev);
        Ok(())
    }

    fn selection(&self, _ev: Selection, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl TestClient {
    pub fn get_data_device(&self, seat: &TestSeat) -> Rc<TestDataDevice> {
        let client = &self.client;
        let id = client.send_wl_data_device_manager_get_data_device(seat.id);
        let dev = Rc::new(TestDataDevice {
            id,
            client: client.clone(),
            keep_offers: Default::default(),
            offer: Default::default(),
            enter: Default::default(),
            leave: Default::default(),
            motion: Default::default(),
            drop: Default::default(),
        });
        client.set_synthetic_event_handler(id, &dev);
        dev
    }
}
