//! A paid transaction confirms one order only, even when `payment_check`
//! answers `paid` for another one.

use super::binding::Bindings;
use super::tests::live;
use super::*;
use crate::OneOffPaymentState;
use axum::{Json, Router, extract::State, routing::post};
use serde_json::json;
use std::sync::{Arc, Mutex};

/// `(order_nsu, transaction_nsu, slug)` triples the fake treats as paid; with
/// `lenient`, every check is paid, as a provider that bound nothing would be.
#[derive(Clone, Default)]
struct Issued {
    paid: Arc<Mutex<Vec<(String, String, String)>>>,
    lenient: bool,
}

async fn fake(issued: Issued) -> String {
    let app = Router::new()
        .route(
            "/payment_check",
            post(
                |State(issued): State<Issued>, Json(body): Json<Value>| async move {
                    let field = |name: &str| body[name].as_str().unwrap_or_default().to_string();
                    let triple = (field("order_nsu"), field("transaction_nsu"), field("slug"));
                    let paid = issued.lenient || issued.paid.lock().unwrap().contains(&triple);
                    let amount = if paid { 15_000 } else { 0 };
                    Json(json!({
                        "success": true, "paid": paid, "amount": amount, "paid_amount": amount
                    }))
                },
            ),
        )
        .with_state(issued);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{address}")
}

fn order(reference: &str) -> OneOffCheckoutRequest {
    OneOffCheckoutRequest::new(
        reference,
        15_000,
        "BRL",
        "Aulas de novembro",
        "https://app.example/pagamento/retorno",
        "https://app.example/pagamento",
    )
    .unwrap()
}

fn paying(reference: &str, transaction: &str, slug: &str) -> PaymentNotification {
    PaymentNotification::new(reference)
        .unwrap()
        .with_transaction_id(transaction)
        .unwrap()
        .with_invoice_id(slug)
        .unwrap()
}

async fn confirm(
    provider: &InfinitePayProvider,
    reference: &str,
    transaction: &str,
    slug: &str,
) -> Result<OneOffPayment, CapitalError> {
    provider
        .confirm_one_off_payment(&order(reference), &paying(reference, transaction, slug))
        .await
}

// Each test uses its own transaction numbers: the record is process-wide.

#[tokio::test]
async fn a_transaction_paid_for_one_order_never_confirms_another() {
    let base = fake(Issued {
        lenient: true,
        ..Issued::default()
    })
    .await;
    let provider = live(&base);
    let first = confirm(&provider, "bind_order_a", "bind-t1", "bind-s1")
        .await
        .unwrap();
    assert_eq!(first.state(), OneOffPaymentState::Paid);
    // The lenient fake answers paid; the local record still refuses order B.
    assert!(matches!(
        confirm(&provider, "bind_order_b", "bind-t1", "bind-s1").await,
        Err(CapitalError::InvalidCharge(_))
    ));
    // Another adapter for the same handle shares the record.
    assert!(matches!(
        confirm(&live(&base), "bind_order_b", "bind-t1", "bind-s1").await,
        Err(CapitalError::InvalidCharge(_))
    ));
    // The webhook and the return URL may both confirm order A.
    for _ in 0..2 {
        let again = confirm(&provider, "bind_order_a", "bind-t1", "bind-s1")
            .await
            .unwrap();
        assert_eq!(again.state(), OneOffPaymentState::Paid);
    }
    // Order B paid with its own transaction is confirmed.
    let own = confirm(&provider, "bind_order_b", "bind-t2", "bind-s2")
        .await
        .unwrap();
    assert_eq!(own.state(), OneOffPaymentState::Paid);
}

#[tokio::test]
async fn honest_payments_confirm_when_the_provider_binds_the_identifiers() {
    let issued = Issued::default();
    issued.paid.lock().unwrap().extend([
        ("bind_strict_a".into(), "bind-t3".into(), "bind-s3".into()),
        ("bind_strict_b".into(), "bind-t4".into(), "bind-s4".into()),
        // A link paid twice: two transactions of one order.
        ("bind_strict_a".into(), "bind-t5".into(), "bind-s3".into()),
    ]);
    let provider = live(&fake(issued).await);
    // Presented for order B first, A's transaction is unpaid and records nothing.
    let replay = confirm(&provider, "bind_strict_b", "bind-t3", "bind-s3")
        .await
        .unwrap();
    assert_eq!(replay.state(), OneOffPaymentState::Unpaid);
    for (reference, transaction, slug) in [
        ("bind_strict_a", "bind-t3", "bind-s3"),
        ("bind_strict_b", "bind-t4", "bind-s4"),
        ("bind_strict_a", "bind-t5", "bind-s3"),
        ("bind_strict_a", "bind-t3", "bind-s3"),
    ] {
        let payment = confirm(&provider, reference, transaction, slug)
            .await
            .unwrap();
        assert_eq!(
            payment.state(),
            OneOffPaymentState::Paid,
            "{reference} {transaction}"
        );
    }
}

#[tokio::test]
async fn a_refused_confirmation_records_nothing() {
    let provider = live(&fake(Issued::default()).await);
    let unpaid = confirm(&provider, "bind_refused_b", "bind-t6", "bind-s6")
        .await
        .unwrap();
    assert_eq!(unpaid.state(), OneOffPaymentState::Unpaid);
    // A paid answer of another amount fails and records nothing either.
    let lenient = live(
        &fake(Issued {
            lenient: true,
            ..Issued::default()
        })
        .await,
    );
    let cheaper = order("bind_refused_c").with_quantity(2).unwrap();
    assert!(matches!(
        lenient
            .confirm_one_off_payment(&cheaper, &paying("bind_refused_c", "bind-t6", "bind-s6"))
            .await,
        Err(CapitalError::InvalidCharge(_))
    ));
    let paid = confirm(&lenient, "bind_refused_a", "bind-t6", "bind-s6")
        .await
        .unwrap();
    assert_eq!(paid.state(), OneOffPaymentState::Paid);
}

#[tokio::test]
async fn concurrent_confirmations_of_one_transaction_pay_one_order() {
    let base = fake(Issued {
        lenient: true,
        ..Issued::default()
    })
    .await;
    let tasks: Vec<_> = (0..8)
        .map(|index| {
            let provider = live(&base);
            tokio::spawn(async move {
                confirm(
                    &provider,
                    &format!("bind_race_{index}"),
                    "bind-t7",
                    "bind-s7",
                )
                .await
            })
        })
        .collect();
    let mut paid = 0;
    for task in tasks {
        match task.await.unwrap() {
            Ok(payment) if payment.is_paid() => paid += 1,
            Err(CapitalError::InvalidCharge(_)) => {}
            other => panic!("unexpected confirmation: {other:?}"),
        }
    }
    assert_eq!(paid, 1);
}

#[tokio::test]
async fn letter_case_does_not_make_a_new_transaction() {
    let base = fake(Issued {
        lenient: true,
        ..Issued::default()
    })
    .await;
    let provider = live(&base);
    let first = confirm(&provider, "bind_case_a", "BIND-T8", "bind-s8")
        .await
        .unwrap();
    assert_eq!(first.state(), OneOffPaymentState::Paid);
    let other_case = InfinitePayProvider::checkout("$LOJA")
        .unwrap()
        .with_api_base(base.as_str());
    for adapter in [&provider, &other_case] {
        assert!(matches!(
            confirm(adapter, "bind_case_b", "bind-t8", "bind-s8").await,
            Err(CapitalError::InvalidCharge(_))
        ));
    }
    let again = confirm(&other_case, "bind_case_a", "Bind-T8", "bind-s8")
        .await
        .unwrap();
    assert_eq!(again.state(), OneOffPaymentState::Paid);
}

#[test]
fn the_record_is_per_handle_and_ignores_letter_case() {
    let mut bindings = Bindings::new(8);
    assert!(bindings.bind("loja", "t1", "a"));
    assert!(bindings.bind("loja", "t1", "a"));
    assert!(!bindings.bind("loja", "t1", "b"));
    assert!(!bindings.bind("Loja", "T1", "b"));
    assert!(bindings.bind("LOJA", "T1", "a"));
    // Another merchant's transaction with the same number is unrelated.
    assert!(bindings.bind("outra", "t1", "b"));
    // The order reference is the application's own and compared exactly.
    assert!(!bindings.bind("loja", "t1", "A"));
}

#[test]
fn a_full_record_forgets_the_oldest_transaction_of_the_largest_handle() {
    let mut bindings = Bindings::new(4);
    assert!(bindings.bind("small", "s1", "a"));
    for transaction in ["b1", "b2", "b3"] {
        assert!(bindings.bind("big", transaction, "a"));
    }
    // Full: big's own oldest makes room, again and again; small keeps s1.
    for transaction in ["b4", "b5", "b6", "b7"] {
        assert!(bindings.bind("big", transaction, "a"));
    }
    assert!(!bindings.bind("small", "s1", "z"));
    assert!(bindings.bind("big", "b1", "z"));
    assert!(!bindings.bind("big", "b7", "z"));
    // A new handle takes its entry from the largest one, not from small.
    assert!(bindings.bind("third", "x1", "a"));
    assert!(!bindings.bind("small", "s1", "z"));
    assert!(!bindings.bind("third", "x1", "z"));
}

#[test]
fn on_a_tie_the_handle_being_recorded_gives_up_its_entry() {
    let mut bindings = Bindings::new(2);
    assert!(bindings.bind("first", "f1", "a"));
    assert!(bindings.bind("second", "s1", "a"));
    // Both hold one: the second's next transaction replaces its own oldest.
    assert!(bindings.bind("second", "s2", "a"));
    assert!(!bindings.bind("first", "f1", "z"));
    assert!(bindings.bind("second", "s1", "z"));
    // A capacity of zero still records the transaction being confirmed.
    let mut none = Bindings::new(0);
    assert!(none.bind("loja", "t1", "a"));
    assert!(!none.bind("loja", "t1", "b"));
}
