use crate::utils::errorfmt::ErrorFmt;
use crate::utils::udev::UdevDevice;
use jay_config::PciId;
use uapi::c;

#[derive(Default, Debug)]
pub struct UdevProps {
    pub syspath: Option<String>,
    pub devnode: Option<String>,
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub pci_id: Option<PciId>,
}

pub fn udev_props(dev_t: c::dev_t, depth: usize) -> UdevProps {
    let mut res = UdevProps::default();
    let mut dev = match UdevDevice::from_devnum(dev_t) {
        Ok(dev) => dev,
        Err(e) => {
            log::error!("{}", ErrorFmt(e));
            return res;
        }
    };
    res.devnode = dev.devnode().map(|s| s.display().to_string());
    for _ in 0..depth {
        dev = match dev.parent() {
            Some(dev) => dev,
            _ => {
                log::error!("The device has no parent");
                return res;
            }
        }
    }
    res.syspath = Some(dev.syspath().display().to_string());
    res.vendor = dev.vendor().map(|s| s.display().to_string());
    res.model = dev.model().map(|s| s.display().to_string());
    {
        let Some(id) = dev.pci_id() else { return res };
        let id = id.display().to_string();
        let Some(colon) = id.find(':') else {
            return res;
        };
        let vendor = &id[..colon];
        let model = &id[colon + 1..];
        let Ok(vendor) = u32::from_str_radix(vendor, 16) else {
            return res;
        };
        let Ok(model) = u32::from_str_radix(model, 16) else {
            return res;
        };
        res.pci_id = Some(PciId { vendor, model });
    }
    res
}
