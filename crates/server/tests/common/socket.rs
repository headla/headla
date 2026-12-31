//! The served app on a real socket, for the tests that talk to it with raw bytes.

use headla_api::Edge;
use headla_services::Services;
use std::net::SocketAddr;
use std::sync::Arc;

/// Serve the app of `services` on a free port as `headla serve` does; the address.
pub async fn serve(services: Arc<Services>) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let edge = Edge::standard(&services);
    tokio::spawn(headla::connections::serve(listener, services, edge));
    addr
}
