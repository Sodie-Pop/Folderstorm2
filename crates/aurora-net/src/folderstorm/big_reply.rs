//! Large replies, read away from the network's threads.
//!
//! The session loop, which reads the circuits' packets, shares its three
//! threads with every request. Reading the LLSD of 5,000 items takes 78 ms and
//! 50,000 items 770 ms (measured): a few of them together kept the packets
//! waiting. A small reply is still read on the spot, which costs less than
//! handing it over.

use tokio::sync::Semaphore;

/// From this size on (about 7 ms of reading) a reply is handed over.
const BIG: usize = 256 * 1024;

/// How much a compressed document grows, roughly.
const GZIP_GROWTH: usize = 8;

/// Two at once: each holds its text and its tree in memory.
static READERS: Semaphore = Semaphore::const_new(2);

fn is_big(body: &[u8]) -> bool {
    let growth = if body.starts_with(&[0x1f, 0x8b]) { GZIP_GROWTH } else { 1 };
    body.len().saturating_mul(growth) >= BIG
}

/// What `read` makes of `body`. A panic of `read` goes on in the caller, as
/// if it had been called there.
pub(crate) async fn read<T: Send + 'static>(body: Vec<u8>, read: impl FnOnce(Vec<u8>) -> T + Send + 'static) -> T {
    if !is_big(&body) {
        return read(body);
    }
    // (never closed; the turn ends with the job, even when nobody waits for
    // it any more)
    let turn = READERS.acquire().await;
    let job = tokio::task::spawn_blocking(move || {
        let _turn = turn;
        read(body)
    });
    match job.await {
        Ok(read) => read,
        Err(e) => match e.try_into_panic() {
            Ok(panic) => std::panic::resume_unwind(panic),
            // the runtime is ending: this task ends with it
            Err(_) => std::future::pending().await,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::{ThreadId, current};

    async fn reader_of(body: Vec<u8>) -> ThreadId {
        read(body, |_| current().id()).await
    }

    #[tokio::test]
    async fn only_a_big_reply_leaves_the_thread() {
        let here = current().id();
        assert_eq!(reader_of(vec![b' '; BIG - 1]).await, here);
        assert_ne!(reader_of(vec![b' '; BIG]).await, here);
        let mut gzip = vec![0; BIG / GZIP_GROWTH];
        gzip[..2].copy_from_slice(&[0x1f, 0x8b]);
        assert_ne!(reader_of(gzip).await, here, "a compressed reply counts for what it holds");
    }

    #[tokio::test]
    #[should_panic(expected = "bad reply")]
    async fn a_panic_reaches_the_caller() {
        read(vec![0; BIG], |_| -> () { panic!("bad reply") }).await;
    }

    #[tokio::test]
    async fn no_more_than_two_at_once() {
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
        static NOW: AtomicUsize = AtomicUsize::new(0);
        static MOST: AtomicUsize = AtomicUsize::new(0);
        let mut reads = tokio::task::JoinSet::new();
        for _ in 0..6 {
            reads.spawn(read(vec![0; BIG], |_| {
                MOST.fetch_max(NOW.fetch_add(1, SeqCst) + 1, SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(10));
                NOW.fetch_sub(1, SeqCst);
            }));
        }
        while let Some(done) = reads.join_next().await {
            done.expect("read");
        }
        assert!(MOST.load(SeqCst) <= 2);
    }
}
