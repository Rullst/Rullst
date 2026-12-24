#![allow(clippy::expect_used)]

use super::*;

#[test]
fn emitted_rust_is_parseable_and_never_discards_persistence_errors() {
    for backend in [ProjectOrmBackend::Sqlx, ProjectOrmBackend::Turso] {
        let model = render_chat_models(backend);
        let service = render_chat_service(backend);
        let migration = render_chat_migration("m20260829000000_chat", backend);
        syn::parse_file(model).expect("chat model template must parse");
        syn::parse_file(service).expect("chat service template must parse");
        syn::parse_file(&migration).expect("chat migration template must parse");
        assert!(!service.contains("let _ ="));
        assert!(service.contains("InvalidHistoryRole"));
        assert!(service.contains("send_lock"));
        assert!(migration.contains("chat_sessions"));
        assert!(migration.contains("chat_messages"));
        assert!(
            migration.contains("DROP TABLE chat_messages")
                || migration.contains("drop_if_exists(\"chat_messages\")")
        );
    }
}

#[test]
fn required_features_are_added_once_to_supported_dependency_forms() {
    for manifest in [
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n[dependencies]\nrullst = \"12\"\n",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n[dependencies]\nrullst = { version = \"12\", features = [\"orm\"] }\n",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n[dependencies.rullst]\nversion = \"12\"\nfeatures = [\"orm\"]\n",
    ] {
        let updated = ensure_rullst_features(manifest, &["orm", "ai"])
            .expect("supported dependency declaration");
        let parsed: toml::Value = toml::from_str(&updated).expect("updated manifest");
        let features = parsed["dependencies"]["rullst"]["features"]
            .as_array()
            .expect("feature array");
        assert_eq!(
            features
                .iter()
                .filter(|feature| feature.as_str() == Some("orm"))
                .count(),
            1
        );
        assert_eq!(
            features
                .iter()
                .filter(|feature| feature.as_str() == Some("ai"))
                .count(),
            1
        );
    }
}

#[test]
fn malformed_or_missing_rullst_dependency_fails_closed() {
    assert!(ensure_rullst_features("not toml", &["ai"]).is_err());
    assert!(
        ensure_rullst_features(
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\n[dependencies]\nserde = \"1\"\n",
            &["ai"],
        )
        .is_err()
    );
}

#[test]
fn sqlx_chat_models_track_dirty_columns_and_turso_models_declare_full_row_saves() {
    let model = render_chat_models(ProjectOrmBackend::Sqlx);
    assert!(model.starts_with("use rullst::db::{Orm, RowSnapshot};\n"));
    assert_eq!(
        model
            .matches("    #[sqlx(skip)]\n    pub snapshot: RowSnapshot,\n}")
            .count(),
        2
    );
    assert!(model.contains("created_at: unix_timestamp(), snapshot: RowSnapshot::default() }"));
    let service = render_chat_service(ProjectOrmBackend::Sqlx);
    assert_eq!(
        service
            .matches("            snapshot: rullst::db::RowSnapshot::default(),\n        };")
            .count(),
        2
    );
    let turso = render_chat_models(ProjectOrmBackend::Turso);
    assert!(!turso.contains("RowSnapshot"));
    assert_eq!(
        turso
            .matches(", backend = \"turso\", full_row_save)]")
            .count(),
        2
    );
    assert!(!render_chat_service(ProjectOrmBackend::Turso).contains("RowSnapshot"));
}

/// The byte offset of `needle`, which `service` holds exactly once.
fn only(service: &str, needle: &str) -> usize {
    assert_eq!(service.matches(needle).count(), 1, "{needle}");
    service.find(needle).unwrap_or_default()
}

#[test]
fn the_service_checks_new_text_before_saving_it_and_marks_replayed_messages() {
    for backend in [ProjectOrmBackend::Sqlx, ProjectOrmBackend::Turso] {
        let service = render_chat_service(backend);
        let order = [
            "tokio::task::spawn_blocking(move || {",
            "let masked = AiGuardrails::prepare(&text)?;",
            "AiGuardrails::prepare(&masked).map(drop)",
            "judge(text).await?;",
            "self.session.history().await?;",
            "judge(&message.content).await?;",
            "builder = builder.message(message.stored());",
            "builder = builder.user(text);",
            "user_message.save().await?;",
            "let response = builder.send().await?;",
            "assistant_message.save().await?;",
        ]
        .map(|step| only(service, step));
        assert!(order.is_sorted(), "{backend:?}: {order:?}");
        // Replies are saved as received, so nothing judges them.
        assert_eq!(service.matches("AiGuardrails::").count(), 2);
    }
}
