//! The circuits' socket, ready for its first datagram.
//!
//! tokio learns that a new socket can be written from the system's event
//! queue, a few microseconds after the bind: a `try_send_to` before that is
//! refused (`WouldBlock`) without a try. The login's first packet
//! (UseCircuitCode) was then only sent as a resend, 5 s later: measured on
//! Linux, 8 logins of 60.

use std::time::Duration;
use tokio::net::UdpSocket;

/// The longest wait. Past it the login goes on as before: the packet is
/// resent if this one was refused.
const LONGEST: Duration = Duration::from_secs(1);

/// Waits until the socket can be written, `LONGEST` at most.
pub(crate) async fn ready(sock: &UdpSocket) {
    match tokio::time::timeout(LONGEST, sock.writable()).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => log::warn!("the circuits' socket is not ready to send: {e}"),
        Err(_) => log::warn!("the circuits' socket is not ready to send after {} s", LONGEST.as_secs()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 3)]
    async fn the_first_datagram_is_never_refused() {
        let peer = UdpSocket::bind("127.0.0.1:0").await.expect("peer");
        let to = peer.local_addr().expect("address");
        for _ in 0..200 {
            let sock = UdpSocket::bind("127.0.0.1:0").await.expect("socket");
            ready(&sock).await;
            assert_eq!(sock.try_send_to(b"hello", to).expect("sent at once"), 5);
        }
    }
}
