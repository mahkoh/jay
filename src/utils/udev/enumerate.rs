use crate::utils::udev::UdevDevice;
use crate::utils::udev::UdevError;
use jay_algorithms::oserror::OsError;
use jay_algorithms::oserror::OsErrorExt2;
use uapi::AsUstr;
use uapi::c;

#[expect(unused)]
pub fn udev_enumerate(subsystems: &[&[u8]]) -> Result<Vec<UdevDevice>, UdevError> {
    let mut devices = vec![];
    for &subsystem in subsystems {
        scan_dir(
            [b"/sys/bus/", subsystem, b"/devices/"].concat(),
            &mut devices,
        )?;
        scan_dir([b"/sys/class/", subsystem, b"/"].concat(), &mut devices)?;
    }
    Ok(devices)
}

fn scan_dir(path: Vec<u8>, devices: &mut Vec<UdevDevice>) -> Result<(), UdevError> {
    let mut dir = match uapi::opendir(path) {
        Ok(dir) => dir,
        Err(e) if e.0 == c::ENOENT => return Ok(()),
        Err(e) => return Err(UdevError::OpenDir(OsError(e.0))),
    };
    let fd = uapi::dirfd(&mut dir);
    while let Some(entry) = uapi::readdir(&mut dir) {
        let entry = entry.map_os_err(UdevError::ReadDir)?;
        let name = entry.name();
        if name.to_bytes().starts_with(b".") || !matches!(entry.d_type, c::DT_DIR | c::DT_LNK) {
            continue;
        }
        match UdevDevice::from_syspath(fd, name.as_ustr()) {
            Ok(dev) => devices.push(dev),
            Err(UdevError::DeviceNotFound | UdevError::NoUeventFile) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
