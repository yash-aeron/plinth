use crate::LanPeer;
use library_db::DeviceIdentity;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::net::UdpSocket;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const SERVICE_TYPE: &str = "_plinth._tcp.local.";

pub struct MdnsDiscovery {
    daemon: Option<ServiceDaemon>,
    pub peers: Arc<Mutex<HashMap<String, LanPeer>>>,
}

impl MdnsDiscovery {
    pub fn start(identity: &DeviceIdentity, port: u16) -> Self {
        let peers = Arc::new(Mutex::new(HashMap::new()));
        let Ok(daemon) = ServiceDaemon::new() else {
            return Self {
                daemon: None,
                peers,
            };
        };

        let host_ip = local_lan_ipv4();
        let host_name = format!("{}.local.", identity.device_id);
        let mut props = HashMap::new();
        props.insert("id".to_string(), identity.device_id.clone());
        props.insert("name".to_string(), identity.name.clone());
        props.insert("platform".to_string(), identity.platform.clone());

        if let Ok(info) = ServiceInfo::new(
            SERVICE_TYPE,
            &identity.device_id,
            &host_name,
            &host_ip,
            port,
            props,
        ) {
            let _ = daemon.register(info.enable_addr_auto());
        }

        if let Ok(rx) = daemon.browse(SERVICE_TYPE) {
            let peers_clone = Arc::clone(&peers);
            let self_id = identity.device_id.clone();
            std::thread::Builder::new()
                .name("plinth-mdns-browser".into())
                .spawn(move || {
                    while let Ok(ev) = rx.recv() {
                        match ev {
                            ServiceEvent::ServiceResolved(resolved) => {
                                let props = resolved.get_properties();
                                let id = props
                                    .get_property_val_str("id")
                                    .unwrap_or_else(|| resolved.get_fullname())
                                    .to_string();
                                if id == self_id {
                                    continue;
                                }
                                let name = props
                                    .get_property_val_str("name")
                                    .unwrap_or("Plinth Node")
                                    .to_string();
                                let platform = props
                                    .get_property_val_str("platform")
                                    .unwrap_or("unknown")
                                    .to_string();
                                let addr = resolved
                                    .get_addresses_v4()
                                    .into_iter()
                                    .next()
                                    .map(|ip| ip.to_string())
                                    .or_else(|| {
                                        resolved
                                            .get_addresses()
                                            .into_iter()
                                            .next()
                                            .map(|ip| ip.to_string())
                                    })
                                    .unwrap_or_default();
                                if addr.is_empty() {
                                    continue;
                                }
                                let peer = LanPeer {
                                    device_id: id.clone(),
                                    name,
                                    platform,
                                    address: addr,
                                    port: resolved.get_port(),
                                    paired: false,
                                    online: true,
                                    last_seen_unix: unix_now(),
                                };
                                if let Ok(mut map) = peers_clone.lock() {
                                    map.insert(id, peer);
                                }
                            }
                            ServiceEvent::ServiceRemoved(_, fullname) => {
                                let short = fullname
                                    .split('.')
                                    .next()
                                    .unwrap_or(&fullname)
                                    .to_string();
                                if let Ok(mut map) = peers_clone.lock() {
                                    map.remove(&short);
                                    map.remove(&fullname);
                                }
                            }
                            _ => {}
                        }
                    }
                })
                .ok();
        }

        Self {
            daemon: Some(daemon),
            peers,
        }
    }
}

impl Drop for MdnsDiscovery {
    fn drop(&mut self) {
        if let Some(ref d) = self.daemon {
            let _ = d.shutdown();
        }
    }
}

pub fn local_lan_ipv4() -> String {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return "127.0.0.1".into();
    };
    if sock.connect("8.8.8.8:80").is_err() {
        return "127.0.0.1".into();
    }
    sock.local_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".into())
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
