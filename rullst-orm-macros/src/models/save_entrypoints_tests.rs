use syn::{DeriveInput, parse_quote};

fn save_doc(input: DeriveInput) -> String {
    let parsed = crate::parser::parse(&input).expect("parse model");
    let generated = super::generate(&parsed).to_string();
    let (before_save, _) = generated
        .split_once("pub async fn save (& mut self)")
        .expect("save()");
    before_save
        .rsplit_once("# [doc =")
        .expect("save() rustdoc")
        .1
        .to_string()
}

#[test]
fn save_documents_the_full_row_write_on_every_untracked_model() {
    for input in [
        parse_quote! { #[orm(full_row_save)] struct Lesson { id: i32, title: String } },
        parse_quote! {
            #[orm(table = "lessons", auditable, full_row_save)]
            struct Lesson { id: i32, title: String }
        },
    ] {
        let doc = save_doc(input);
        assert!(doc.contains("declares `#[orm(full_row_save)]`"), "{doc}");
        assert!(doc.contains("the last writer wins"), "{doc}");
        assert!(doc.contains("`rullst_orm::RowSnapshot`"), "{doc}");
        assert!(doc.contains("use `update_partial()`"), "{doc}");
        assert!(
            doc.contains("UPDATE users SET xp = xp + ? WHERE id = ?"),
            "{doc}"
        );
        assert!(
            doc.contains("database column defaults do not apply"),
            "{doc}"
        );
        assert!(doc.contains("marked `#[orm(db_default)]`"), "{doc}");
    }
}

#[test]
fn save_documents_the_changed_column_write_on_every_tracked_model() {
    for input in [
        parse_quote! {
            struct Lesson { id: i32, title: String, #[sqlx(skip)] snapshot: RowSnapshot }
        },
        parse_quote! {
            #[orm(table = "lessons", auditable)]
            struct Lesson { id: i32, title: String, #[sqlx(skip)] snapshot: RowSnapshot }
        },
    ] {
        let doc = save_doc(input);
        assert!(
            doc.contains("updates the columns this handle changed"),
            "{doc}"
        );
        assert!(doc.contains("see `dirty_columns()`"), "{doc}");
        assert!(
            doc.contains("`mark_all_dirty()`, writes every column"),
            "{doc}"
        );
        assert!(doc.contains("the last writer wins"), "{doc}");
        assert!(
            doc.contains("UPDATE users SET xp = xp + ? WHERE id = ?"),
            "{doc}"
        );
        assert!(doc.contains("marked `#[orm(db_default)]`"), "{doc}");
        assert!(!doc.contains("writes every persisted column"), "{doc}");
    }
}

#[test]
fn tracked_saves_skip_unchanged_records_and_restore_the_snapshot_on_failure() {
    for input in [
        parse_quote! {
            struct Lesson { id: i32, title: String, #[sqlx(skip)] snapshot: RowSnapshot }
        },
        parse_quote! {
            #[orm(table = "lessons", auditable)]
            struct Lesson { id: i32, title: String, #[sqlx(skip)] snapshot: RowSnapshot }
        },
    ] {
        let input: DeriveInput = input;
        let parsed = crate::parser::parse(&input).expect("parse model");
        let generated = super::generate(&parsed).to_string();
        for entrypoint in [
            "pub async fn save (& mut self)",
            "pub async fn save_with_tx",
        ] {
            let body = generated.split_once(entrypoint).expect("entrypoint").1;
            let prologue = body.split_once("original_id").expect("original id").0;
            assert!(
                prologue.contains("if self . __rullst_save_is_noop () ? { return Ok (()) ; }"),
                "{entrypoint}: {prologue}"
            );
        }
        // save(), save_with_tx() and, without auditing, the save without a
        // transaction keep the snapshot; each restores it after a failure.
        let autocommit = usize::from(!parsed.auditable);
        assert_eq!(
            generated
                .matches("let original_snapshot = self . snapshot . clone () ;")
                .count(),
            2 + autocommit
        );
        assert_eq!(
            generated
                .matches("self . id = original_id ; self . snapshot = original_snapshot ;")
                .count(),
            4 + autocommit
        );
    }
    let untracked: DeriveInput = parse_quote! { struct Lesson { id: i32, title: String } };
    let parsed = crate::parser::parse(&untracked).expect("parse model");
    let generated = super::generate(&parsed).to_string();
    assert!(!generated.contains("snapshot"), "{generated}");
    assert!(!generated.contains("__rullst_save_is_noop"));
}

#[test]
fn an_auditable_save_audits_only_a_write() {
    let input: DeriveInput = parse_quote! {
        #[orm(table = "lessons", auditable)]
        struct Lesson { id: i32, title: String }
    };
    let parsed = crate::parser::parse(&input).expect("parse model");
    let generated = super::generate(&parsed).to_string();
    let write = generated
        .split_once("if self . save_with_tx_internal (& mut * * tx) . await ? {")
        .expect("conditional audit")
        .1;
    assert!(
        write
            .trim_start()
            .starts_with("if is_new { rullst_orm :: audit :: log_audit_with_tx")
    );
    assert!(!generated.contains(". map (| _ | ())"));
    let plain: DeriveInput = parse_quote! { struct Lesson { id: i32, title: String } };
    let parsed = crate::parser::parse(&plain).expect("parse model");
    let generated = super::generate(&parsed).to_string();
    assert!(
        generated.contains("self . save_with_tx_internal (& mut * * tx) . await . map (| _ | ())")
    );
}

#[test]
fn auditable_save_locks_its_pre_image_before_the_update() {
    let input: DeriveInput = parse_quote! {
        #[orm(table = "lessons", auditable)]
        struct Lesson { id: i32, title: String }
    };
    let parsed = crate::parser::parse(&input).expect("parse model");
    let generated = super::generate(&parsed).to_string();
    let save = generated
        .split_once("pub async fn save_with_tx")
        .expect("save_with_tx")
        .1;
    let before_write = save
        .split_once("save_with_tx_internal")
        .expect("full-row write")
        .0;
    assert!(before_write.contains("WHERE id = ? FOR UPDATE"));
    assert!(before_write.contains("get_query_timeout"));
    let restore = generated
        .split_once("pub async fn restore_revision_with_tx")
        .expect("restore_revision_with_tx")
        .1;
    assert!(restore.contains("WHERE id = ? FOR UPDATE"));
    assert!(restore.contains("get_query_timeout"));
}

#[test]
fn save_assigns_the_active_tenant_and_checks_the_policy() {
    let input: DeriveInput = parse_quote! {
        #[orm(table = "lessons", tenant_column = "tenant_id", policy = "LessonPolicy")]
        struct Lesson { id: i32, tenant_id: String, title: String }
    };
    let parsed = crate::parser::parse(&input).expect("parse model");
    let generated = super::generate(&parsed).to_string();
    assert!(
        generated.contains("self . tenant_id = tenant . try_into ()"),
        "{generated}"
    );
    assert!(generated.contains("\"tenant context is required to save `{}`\" , \"lessons\""));
    assert!(
        generated.contains("< LessonPolicy as rullst_orm :: Policy < Self >> :: can_create (self)")
    );
    assert!(generated.contains("\"Policy prevents creation of this record\""));
    assert!(
        generated.contains("< LessonPolicy as rullst_orm :: Policy < Self >> :: can_update (self)")
    );
    assert!(generated.contains("\"Policy prevents updating this record\""));
    assert!(
        super::tenant_prepare(&parsed)
            .to_string()
            .contains("self . tenant_id = tenant . try_into ()")
    );
}

/// Without auditing, `save()` tries the single-statement save after joining
/// a task-scoped transaction and before opening its own.
#[test]
fn save_tries_the_save_without_a_transaction_only_without_auditing() {
    let plain: DeriveInput = parse_quote! {
        struct Lesson { id: i32, title: String, #[sqlx(skip)] snapshot: RowSnapshot }
    };
    let parsed = crate::parser::parse(&plain).expect("parse model");
    let generated = super::generate(&parsed).to_string();
    let save = generated
        .split_once("pub async fn save (& mut self)")
        .expect("save()")
        .1;
    let (joined, owned) = save
        .split_once("return self . save_with_tx (tx) . await ;")
        .expect("task-scoped transaction join");
    assert!(!joined.contains("__rullst_save_autocommit"), "{joined}");
    let attempt = owned
        .split_once("rullst_orm :: Orm :: begin_transaction ()")
        .expect("owned transaction")
        .0;
    assert!(
        attempt.contains("return self . __rullst_save_autocommit () . await ;"),
        "{attempt}"
    );
    assert!(generated.contains("async fn __rullst_save_autocommit (& mut self)"));

    let audited: DeriveInput = parse_quote! {
        #[orm(auditable)]
        struct Lesson { id: i32, title: String, #[sqlx(skip)] snapshot: RowSnapshot }
    };
    let parsed = crate::parser::parse(&audited).expect("parse model");
    let generated = super::generate(&parsed).to_string();
    assert!(
        !generated.contains("__rullst_save_autocommit"),
        "{generated}"
    );
    assert!(!generated.contains("__rullst_saves_in_one_statement"));
}

/// A direct save owns its transaction and writes without a savepoint;
/// `save_with_tx()` runs the same body in a savepoint of the caller's.
#[test]
fn only_a_save_in_a_callers_transaction_opens_a_savepoint() {
    for (input, savepoints) in [
        (
            parse_quote! {
                struct Lesson { id: i32, title: String, #[sqlx(skip)] snapshot: RowSnapshot }
            },
            1,
        ),
        (
            parse_quote! {
                #[orm(table = "lessons", auditable)]
                struct Lesson { id: i32, title: String, #[sqlx(skip)] snapshot: RowSnapshot }
            },
            2,
        ),
    ] {
        let input: DeriveInput = input;
        let parsed = crate::parser::parse(&input).expect("parse model");
        let generated = super::generate(&parsed).to_string();
        // save_with_tx() and, when auditable, restore_revision_with_tx().
        assert_eq!(
            generated
                .matches("let mut savepoint = rullst_orm :: _sqlx :: Acquire :: begin (& mut * * tx) . await ? ;")
                .count(),
            savepoints,
            "{generated}"
        );
        let (save, with_tx) = generated
            .split_once("pub async fn save (& mut self)")
            .expect("save()")
            .1
            .split_once("pub async fn save_with_tx")
            .expect("save_with_tx()");
        assert!(
            save.contains(". run (self . __rullst_save_in_tx (& mut transaction))"),
            "{save}"
        );
        assert!(
            with_tx.contains(". run (self . __rullst_save_in_tx (& mut savepoint))"),
            "{with_tx}"
        );
        let without = generated
            .split_once("async fn __rullst_save_without_savepoint")
            .expect("save without a savepoint")
            .1;
        let (prologue, rest) = without
            .split_once("self . __rullst_save_in_tx (tx) . await")
            .expect("writes through the shared body");
        assert!(
            prologue.contains("if self . __rullst_save_is_noop () ? { return Ok (()) ; }"),
            "{prologue}"
        );
        assert!(!prologue.contains("begin ()"), "{prologue}");
        assert!(rest.trim_start().starts_with('}'), "{rest}");
    }
}

/// A direct revision restore runs in its own transaction; through a
/// caller's transaction it opens one savepoint, and its save opens none.
#[test]
fn restore_revision_opens_one_savepoint_only_in_a_callers_transaction() {
    let input: DeriveInput = parse_quote! {
        #[orm(table = "lessons", auditable)]
        struct Lesson { id: i32, title: String }
    };
    let parsed = crate::parser::parse(&input).expect("parse model");
    let generated = super::generate(&parsed).to_string();
    let (direct, rest) = generated
        .split_once("pub async fn restore_revision (")
        .expect("restore_revision()")
        .1
        .split_once("pub async fn restore_revision_with_tx")
        .expect("restore_revision_with_tx()");
    assert!(direct.contains(
        ". run (self . __rullst_restore_revision_in_tx (& mut transaction , audit_id , reason))"
    ));
    assert!(!direct.contains("begin ()"), "{direct}");
    let (with_tx, body) = rest
        .split_once("async fn __rullst_restore_revision_in_tx")
        .expect("the restore body");
    assert!(with_tx.contains(
        "let mut savepoint = rullst_orm :: _sqlx :: Acquire :: begin (& mut * * tx) . await ? ;"
    ));
    assert!(with_tx.contains(
        ". run (self . __rullst_restore_revision_in_tx (& mut savepoint , audit_id , reason))"
    ));
    assert!(body.contains("restored . __rullst_save_without_savepoint (tx)"));
    assert!(!body.contains("save_with_tx"), "{body}");
    assert!(!body.contains("begin ()"), "{body}");
}
