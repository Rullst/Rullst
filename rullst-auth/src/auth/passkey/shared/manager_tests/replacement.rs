//! The opt-in limit of one pending ceremony per binding and kind.
use super::*;

fn replacing(store: &MemoryStore) -> SharedPasskeyAuth<MemoryStore> {
    manager(store).with_one_pending_per_binding().unwrap()
}

#[tokio::test]
async fn ceremonies_accumulate_per_binding_by_default() {
    let store = MemoryStore::new();
    let manager = manager(&store);
    let bound = binding();
    for _ in 0..3 {
        manager
            .start_register(&bound, "alice", "Alice")
            .await
            .unwrap();
    }
    assert_eq!(store.pending(), 3);
}

#[tokio::test]
async fn a_new_ceremony_replaces_the_bindings_pending_one_of_that_kind() {
    let store = MemoryStore::new();
    let manager = replacing(&store);
    let bound = binding();
    let (_, first) = manager
        .start_register(&bound, "alice", "Alice")
        .await
        .unwrap();
    let (_, second) = manager
        .start_register(&bound, "alice", "Alice")
        .await
        .unwrap();
    assert_eq!(store.pending(), 1, "issuing twice leaves one pending row");

    // The replaced challenge can no longer complete; the latest one can.
    let fixture = fixture_for(&first);
    assert_eq!(
        manager
            .finish_register(&bound, &fixture.credential, &first)
            .await
            .unwrap_err(),
        Error::Rejected
    );
    let fixture = fixture_for(&second);
    let passkey = manager
        .finish_register(&bound, &fixture.credential, &second)
        .await
        .unwrap();
    assert_eq!(store.pending(), 0);

    // The other kind and other sessions keep their own pending ceremony.
    let other_session =
        PasskeyBinding::new("tenant-a", "subject-a", "session-b", vec![7; 32]).unwrap();
    manager
        .start_register(&bound, "alice", "Alice")
        .await
        .unwrap();
    manager
        .start_register(&other_session, "alice", "Alice")
        .await
        .unwrap();
    let allowed = std::slice::from_ref(&passkey);
    manager.start_authenticate(&bound, allowed).await.unwrap();
    assert_eq!(store.pending(), 3);
    manager.start_authenticate(&bound, allowed).await.unwrap();
    assert_eq!(store.pending(), 3);
}

#[tokio::test]
async fn a_store_without_replacement_is_refused() {
    let store = MemoryStore {
        replacing: false,
        ..MemoryStore::new()
    };
    assert_eq!(
        manager(&store).with_one_pending_per_binding().err(),
        Some(Error::Configuration)
    );
}
