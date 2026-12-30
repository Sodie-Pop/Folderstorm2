//! How long a capability request may take, reply included, when it has no
//! limit of its own.
//!
//! The capabilities client only limits the connection: a simulator that takes
//! a request and never answers it held the task, and what waits for it, for
//! ever. The Legacy Viewer always has a limit: llcorehttp's
//! HTTP_REQUEST_TIMEOUT_DEFAULT is 30 s, with retries, and the inventory asks
//! for more (`setTransferTimeout(300)`, llinventorymodel.cpp).
//!
//! The limit covers the whole reply, so it is longer here than the Legacy
//! Viewer's: there is no retry behind it. A change (POST, PUT, DELETE) that
//! runs out of time may still have been made by the server.

use crate::probe::HttpKind;
use std::time::Duration;

/// Any capability request but an inventory read.
pub(crate) const REPLY: Duration = Duration::from_secs(60);

/// An inventory read: up to tens of megabytes, on a slow line too.
pub(crate) const INVENTORY_REPLY: Duration = Duration::from_secs(300);

/// The limit of a request of this kind.
pub(crate) fn reply(kind: HttpKind) -> Duration {
    match kind {
        HttpKind::Inventory => INVENTORY_REPLY,
        _ => REPLY,
    }
}

/// The GET of an LLSD document, for the caller to send and read.
pub(crate) fn get(http: &reqwest::Client, url: &str) -> reqwest::RequestBuilder {
    http.get(url).header("Accept", "application/llsd+xml").timeout(REPLY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_llsd::Llsd;

    /// A server that takes every connection and never answers.
    async fn silent_server() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("port");
        let url = format!("http://{}/cap", listener.local_addr().expect("address"));
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((stream, _)) = listener.accept().await {
                held.push(stream);
            }
        });
        url
    }

    /// The clock is paused: it jumps to the next timer whenever every task
    /// waits, so the test does not last the limits it checks.
    #[tokio::test(start_paused = true)]
    async fn a_silent_server_ends_every_capability_request() {
        let http = crate::test_http_client();
        let url = silent_server().await;
        let body = Llsd::Undef;
        let took = |started: tokio::time::Instant| started.elapsed().as_secs();

        let started = tokio::time::Instant::now();
        assert!(crate::caps::post_llsd(&http, &url, &body).await.is_err());
        assert_eq!(took(started), 60);

        let started = tokio::time::Instant::now();
        assert!(crate::caps::get_llsd(&http, &url).await.is_err());
        assert_eq!(took(started), 60);

        let started = tokio::time::Instant::now();
        assert!(crate::caps::post_llsd_as(&http, &url, &body, HttpKind::Inventory).await.is_err());
        assert_eq!(took(started), 300, "an inventory read is given longer");
    }

    /// `send_cap_body` is for requests that bring their own limit.
    #[tokio::test(start_paused = true)]
    async fn a_request_keeps_its_own_limit() {
        let http = crate::test_http_client();
        let url = silent_server().await;
        let started = tokio::time::Instant::now();
        let request = http.post(&url).timeout(Duration::from_secs(150));
        assert!(crate::caps::send_cap_body(request, &Llsd::Undef).await.is_err());
        assert_eq!(started.elapsed().as_secs(), 150);
    }
}
