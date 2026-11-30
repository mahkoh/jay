use crate::async_engine::AsyncEngine;
use crate::async_engine::SpawnedFuture;
use crate::io_uring::IoUring;
use crate::utils::buf::Buf;
use crate::utils::clonecell::CloneCell;
use crate::utils::errorfmt::ErrorFmt;
use crate::utils::fx_hash::FHashSet;
use crate::utils::hash_map_ext::HashSetExt;
use crate::utils::murmur_hash2::murmur_hash2;
use crate::utils::udev::UdevDevice;
use crate::utils::udev::UdevError;
use jay_algorithms::oserror::OsErrorExt2;
use jay_proc::Pod;
use std::collections::VecDeque;
use std::mem;
use std::rc::Rc;
use uapi::OwnedFd;
use uapi::Ustring;
use uapi::c;

const UDEV_MONITOR_MAGIC: u32 = 0xfeedcafe;

#[repr(C)]
#[derive(Copy, Clone, Pod)]
struct MonitorNetlinkHeader {
    prefix: [u8; 8],
    magic: u32,
    header_size: u32,
    properties_off: u32,
    properties_len: u32,
    filter_subsystem_hash: u32,
    filter_devtype_hash: u32,
    filter_tag_bloom_hi: u32,
    filter_tag_bloom_lo: u32,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum UdevAction {
    Add,
    Change,
}

pub trait UdevMonitorOwner: 'static {
    fn event(self: Rc<Self>, device: UdevDevice, action: UdevAction);
}

pub struct UdevMonitor {
    _future: SpawnedFuture<()>,
    shared: Rc<Shared>,
}

struct Shared {
    socket: Rc<OwnedFd>,
    owner: CloneCell<Option<Rc<dyn UdevMonitorOwner>>>,
    subsystems: FHashSet<Vec<u8>>,
    ring: Rc<IoUring>,
}

#[expect(unused)]
pub fn udev_monitor(
    eng: &Rc<AsyncEngine>,
    ring: &Rc<IoUring>,
    subsystems: &[&[u8]],
    owner: Rc<dyn UdevMonitorOwner>,
) -> Result<UdevMonitor, UdevError> {
    let socket = create_socket()?;
    attach_filter(&socket, subsystems)?;
    let shared = Rc::new(Shared {
        socket: Rc::new(socket),
        owner: CloneCell::new(Some(owner)),
        subsystems: subsystems.iter().map(|s| s.to_vec()).collect(),
        ring: ring.clone(),
    });
    let future = eng.spawn("udev monitor", shared.clone().run());
    Ok(UdevMonitor {
        _future: future,
        shared,
    })
}

impl Drop for UdevMonitor {
    fn drop(&mut self) {
        self.shared.owner.take();
    }
}

impl Shared {
    async fn run(self: Rc<Self>) {
        let mut buf = Buf::new(0);
        loop {
            if let Err(e) = self.run_once(&mut buf).await {
                log::error!("Udev receiver failed: {}", ErrorFmt(e));
                break;
            }
        }
    }

    async fn run_once(&self, buf: &mut Buf) -> Result<(), UdevError> {
        let size = self
            .ring
            .peekmsg(&self.socket)
            .await
            .map_err(UdevError::PeekMessage)?;
        if size > buf.len() {
            *buf = Buf::new(size);
        }
        let len = self
            .ring
            .recvmsg(&self.socket, &mut [buf.clone()], &mut VecDeque::new())
            .await
            .map_err(UdevError::ReceiveMessage)?;
        let msg = &buf[..len];
        match self.parse(msg) {
            Ok(Some((device, action))) => {
                if let Some(owner) = self.owner.get() {
                    owner.event(device, action);
                }
            }
            Ok(None) => {}
            Err(e) => {
                log::error!("Could not parse udev message: {}", ErrorFmt(e));
            }
        }
        Ok(())
    }

    fn parse(&self, msg: &[u8]) -> Result<Option<(UdevDevice, UdevAction)>, UdevError> {
        let header: MonitorNetlinkHeader =
            uapi::pod_read_init(msg).map_err(|_| UdevError::MessageTooShort)?;
        if header.prefix != *b"libudev\0" {
            return Err(UdevError::NoPrefix);
        }
        if header.magic != UDEV_MONITOR_MAGIC.to_be() {
            return Err(UdevError::InvalidMagic);
        }
        let properties_off = header.properties_off as usize;
        let Some(properties) = msg.get(properties_off..) else {
            return Err(UdevError::InvalidPropertiesOffset);
        };
        let mut device = UdevDevice {
            initialized: true,
            ..Default::default()
        };
        let props = device.parse(properties);
        let (Some(devpath), Some(action), Some(subsystem)) =
            (props.devpath, props.action, &device.subsystem)
        else {
            return Err(UdevError::MissingProperty);
        };
        let action = match action {
            b"add" => UdevAction::Add,
            b"change" => UdevAction::Change,
            _ => return Ok(None),
        };
        if self.subsystems.not_contains(subsystem.as_bytes()) {
            return Ok(None);
        }
        device.syspath = Ustring::from_vec([b"/sys", devpath].concat());
        Ok(Some((device, action)))
    }
}

fn create_socket() -> Result<OwnedFd, UdevError> {
    let socket = uapi::socket(
        c::AF_NETLINK,
        c::SOCK_RAW | c::SOCK_CLOEXEC | c::SOCK_NONBLOCK,
        c::NETLINK_KOBJECT_UEVENT,
    )
    .map_os_err(UdevError::CreateSocket)?;
    let mut addr: c::sockaddr_nl = uapi::pod_zeroed();
    addr.nl_family = c::AF_NETLINK as _;
    addr.nl_groups = 2;
    uapi::bind(socket.raw(), &addr).map_os_err(UdevError::Bind)?;
    let rcvbuf: c::c_int = 128 * 1024 * 1024;
    let _ = uapi::setsockopt(socket.raw(), c::SOL_SOCKET, c::SO_RCVBUF, &rcvbuf);
    Ok(socket)
}

fn attach_filter(socket: &OwnedFd, subsystems: &[&[u8]]) -> Result<(), UdevError> {
    const FWD: u32 = !0;
    const DROP: u32 = 0;
    let op = |code: u32, k: u32, jt: u8, jf: u8| c::sock_filter {
        code: code as u16,
        jt,
        jf,
        k,
    };
    let load = c::BPF_LD | c::BPF_W | c::BPF_ABS;
    let jeq = c::BPF_JMP | c::BPF_JEQ | c::BPF_K;
    let ret = c::BPF_RET | c::BPF_K;
    let magic = mem::offset_of!(MonitorNetlinkHeader, magic) as u32;
    let hash = mem::offset_of!(MonitorNetlinkHeader, filter_subsystem_hash) as u32;
    let mut ins = vec![
        op(load, magic, 0, 0),
        op(jeq, UDEV_MONITOR_MAGIC, 1, 0),
        op(ret, DROP, 0, 0),
    ];
    for subsystem in subsystems {
        ins.extend([
            op(load, hash, 0, 0),
            op(jeq, murmur_hash2(subsystem, 0), 0, 1),
            op(ret, FWD, 0, 0),
        ]);
    }
    ins.push(op(ret, DROP, 0, 0));
    let filter = c::sock_fprog {
        len: ins.len() as u16,
        filter: ins.as_mut_ptr(),
    };
    uapi::setsockopt(socket.raw(), c::SOL_SOCKET, c::SO_ATTACH_FILTER, &filter)
        .map_os_err(UdevError::AttachFilter)
}
