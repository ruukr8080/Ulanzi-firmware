use super::lan::Endpoint;
use mdns_sd::{IfKind, IfPredicate, ServiceDaemon, ServiceInfo};
use std::{io, time::Duration};

pub struct Advertisement {
    daemon: ServiceDaemon,
    fullname: String,
}

impl Drop for Advertisement {
    fn drop(&mut self) {
        let timeout = Duration::from_secs(1);
        if let Ok(reply) = self.daemon.unregister(&self.fullname) {
            let _ = reply.recv_timeout(timeout);
        }
        if let Ok(reply) = self.daemon.shutdown() {
            let _ = reply.recv_timeout(timeout);
        }
    }
}

pub fn publish(interface: &str, bound: Endpoint) -> io::Result<Advertisement> {
    publish_if_current(bound, super::lan::current(interface), || {
        register(interface, bound)
    })
}

fn publish_if_current<T>(
    bound: Endpoint,
    current: Option<Endpoint>,
    register: impl FnOnce() -> io::Result<T>,
) -> io::Result<T> {
    if current != Some(bound) {
        return Err(io::ErrorKind::AddrNotAvailable.into());
    }
    register()
}

fn register(interface: &str, Endpoint { addr, index }: Endpoint) -> io::Result<Advertisement> {
    let ip = *addr.ip();
    let name = format!("neuzot-dial-{}", hex::encode(&super::random()[..8]));
    let mut info = ServiceInfo::new(
        "_neuzot-dial._tcp.local.",
        &name,
        &format!("{name}.local."),
        std::net::IpAddr::V4(ip),
        addr.port(),
        None,
    )
    .map_err(io::Error::other)?;
    let interface = interface.to_owned();
    let selected = IfKind::Predicate(IfPredicate::new(move |i| {
        i.index == Some(index.get()) && super::lan::candidate(&interface, i) == Some(ip)
    }));
    info.set_interfaces(vec![selected.clone()]);
    let ad = Advertisement {
        daemon: ServiceDaemon::new().map_err(io::Error::other)?,
        fullname: info.get_fullname().to_owned(),
    };
    ad.daemon
        .disable_interface(IfKind::All)
        .map_err(io::Error::other)?;
    ad.daemon
        .enable_interface(selected)
        .map_err(io::Error::other)?;
    ad.daemon.register(info).map_err(io::Error::other)?;
    Ok(ad)
}

#[test]
fn replaced_interface_never_registers_on_same_address() {
    let bound = Endpoint {
        addr: "192.168.1.42:39170".parse().unwrap(),
        index: 1.try_into().unwrap(),
    };
    let replacement = Endpoint {
        index: 2.try_into().unwrap(),
        ..bound
    };
    let result = publish_if_current(bound, Some(replacement), || -> io::Result<()> {
        panic!("registered on a replacement interface")
    });
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::AddrNotAvailable);
}
