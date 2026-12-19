//! Deterministic offline fixtures shared by built-in providers.

use super::{AiError, ChatCompletion, Message, StructuredOutputSchema};

/// Deepest schema nesting the offline structured-output fixture follows.
const MAX_MOCK_SCHEMA_DEPTH: usize = 16;
/// Most items generated for one array, whatever its `minItems`.
const MAX_MOCK_ARRAY_ITEMS: u64 = 32;
/// Most JSON values generated for one fixture. Nested arrays multiply, so the
/// depth and per-array limits alone would allow 32^16 values.
const MAX_MOCK_SCHEMA_VALUES: usize = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProviderMode {
    Live,
    Mock,
}

impl ProviderMode {
    pub(crate) fn from_credential(credential: &str) -> Self {
        let credential = credential.trim();
        if credential.is_empty() || credential.starts_with("mock_") {
            Self::Mock
        } else {
            Self::Live
        }
    }

    pub(crate) const fn is_mock(self) -> bool {
        matches!(self, Self::Mock)
    }
}

/// Returns `true` when `credential` would select deterministic offline mock
/// mode in the built-in AI providers (empty, whitespace-only, or trimmed
/// `mock_*` prefix).
///
/// Applications that accept end-user-supplied API keys should reject
/// credentials where `is_mock_key` returns `true`, or construct providers
/// with their `try_live` / `*_live` constructors so a user typing `mock_...`
/// cannot trigger deterministic mock output in production.
///
/// An Ollama host is not such an input: the server sends its requests to that
/// address, over plain HTTP to any host, without refusing private or metadata
/// addresses. Take it from the application's configuration, or check it
/// against an allowlist the application owns, never from an end user.
pub fn is_mock_key(credential: &str) -> bool {
    ProviderMode::from_credential(credential).is_mock()
}

pub(crate) fn reject_mock_credential(provider: &str, credential: &str) -> Result<(), AiError> {
    if is_mock_key(credential) {
        return Err(AiError::ConfigError(format!(
            "{provider} requires a live credential; empty or mock_* values are refused"
        )));
    }
    Ok(())
}

pub(crate) fn chat_response(provider: &str, model: &str, messages: &[Message]) -> String {
    let last_user = messages
        .iter()
        .rev()
        .find(|message| message.role == "user")
        .map_or("Hello", |message| message.content.as_str());
    format!("Mock response from {provider} (model: {model}): Echo '{last_user}'")
}

/// The offline reply of a provider that accepts truncated replies: with an
/// output limit, a reply of more whitespace-separated words than the limit is
/// cut to that many words and marked truncated, so tests can exercise the
/// partial-reply path without a live model. Each word counts as one token.
pub(crate) fn limited_chat_response(text: String, max_tokens: Option<u32>) -> ChatCompletion {
    let Some(limit) = max_tokens.and_then(|limit| usize::try_from(limit).ok()) else {
        return ChatCompletion::new(text, None);
    };
    if text.split_whitespace().nth(limit).is_none() {
        return ChatCompletion::new(text, None);
    }
    let kept = text.split_whitespace().take(limit).collect::<Vec<_>>();
    ChatCompletion::new(kept.join(" "), None).with_truncated(true)
}

pub(crate) fn vision_response(
    provider: &str,
    model: &str,
    text: &str,
    image_bytes: &[u8],
) -> String {
    format!(
        "Mock vision response from {provider} (model: {model}, image_bytes: {}): Echo '{text}'",
        image_bytes.len()
    )
}

pub(crate) fn json_response(provider: &str, model: &str, text: &str) -> String {
    serde_json::json!({
        "mock": true,
        "provider": provider,
        "model": model,
        "prompt": text,
    })
    .to_string()
}

pub(crate) fn embedding(text: &str) -> Vec<f32> {
    const DIMENSIONS: usize = 16;
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

    let mut state = FNV_OFFSET;
    for byte in text.as_bytes() {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(FNV_PRIME);
    }

    (0..DIMENSIONS)
        .map(|index| {
            state ^= (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            state = state.rotate_left(13).wrapping_mul(FNV_PRIME);
            let sample = ((state >> 40) & 0x00ff_ffff) as f32 / 0x00ff_ffff as f32;
            sample.mul_add(2.0, -1.0)
        })
        .collect()
}

pub(crate) fn structured_response(schema: &StructuredOutputSchema) -> Result<String, AiError> {
    let mut remaining_values = MAX_MOCK_SCHEMA_VALUES;
    let value = canonicalize_json(value_for_schema(schema.schema(), 0, &mut remaining_values)?);
    serde_json::to_string(&value).map_err(AiError::json)
}

fn canonicalize_json(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(object) => {
            let mut entries = object.into_iter().collect::<Vec<_>>();
            entries.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));

            let mut canonical = serde_json::Map::new();
            for (key, value) in entries {
                canonical.insert(key, canonicalize_json(value));
            }
            serde_json::Value::Object(canonical)
        }
        serde_json::Value::Array(values) => serde_json::Value::Array(
            values
                .into_iter()
                .map(canonicalize_json)
                .collect::<Vec<_>>(),
        ),
        scalar => scalar,
    }
}

fn value_for_schema(
    schema: &serde_json::Value,
    depth: usize,
    remaining_values: &mut usize,
) -> Result<serde_json::Value, AiError> {
    if depth > MAX_MOCK_SCHEMA_DEPTH {
        return Err(AiError::InvalidSchema(format!(
            "mock schema nesting exceeds {MAX_MOCK_SCHEMA_DEPTH} levels"
        )));
    }
    *remaining_values = remaining_values.checked_sub(1).ok_or_else(|| {
        AiError::InvalidSchema(format!(
            "mock schema generates more than {MAX_MOCK_SCHEMA_VALUES} values"
        ))
    })?;
    if let Some(value) = schema.get("const") {
        return Ok(value.clone());
    }
    if let Some(value) = schema.get("default") {
        return Ok(value.clone());
    }
    if let Some(value) = schema
        .get("enum")
        .and_then(serde_json::Value::as_array)
        .and_then(|values| values.first())
    {
        return Ok(value.clone());
    }
    if let Some(branch) = schema
        .get("anyOf")
        .or_else(|| schema.get("oneOf"))
        .and_then(serde_json::Value::as_array)
        .and_then(|branches| branches.first())
    {
        return value_for_schema(branch, depth + 1, remaining_values);
    }

    let schema_type = schema
        .get("type")
        .and_then(|value| match value {
            serde_json::Value::String(value) => Some(value.as_str()),
            serde_json::Value::Array(values) => values.iter().find_map(|value| {
                value
                    .as_str()
                    .and_then(|value| (value != "null").then_some(value))
            }),
            _ => None,
        })
        .ok_or_else(|| {
            AiError::InvalidSchema("mock schemas require an explicit supported type".to_string())
        })?;

    match schema_type {
        "object" => {
            let properties = schema
                .get("properties")
                .and_then(serde_json::Value::as_object)
                .ok_or_else(|| {
                    AiError::InvalidSchema(
                        "mock object schemas require a properties object".to_string(),
                    )
                })?;
            let mut object = serde_json::Map::new();
            for (name, property_schema) in properties {
                object.insert(
                    name.clone(),
                    value_for_schema(property_schema, depth + 1, remaining_values)?,
                );
            }
            Ok(serde_json::Value::Object(object))
        }
        "array" => {
            let item_schema = schema.get("items").ok_or_else(|| {
                AiError::InvalidSchema("mock array schemas require items".to_string())
            })?;
            let item_count = schema
                .get("minItems")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0)
                .min(MAX_MOCK_ARRAY_ITEMS) as usize;
            let mut items = Vec::with_capacity(item_count);
            for _ in 0..item_count {
                items.push(value_for_schema(item_schema, depth + 1, remaining_values)?);
            }
            Ok(serde_json::Value::Array(items))
        }
        "string" => Ok(serde_json::Value::String("mock_string".to_string())),
        "integer" => Ok(serde_json::json!(0)),
        "number" => Ok(serde_json::json!(0.0)),
        "boolean" => Ok(serde_json::json!(false)),
        "null" => Ok(serde_json::Value::Null),
        unsupported => Err(AiError::InvalidSchema(format!(
            "mock schema type '{unsupported}' is unsupported"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limited_replies_are_cut_only_past_the_limit() {
        let reply = |limit| limited_chat_response("a  b\nc".to_string(), limit);
        assert_eq!(reply(None), ChatCompletion::new("a  b\nc", None));
        assert_eq!(reply(Some(3)), ChatCompletion::new("a  b\nc", None));
        assert_eq!(
            reply(Some(2)),
            ChatCompletion::new("a b", None).with_truncated(true)
        );
        assert_eq!(
            reply(Some(1)),
            ChatCompletion::new("a", None).with_truncated(true)
        );
    }

    #[test]
    fn embeddings_are_stable_and_input_sensitive() {
        assert_eq!(embedding("same"), embedding("same"));
        assert_ne!(embedding("same"), embedding("different"));
        assert_eq!(embedding("same").len(), 16);
    }

    #[test]
    fn builds_deterministic_schema_fixture() {
        let schema = StructuredOutputSchema::new(
            "answer",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "ok": {"type": "boolean"},
                    "items": {"type": "array", "items": {"type": "string"}, "minItems": 1}
                },
                "required": ["ok", "items"],
                "additionalProperties": false
            }),
        )
        .expect("valid test schema");
        let response = structured_response(&schema).expect("fixture should be generated");
        assert_eq!(response, r#"{"items":["mock_string"],"ok":false}"#);
    }

    fn nested_string_arrays(levels: usize) -> serde_json::Value {
        (0..levels).fold(
            serde_json::json!({"type": "string"}),
            |items, _| serde_json::json!({"type": "array", "minItems": 32, "items": items}),
        )
    }

    #[test]
    fn nested_arrays_are_bounded_by_a_total_value_budget() {
        let schema = |levels| {
            StructuredOutputSchema::new(
                "grid",
                serde_json::json!({
                    "type": "object",
                    "properties": {"grid": nested_string_arrays(levels)}
                }),
            )
            .expect("valid test schema")
        };

        let within_budget = structured_response(&schema(2)).expect("32 x 32 fixture");
        let value: serde_json::Value =
            serde_json::from_str(&within_budget).expect("fixture is JSON");
        assert_eq!(value["grid"].as_array().map(Vec::len), Some(32));
        assert_eq!(value["grid"][31].as_array().map(Vec::len), Some(32));

        // 32^3 strings exceed the budget; six levels would be about 10^9.
        for levels in [3, 6] {
            assert!(matches!(
                structured_response(&schema(levels)),
                Err(AiError::InvalidSchema(_))
            ));
        }
    }

    #[test]
    fn vision_fixture_echoes_the_prompt_and_image_size() {
        assert_eq!(
            vision_response("Fixture", "model-1", "describe", b"abc"),
            "Mock vision response from Fixture (model: model-1, image_bytes: 3): Echo 'describe'"
        );
    }

    #[test]
    fn embedding_values_are_pinned_and_span_both_signs() {
        let values = embedding("rullst");
        let bits = values
            .iter()
            .map(|value| value.to_bits())
            .collect::<Vec<_>>();
        assert_eq!(
            bits,
            [
                0xbf21_ab86,
                0x3d34_4d00,
                0x3eab_6508,
                0xbf0e_a5d8,
                0x3f20_0e76,
                0xbdfe_2588,
                0xbf5f_9e0a,
                0xbeee_0f06,
                0xbe21_a424,
                0x3e38_76a0,
                0x3da6_4e60,
                0x3b87_c500,
                0xbf54_1eb8,
                0xbe23_6684,
                0x3f13_0326,
                0x3efa_da68,
            ]
        );
        assert!(values.iter().all(|value| (-1.0..=1.0).contains(value)));
    }

    fn fixture(schema: serde_json::Value) -> Result<String, AiError> {
        structured_response(&StructuredOutputSchema::new("fixture", schema).expect("valid schema"))
    }

    #[test]
    fn nullable_type_lists_use_their_first_non_null_type() {
        let response = fixture(serde_json::json!({
            "type": "object",
            "properties": {"name": {"type": ["null", "string"]}}
        }))
        .expect("nullable string fixture");
        assert_eq!(response, r#"{"name":"mock_string"}"#);
    }

    #[test]
    fn every_nesting_form_stops_after_sixteen_levels() {
        let wrappers: [fn(serde_json::Value) -> serde_json::Value; 3] = [
            |inner| serde_json::json!({"type": "object", "properties": {"inner": inner}}),
            |inner| serde_json::json!({"type": "array", "minItems": 1, "items": inner}),
            |inner| serde_json::json!({"anyOf": [inner, {"type": "null"}]}),
        ];
        for wrap in wrappers {
            let nested = |levels: usize| {
                (0..levels).fold(serde_json::json!({"type": "string"}), |inner, _| {
                    wrap(inner)
                })
            };
            // The innermost string sits at depth 16, the deepest one accepted.
            let accepted = fixture(nested(16)).expect("sixteen levels are accepted");
            assert!(accepted.contains("mock_string"), "{accepted}");
            assert!(matches!(
                fixture(nested(17)),
                Err(AiError::InvalidSchema(message)) if message == "mock schema nesting exceeds 16 levels"
            ));
        }
    }

    #[test]
    fn is_mock_key_matches_provider_offline_prefix_and_empty_inputs() {
        for mock_value in [
            "", "   ", "\t\n", "mock_", "mock_key", " mock_x ", "\tmock_z",
        ] {
            assert!(is_mock_key(mock_value), "{mock_value:?}");
        }
        for live_value in [
            "sk-live",
            "AIzaSyLive",
            "MOCK_UPPER",
            "not_mock_key",
            "127.0.0.1:11434",
        ] {
            assert!(!is_mock_key(live_value), "{live_value:?}");
        }
    }
}
