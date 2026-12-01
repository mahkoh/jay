use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_primary_selection_offer::TestPrimarySelectionOffer;
use crate::it::test_ifs::test_primary_selection_source::TestPrimarySelectionSource;
use crate::it::test_ifs::test_seat::TestSeat;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::utils::copyhashmap::CopyHashMap;
use crate::wire::ZwpPrimarySelectionDeviceV1Id;
use crate::wire::ZwpPrimarySelectionOfferV1Id;
use crate::wire::zwp_primary_selection_device_v1::*;
use std::rc::Rc;

pub struct TestPrimarySelectionDevice {
    pub id: ZwpPrimarySelectionDeviceV1Id,
    pub client: Rc<Client>,
    pub pending_offer: CopyHashMap<ZwpPrimarySelectionOfferV1Id, Rc<TestPrimarySelectionOffer>>,
    pub selection: TEEH<Option<Rc<TestPrimarySelectionOffer>>>,
}

impl TestPrimarySelectionDevice {
    pub fn set_selection(&self, source: &TestPrimarySelectionSource, serial: u32) {
        self.client
            .send_zwp_primary_selection_device_v1_set_selection(self.id, source.id, serial);
    }

    fn take_offer(
        &self,
        id: ZwpPrimarySelectionOfferV1Id,
    ) -> TestResult<Option<Rc<TestPrimarySelectionOffer>>> {
        if id.is_none() {
            Ok(None)
        } else {
            match self.pending_offer.remove(&id) {
                Some(o) => Ok(Some(o)),
                _ => bail!("Unknown offer {}", id),
            }
        }
    }
}

synthetic_event_handler!(TestPrimarySelectionDevice);

impl ZwpPrimarySelectionDeviceV1EventHandler for TestPrimarySelectionDevice {
    type Error = TestErrorError;

    fn data_offer(&self, ev: DataOffer, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let obj = Rc::new(TestPrimarySelectionOffer {
            id: ev.offer,
            client: self.client.clone(),
            offers: Default::default(),
        });
        self.client.set_synthetic_event_handler(ev.offer, &obj);
        self.pending_offer.set(obj.id, obj);
        Ok(())
    }

    fn selection(&self, ev: Selection, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.selection.push(self.take_offer(ev.id)?);
        Ok(())
    }
}

impl TestClient {
    pub fn get_primary_selection_device(&self, seat: &TestSeat) -> Rc<TestPrimarySelectionDevice> {
        let client = &self.client;
        let id = client.send_zwp_primary_selection_device_manager_v1_get_device(seat.id);
        let dev = Rc::new(TestPrimarySelectionDevice {
            id,
            client: client.clone(),
            pending_offer: Default::default(),
            selection: Default::default(),
        });
        client.set_synthetic_event_handler(id, &dev);
        dev
    }
}
