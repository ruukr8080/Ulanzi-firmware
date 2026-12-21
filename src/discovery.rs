use mdns_sd::{IfKind, IfPredicate, ServiceDaemon, ServiceInfo};
use std::{io, net::SocketAddrV4, time::Duration};

pub struct Advertisement {
    pub index: std::num::NonZeroU32,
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

pub fn publish(interface: &str, addr: SocketAddrV4) -> io::Result<Advertisement> {
    let ip = *addr.ip();
    let index = super::lan::current(interface)
        .filter(|endpoint| *endpoint.addr.ip() == ip)
        .ok_or(io::ErrorKind::AddrNotAvailable)?
        .index;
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
        index,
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
