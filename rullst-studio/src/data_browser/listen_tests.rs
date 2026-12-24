#![allow(clippy::unwrap_used)]

use super::*;

#[tokio::test]
async fn the_address_comes_from_a_bound_listener() {
    let (listener, address) = listen(0).await.unwrap();
    assert!(address.ip().is_loopback());
    assert_ne!(address.port(), 0);
    assert_eq!(listener.local_addr().unwrap(), address);
    // A port in use gives no address to print, only the error.
    let error = listen(address.port()).await.unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse);
    assert!(run_studio(address.port()).await.is_err());
}
