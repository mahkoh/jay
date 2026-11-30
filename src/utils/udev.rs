use crate::io_uring::IoUringError;
use crate::utils::read_ext::ReadExt;
use bstr::ByteSlice;
use io::ErrorKind;
use isnt::std_1::primitive::IsntSliceExt;
use jay_algorithms::oserror::OsError;
use jay_algorithms::oserror::OsErrorExt2;
use std::io;
use std::str;
use thiserror::Error;
use uapi::Bstr;
use uapi::Errno;
use uapi::IntoUstr;
use uapi::Ustr;
use uapi::Ustring;
use uapi::c;
use uapi::format_ustr;

pub mod enumerate;
pub mod monitor;

#[derive(Debug, Error)]
pub enum UdevError {
    #[error("Could not create a netlink socket")]
    CreateSocket(#[source] OsError),
    #[error("Could not bind the netlink socket")]
    Bind(#[source] OsError),
    #[error("Could not attach the socket filter")]
    AttachFilter(#[source] OsError),
    #[error("Could not peek a message")]
    PeekMessage(#[source] IoUringError),
    #[error("Could not receive a message")]
    ReceiveMessage(#[source] IoUringError),
    #[error("The message is too short")]
    MessageTooShort,
    #[error("The message does not have the libudev prefix")]
    NoPrefix,
    #[error("The message has an invalid magic")]
    InvalidMagic,
    #[error("The properties offset of the message is out of bounds")]
    InvalidPropertiesOffset,
    #[error("The message lacks DEVPATH, SUBSYSTEM, or ACTION")]
    MissingProperty,
    #[error("The device does not exist")]
    DeviceNotFound,
    #[error("Could not resolve the syspath")]
    ResolveSyspath(#[source] OsError),
    #[error("The device has no uevent file")]
    NoUeventFile,
    #[error("Could not open a sysfs directory")]
    OpenDir(#[source] OsError),
    #[error("Could not read a sysfs directory")]
    ReadDir(#[source] OsError),
}

#[derive(Default)]
struct Properties<'a> {
    devpath: Option<&'a [u8]>,
    action: Option<&'a [u8]>,
}

#[derive(Default)]
pub struct UdevDevice {
    syspath: Ustring,
    subsystem: Option<Ustring>,
    devnode: Option<Ustring>,
    devnum: c::dev_t,
    pci_id: Option<Ustring>,
    initialized: bool,
    vendor: Option<Ustring>,
    model: Option<Ustring>,
}

impl UdevDevice {
    fn from_syspath(dir: c::c_int, path: &Ustr) -> Result<Self, UdevError> {
        let dir = match uapi::openat(dir, path, c::O_PATH | c::O_DIRECTORY | c::O_CLOEXEC, 0) {
            Ok(dir) => dir,
            Err(Errno(c::ENOENT | c::ENOTDIR)) => return Err(UdevError::DeviceNotFound),
            Err(e) => return Err(UdevError::ResolveSyspath(OsError(e.0))),
        };
        let uevent = match read_file(dir.raw(), "uevent") {
            Ok(uevent) => uevent,
            Err(e) if e.kind() == ErrorKind::NotFound => return Err(UdevError::NoUeventFile),
            Err(_) => vec![],
        };
        let link = format_ustr!("/proc/self/fd/{}", dir.raw());
        let syspath = uapi::read_link_to_new_ustring(c::AT_FDCWD, &link)
            .map_os_err(UdevError::ResolveSyspath)?;
        let mut dev = Self {
            syspath,
            ..Default::default()
        };
        dev.parse(&uevent);
        if dev.subsystem.is_none()
            && let Ok(target) = uapi::read_link_to_new_ustring(dir.raw(), "subsystem")
            && let Some(name) = target.as_path().file_name()
        {
            dev.subsystem = Some(Bstr::from_os_str(name).to_ustring());
        }
        if let Some(path) = dev.database_path()
            && let Ok(database) = read_file(c::AT_FDCWD, &path)
        {
            dev.initialized = true;
            dev.parse(&database);
        }
        Ok(dev)
    }

    #[expect(unused)]
    pub fn from_devnum(devnum: c::dev_t) -> Result<Self, UdevError> {
        let major = uapi::major(devnum);
        let minor = uapi::minor(devnum);
        let syspath = format_ustr!("/sys/dev/char/{major}:{minor}");
        Self::from_syspath(c::AT_FDCWD, &syspath)
    }

    fn parse<'a>(&mut self, properties: &'a [u8]) -> Properties<'a> {
        let mut props = Properties::default();
        let mut major = None;
        let mut minor = None;
        for entry in properties.split(|&b| matches!(b, 0 | b'\n')) {
            let Some((key, val)) = entry
                .strip_prefix(b"E:")
                .unwrap_or(entry)
                .split_once_str(b"=")
            else {
                continue;
            };
            match key {
                b"MAJOR" => major = parse_number(val),
                b"MINOR" => minor = parse_number(val),
                b"DEVPATH" if val.starts_with(b"/") => props.devpath = Some(val),
                b"SUBSYSTEM" => self.subsystem = property(val),
                b"DEVNAME" => self.devnode = Some(devnode(val)),
                b"ACTION" if !val.is_empty() => props.action = Some(val),
                b"PCI_ID" => self.pci_id = property(val),
                b"ID_VENDOR_FROM_DATABASE" => self.vendor = property(val),
                b"ID_MODEL_FROM_DATABASE" => self.model = property(val),
                _ => {}
            }
        }
        if let Some(major) = major {
            self.devnum = uapi::makedev(major, minor.unwrap_or(0));
        }
        props
    }

    fn database_path(&self) -> Option<Ustring> {
        let major = uapi::major(self.devnum);
        if major > 0 {
            let minor = uapi::minor(self.devnum);
            return Some(format_ustr!("/run/udev/data/c{major}:{minor}"));
        }
        let subsystem = self.subsystem.as_ref()?;
        let path = [&b"/run/udev/data/+"[..], subsystem, b":", self.sysname()].concat();
        Some(path.into())
    }

    pub fn sysname(&self) -> &Ustr {
        Ustr::from_os_str(self.syspath.as_path_with_nul().file_name().unwrap()).unwrap()
    }

    #[expect(unused)]
    pub fn syspath(&self) -> &Ustr {
        &self.syspath
    }

    #[expect(unused)]
    pub fn devnode(&self) -> Option<&Ustr> {
        self.devnode.as_deref()
    }

    #[expect(unused)]
    pub fn subsystem(&self) -> Option<&Ustr> {
        self.subsystem.as_deref()
    }

    #[expect(unused)]
    pub fn devnum(&self) -> c::dev_t {
        self.devnum
    }

    #[expect(unused)]
    pub fn parent(&self) -> Option<UdevDevice> {
        let mut path = self.syspath().as_path();
        loop {
            path = path.parent()?;
            if let Ok(dev) = Self::from_syspath(c::AT_FDCWD, &path.into_ustr()) {
                return Some(dev);
            }
        }
    }

    #[expect(unused)]
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    #[expect(unused)]
    pub fn vendor(&self) -> Option<&Ustr> {
        self.vendor.as_deref()
    }

    #[expect(unused)]
    pub fn model(&self) -> Option<&Ustr> {
        self.model.as_deref()
    }

    #[expect(unused)]
    pub fn pci_id(&self) -> Option<&Ustr> {
        self.pci_id.as_deref()
    }
}

fn read_file<'a>(dir: c::c_int, path: impl IntoUstr<'a>) -> Result<Vec<u8>, io::Error> {
    uapi::openat(dir, path, c::O_RDONLY | c::O_CLOEXEC, 0)?.read_to_vec()
}

fn parse_number(value: &[u8]) -> Option<u64> {
    str::from_utf8(value).ok()?.parse().ok()
}

fn devnode(devname: &[u8]) -> Ustring {
    if devname.starts_with(b"/") {
        return devname.into_ustr().into_owned();
    }
    [b"/dev/", devname].concat().into()
}

fn property(value: &[u8]) -> Option<Ustring> {
    value.is_not_empty().then(|| value.into_ustr().into_owned())
}
