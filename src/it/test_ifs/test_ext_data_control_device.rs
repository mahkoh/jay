use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_ext_data_control_offer::TestExtDataControlOffer;
use crate::it::test_ifs::test_ext_data_control_source::TestExtDataControlSource;
use crate::it::test_ifs::test_seat::TestSeat;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::utils::copyhashmap::CopyHashMap;
use crate::wire::ExtDataControlDeviceV1Id;
use crate::wire::ExtDataControlOfferV1Id;
use crate::wire::ExtDataControlSourceV1Id;
use crate::wire::ext_data_control_device_v1::*;
use std::rc::Rc;

pub struct TestExtDataControlDevice {
    pub id: ExtDataControlDeviceV1Id,
    pub client: Rc<Client>,
    pub pending_offer: CopyHashMap<ExtDataControlOfferV1Id, Rc<TestExtDataControlOffer>>,
    pub selection: TEEH<Option<Rc<TestExtDataControlOffer>>>,
    pub primary_selection: TEEH<Option<Rc<TestExtDataControlOffer>>>,
}

fn source_id(source: Option<&TestExtDataControlSource>) -> ExtDataControlSourceV1Id {
    source
        .map(|s| s.id)
        .unwrap_or(ExtDataControlSourceV1Id::NONE)
}

impl TestExtDataControlDevice {
    pub fn set_selection(&self, source: Option<&TestExtDataControlSource>) {
        self.client
            .send_ext_data_control_device_v1_set_selection(self.id, source_id(source));
    }

    pub fn set_primary_selection(&self, source: Option<&TestExtDataControlSource>) {
        self.client
            .send_ext_data_control_device_v1_set_primary_selection(self.id, source_id(source));
    }

    fn take_offer(
        &self,
        id: ExtDataControlOfferV1Id,
    ) -> TestResult<Option<Rc<TestExtDataControlOffer>>> {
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

synthetic_event_handler!(TestExtDataControlDevice);

impl ExtDataControlDeviceV1EventHandler for TestExtDataControlDevice {
    type Error = TestErrorError;

    fn data_offer(&self, ev: DataOffer, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let obj = Rc::new(TestExtDataControlOffer {
            id: ev.id,
            client: self.client.clone(),
            offers: Default::default(),
        });
        self.client.set_synthetic_event_handler(ev.id, &obj);
        self.pending_offer.set(obj.id, obj);
        Ok(())
    }

    fn selection(&self, ev: Selection, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.selection.push(self.take_offer(ev.id)?);
        Ok(())
    }

    fn finished(&self, _ev: Finished, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn primary_selection(&self, ev: PrimarySelection, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.primary_selection.push(self.take_offer(ev.id)?);
        Ok(())
    }
}

impl TestClient {
    pub fn get_ext_data_control_device(&self, seat: &TestSeat) -> Rc<TestExtDataControlDevice> {
        let client = &self.client;
        let id = client.send_ext_data_control_manager_v1_get_data_device(seat.id);
        let dev = Rc::new(TestExtDataControlDevice {
            id,
            client: client.clone(),
            pending_offer: Default::default(),
            selection: Default::default(),
            primary_selection: Default::default(),
        });
        client.set_synthetic_event_handler(id, &dev);
        dev
    }
}
