#![cfg(feature = "age-assurance")]

use ring::signature::{Ed25519KeyPair, KeyPair};
use rullst_privacy::age_assurance::*;
use std::sync::Arc;

struct FixedClock(i64);
impl AgeClock for FixedClock {
    fn now(&self) -> Result<i64, AgeError> {
        Ok(self.0)
    }
}

fn key(seed: u8) -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
}

fn issuer() -> TrustedIssuer {
    TrustedIssuer::new(
        "evaluated-issuer",
        "key-1",
        key(1).public_key().as_ref().try_into().unwrap(),
        [
            AgeMethod::SelfDeclaration,
            AgeMethod::FacialEstimation,
            AgeMethod::VerifiedAttribute,
        ],
    )
    .unwrap()
}

fn binding() -> SubjectBinding {
    SubjectBinding::new(
        "subject-opaque",
        "school-1",
        "session-ref",
        "academy",
        "restricted-action",
    )
    .unwrap()
}

fn policy() -> AgePolicy {
    AgePolicy::new("policy-v1", RiskLevel::Elevated, 18).unwrap()
}

fn challenge(method: AgeMethod) -> AgeChallenge {
    AgeChallenge::issue(&policy(), binding(), method, 1000).unwrap()
}

fn signed(challenge: &AgeChallenge, outcome: AgeOutcome) -> (Vec<u8>, Vec<u8>) {
    let payload = encode_attestation("evaluated-issuer", "key-1", challenge, outcome).unwrap();
    let signature = key(1)
        .sign(&signing_message(&payload).unwrap())
        .as_ref()
        .to_vec();
    (payload, signature)
}

fn verifier() -> AgeVerifier<MemoryReplayStore> {
    AgeVerifier::for_development(issuer(), MemoryReplayStore::new(100).unwrap())
}

#[cfg(feature = "challenge-tokens")]
#[path = "age_assurance/challenge_tokens.rs"]
mod challenge_tokens;
#[path = "age_assurance/clock.rs"]
mod clock;
#[path = "age_assurance/contracts.rs"]
mod contracts;
#[path = "age_assurance/declaration.rs"]
mod declaration;
#[cfg(feature = "postgres")]
#[path = "age_assurance/postgres/mod.rs"]
mod postgres;
#[path = "age_assurance/rejected_proofs.rs"]
mod rejected_proofs;
#[path = "age_assurance/replay.rs"]
mod replay;
#[cfg(feature = "sqlite")]
#[path = "age_assurance/sqlite.rs"]
mod sqlite;
#[path = "age_assurance/subject_limit.rs"]
mod subject_limit;

async fn assess<S: ReplayStore>(
    verifier: &AgeVerifier<S>,
    challenge: &AgeChallenge,
    clock: &impl AgeClock,
) -> Result<AgeAssessment, AgeError> {
    let (payload, signature) = signed(challenge, AgeOutcome::MeetsThreshold);
    verifier
        .verify_with_clock(
            &policy(),
            &binding(),
            challenge,
            &payload,
            &signature,
            clock,
        )
        .await
}

#[test]
fn public_method_permission_matches_the_complete_pilot_truth_table() {
    let methods = [
        AgeMethod::SelfDeclaration,
        AgeMethod::FacialEstimation,
        AgeMethod::VerifiedAttribute,
    ];
    for (risk, expected) in [
        (RiskLevel::Low, [true, true, true]),
        (RiskLevel::Elevated, [false, true, true]),
        (RiskLevel::Restricted, [false, false, true]),
    ] {
        let policy = AgePolicy::new("verus-pilot-contract", risk, 18).unwrap();
        for (method, allowed) in methods.into_iter().zip(expected) {
            assert_eq!(policy.permits(method), allowed, "{risk:?} / {method:?}");
        }
    }
}
