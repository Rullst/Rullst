use std::sync::Arc;

/// Kind of field for UI forms and schema definitions.
///
/// New kinds may be added in minor releases, so matches outside Nexus need a
/// wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FieldKind {
    /// Single-line text input.
    Text,
    /// Multi-line textarea input.
    Textarea,
    /// Email input with validation.
    Email,
    /// URL input with validation.
    Url,
    /// Number input for any finite decimal or exponent value, such as a
    /// floating-point column. Use [`FieldKind::Integer`] for integer columns.
    Number,
    /// Integer number input bounded to `min..=max`.
    ///
    /// Nexus accepts only a base-10 whole number in that range (an optional
    /// sign and leading zeros are normalized away), so a fraction, exponent or
    /// out-of-range value never reaches an integer column or a narrower Rust
    /// field. The form renders `step="1"` with the bounds. A primary key of
    /// this kind is addressed as a canonical integer, like `Number`.
    Integer {
        /// Smallest accepted value.
        min: i64,
        /// Largest accepted value.
        max: i64,
    },
    /// A boolean checkbox.
    Boolean,
    /// Date picker (`YYYY-MM-DD`, year 0001 to 9999), for `date()` columns
    /// and `rullst_orm::Date` fields. The value is bound as a date, so a
    /// native `DATE` column accepts it.
    Date,
    /// Date + time picker (`datetime-local`), for `timestamp()` columns,
    /// `rullst_orm::DateTime` fields and text date-time columns. A local
    /// value is bound as a date-time without a zone; a text column stores it
    /// as `YYYY-MM-DD HH:MM:SS[.fraction]`, the text form of
    /// `CURRENT_TIMESTAMP`. A value with a `Z` or `±HH:MM` offset is bound as
    /// text, as entered, so only a text column accepts it.
    DateTime,
    /// Time-of-day picker (`HH:MM[:SS[.fraction]]`), for `time()` columns and
    /// `rullst_orm::Time` fields; bound as a time. Added in v13.
    Time,
    /// A UTC instant, for `timestamp_tz()` columns and `rullst_orm::Timestamp`
    /// fields. The `datetime-local` input shows and accepts the UTC wall
    /// time, labelled `(UTC)`: a value without an offset is UTC, and one with
    /// `Z`, `±HH:MM` or `±HH` (typed in the text input shown for a value the
    /// picker cannot hold) is converted to UTC. Added in v13.
    DateTimeUtc,
    /// A password or secret field that hides its value.
    ///
    /// The list shows a fixed mask, the column is neither selected for the
    /// list nor sortable, and the edit form renders an empty input. Leaving
    /// it empty keeps the stored value. A non-empty submission is written
    /// **verbatim**: Nexus does not hash it. For credential hashes, mark the
    /// column `readonly` (or `hidden`) and change it through an application
    /// flow that hashes, or enforce hashing in the database.
    Password,
    /// A JSON object displayed as textarea.
    Json,
    /// A foreign key pointing to another table.
    ForeignKey {
        /// Target table name (e.g. "categories").
        table: &'static str,
        /// Column of target table to use as option label (e.g. "name").
        label_col: &'static str,
    },
    /// A dropdown menu for Enum values.
    Enum { options: Vec<&'static str> },
}

/// Describes a single field/column in a model's schema for the Nexus Panel.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct FieldMeta {
    /// Database/struct column name (e.g. "created_at").
    pub name: &'static str,
    /// Human-readable label shown in the UI (e.g. "Created At").
    pub label: &'static str,
    /// Semantic type that determines which input widget to render.
    pub kind: FieldKind,
    /// If true, hides this field from list/table views, search, sorting and
    /// the create/edit forms (a hidden primary key still orders the list).
    /// Nexus also treats it as protected: a submitted value is rejected and
    /// batch deactivation never writes it.
    pub hidden: bool,
    /// If true, the field is displayed but cannot be modified via the edit form.
    pub readonly: bool,
}

impl FieldMeta {
    pub fn new(name: &'static str, label: &'static str, kind: FieldKind) -> Self {
        Self {
            name,
            label,
            kind,
            hidden: false,
            readonly: false,
        }
    }

    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    pub fn readonly(mut self) -> Self {
        self.readonly = true;
        self
    }
}

/// The core reflection trait that unlocks Nexus Panel integration for any model.
pub trait NexusModel: Send + Sync + 'static {
    /// The database table name (e.g. "users").
    fn nexus_table() -> &'static str;
    /// A human-readable plural label for the collection (e.g. "Users").
    fn nexus_label() -> &'static str;
    /// An icon symbol for the sidebar nav link (e.g. "&#128104;&#8205;&#128187;").
    fn nexus_icon() -> &'static str {
        "&#128196;"
    }
    /// Primary key column name (default: "id").
    fn nexus_pk() -> &'static str {
        "id"
    }
    /// Every primary-key column, in key order (default: the single column of
    /// [`Self::nexus_pk`]).
    ///
    /// Return two or more columns for a composite key, such as
    /// `vec!["user_id", "lesson_id"]` for a `lesson_progress` table keyed by
    /// both. The first column then takes the place of `nexus_pk()`. Each
    /// column must be a registered field; at most 8 columns are accepted. A
    /// record of a composite key is addressed by its values, each
    /// percent-encoded and joined by `,` (see the Nexus guide).
    fn nexus_pk_columns() -> Vec<&'static str> {
        vec![Self::nexus_pk()]
    }
    /// Optional text column used to scope every Nexus read and mutation to the
    /// authenticated [`rullst_core::security::TenantContext`].
    ///
    /// Models without tenant-owned rows should keep the default. A scoped
    /// model fails closed when the request has no trusted tenant context.
    fn nexus_tenant_column() -> Option<&'static str> {
        None
    }
    /// The field schema array describing column kinds and metadata.
    fn nexus_fields() -> Vec<FieldMeta>;
}

/// Internal representation of a registered model used by the Nexus Panel engine.
#[derive(Clone)]
#[non_exhaustive]
pub struct RegistryEntry {
    pub table: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    /// The primary-key column, or the first one of a composite key.
    pub pk: &'static str,
    /// Every primary-key column in key order, `pk` first. Empty means the
    /// single column `pk`. Added in v13.
    pub pk_columns: Vec<&'static str>,
    pub tenant_column: Option<&'static str>,
    pub fields: Vec<FieldMeta>,
}

impl RegistryEntry {
    /// An entry with a single-column key and no tenant column; set
    /// `pk_columns` and `tenant_column` on the value for others.
    /// [`Nexus::register`](crate::nexus::Nexus::register) builds the entries
    /// of a panel; this constructor is for the render helpers and their
    /// tests. The struct is `#[non_exhaustive]` since 13.0.0-alpha.6.
    pub fn new(
        table: &'static str,
        label: &'static str,
        icon: &'static str,
        pk: &'static str,
        fields: Vec<FieldMeta>,
    ) -> Self {
        Self {
            table,
            label,
            icon,
            pk,
            pk_columns: Vec::new(),
            tenant_column: None,
            fields,
        }
    }

    /// The primary-key columns in key order: `pk_columns`, or `pk` alone when
    /// that list is empty.
    pub fn key_columns(&self) -> &[&'static str] {
        if self.pk_columns.is_empty() {
            std::slice::from_ref(&self.pk)
        } else {
            &self.pk_columns
        }
    }

    /// Whether `column` is one of the primary-key columns.
    pub fn is_key_column(&self, column: &str) -> bool {
        self.key_columns().contains(&column)
    }
}

/// Persistence policy for successful Nexus data mutations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum NexusAuditPolicy {
    /// Do not write Nexus-specific mutation records.
    #[default]
    Disabled,
    /// Commit each mutation only when its minimized audit row is written in
    /// the same database transaction.
    Required,
    /// As [`Self::Required`], and a batch writes one row for each record it
    /// matched, with that record's key, instead of one row with a count
    /// ([`Nexus::with_required_record_audit`](crate::Nexus::with_required_record_audit)).
    /// Added in 13.1.0-rc.2.
    RequiredPerRecord,
}

impl NexusAuditPolicy {
    /// Whether a mutation commits only with its audit row.
    pub(crate) fn is_required(self) -> bool {
        self != Self::Disabled
    }
}

/// Shared state passed into all Nexus route handlers.
#[derive(Clone)]
#[non_exhaustive]
pub struct NexusState {
    pub registry: Arc<Vec<RegistryEntry>>,
    pub brand: Arc<String>,
    pub audit_policy: NexusAuditPolicy,
}

impl NexusState {
    /// The state of a panel without mutation audit records; set
    /// `audit_policy` on the value for another policy. The Nexus builder
    /// creates the state of a mounted panel; this constructor is for the
    /// render helpers and their tests. The struct is `#[non_exhaustive]`
    /// since 13.0.0-alpha.6.
    pub fn new(registry: Vec<RegistryEntry>, brand: impl Into<String>) -> Self {
        Self {
            registry: Arc::new(registry),
            brand: Arc::new(brand.into()),
            audit_policy: NexusAuditPolicy::Disabled,
        }
    }
}
