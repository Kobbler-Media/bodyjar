pub mod mpeg;
pub mod net;
pub mod resources;

use bdj_vm::Machine;

use std::sync::Arc;

use crate::session::Session;

/// The resource package, used as the log source.
pub const PKG: &str = "org/davic/resources";
pub const RESOURCE_CLIENT: &str = "org/davic/resources/ResourceClient";
pub const RESOURCE_PROXY: &str = "org/davic/resources/ResourceProxy";
pub const RESOURCE_SERVER: &str = "org/davic/resources/ResourceServer";
pub const RESOURCE_STATUS_EVENT: &str = "org/davic/resources/ResourceStatusEvent";
pub const RESOURCE_STATUS_LISTENER: &str = "org/davic/resources/ResourceStatusListener";

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = vec![
        (RESOURCE_CLIENT, resources::resource_client_bytes()),
        (RESOURCE_PROXY, resources::resource_proxy_bytes()),
        (RESOURCE_SERVER, resources::resource_server_bytes()),
        (
            RESOURCE_STATUS_EVENT,
            resources::resource_status_event_bytes(),
        ),
        (
            RESOURCE_STATUS_LISTENER,
            resources::resource_status_listener_bytes(),
        ),
    ];
    out.push((
        mpeg::NOT_AUTHORIZED_INTERFACE,
        mpeg::not_authorized_interface_bytes(),
    ));
    out.push((
        mpeg::NOT_AUTHORIZED_EXCEPTION,
        mpeg::not_authorized_exception_bytes(),
    ));
    out
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    resources::register(machine, Arc::clone(&session));
    mpeg::register(machine, Arc::clone(&session));
}