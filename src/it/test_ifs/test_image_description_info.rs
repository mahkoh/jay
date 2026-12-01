use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::wire::WpImageDescriptionInfoV1Id;
use crate::wire::wp_image_description_info_v1::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestImageDescriptionInfo {
    pending: RefCell<TestImageDescriptionInfoData>,
    done: RefCell<Option<TestImageDescriptionInfoData>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TestImageDescriptionInfoData {
    pub icc_size: Option<u32>,
    pub primaries: Option<TestPrimaries>,
    pub primaries_named: Option<u32>,
    pub tf_power: Option<u32>,
    pub tf_named: Option<u32>,
    pub luminances: Option<TestLuminances>,
    pub target_primaries: Option<TestPrimaries>,
    pub target_luminance: Option<TestTargetLuminance>,
    pub target_max_cll: Option<u32>,
    pub target_max_fall: Option<u32>,
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TestPrimaries {
    pub r_x: i32,
    pub r_y: i32,
    pub g_x: i32,
    pub g_y: i32,
    pub b_x: i32,
    pub b_y: i32,
    pub w_x: i32,
    pub w_y: i32,
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TestLuminances {
    pub min_lum: u32,
    pub max_lum: u32,
    pub reference_lum: u32,
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TestTargetLuminance {
    pub min_lum: u32,
    pub max_lum: u32,
}

impl TestImageDescriptionInfo {
    pub fn new(client: &Rc<Client>, id: WpImageDescriptionInfoV1Id) -> Rc<Self> {
        let slf = Rc::new(Self {
            pending: Default::default(),
            done: Default::default(),
        });
        client.set_synthetic_event_handler(id, &slf);
        slf
    }

    pub fn info(&self) -> TestResult<TestImageDescriptionInfoData> {
        match self.done.borrow_mut().take() {
            Some(info) => Ok(info),
            None => bail!("Image description info is not done"),
        }
    }
}

synthetic_event_handler!(TestImageDescriptionInfo);

impl WpImageDescriptionInfoV1EventHandler for TestImageDescriptionInfo {
    type Error = TestErrorError;

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let info = self.pending.take();
        *self.done.borrow_mut() = Some(info);
        Ok(())
    }

    fn icc_file(&self, ev: IccFile, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().icc_size = Some(ev.icc_size);
        Ok(())
    }

    fn primaries(&self, ev: Primaries, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().primaries = Some(TestPrimaries {
            r_x: ev.r_x,
            r_y: ev.r_y,
            g_x: ev.g_x,
            g_y: ev.g_y,
            b_x: ev.b_x,
            b_y: ev.b_y,
            w_x: ev.w_x,
            w_y: ev.w_y,
        });
        Ok(())
    }

    fn primaries_named(&self, ev: PrimariesNamed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().primaries_named = Some(ev.primaries);
        Ok(())
    }

    fn tf_power(&self, ev: TfPower, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().tf_power = Some(ev.eexp);
        Ok(())
    }

    fn tf_named(&self, ev: TfNamed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().tf_named = Some(ev.tf);
        Ok(())
    }

    fn luminances(&self, ev: Luminances, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().luminances = Some(TestLuminances {
            min_lum: ev.min_lum,
            max_lum: ev.max_lum,
            reference_lum: ev.reference_lum,
        });
        Ok(())
    }

    fn target_primaries(&self, ev: TargetPrimaries, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().target_primaries = Some(TestPrimaries {
            r_x: ev.r_x,
            r_y: ev.r_y,
            g_x: ev.g_x,
            g_y: ev.g_y,
            b_x: ev.b_x,
            b_y: ev.b_y,
            w_x: ev.w_x,
            w_y: ev.w_y,
        });
        Ok(())
    }

    fn target_luminance(&self, ev: TargetLuminance, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().target_luminance = Some(TestTargetLuminance {
            min_lum: ev.min_lum,
            max_lum: ev.max_lum,
        });
        Ok(())
    }

    fn target_max_cll(&self, ev: TargetMaxCll, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().target_max_cll = Some(ev.max_cll);
        Ok(())
    }

    fn target_max_fall(&self, ev: TargetMaxFall, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().target_max_fall = Some(ev.max_fall);
        Ok(())
    }
}
