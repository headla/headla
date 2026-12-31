//! The network as the core sees it: the transport rules (`transport`: what may be reached without
//! encryption), a network of addresses (`cidr`), the trusted reverse proxies (`proxies`: whose forwarded address is
//! believed), the machines that are never called (`outbound`), the hosts that may be called (`hosts`), the websites that may read the API from a browser (`origins`), the host names that can be the server's own
//! (`own_host`), the percent-encoding of a part of an address (`percent`), the check of a web address given as a setting (`address`) and the weights of what a client accepts (`accept`).

pub mod accept;
pub mod address;
pub mod cidr;
pub mod hosts;
pub mod origins;
pub mod outbound;
pub mod own_host;
pub mod percent;
pub mod proxies;
pub mod transport;
