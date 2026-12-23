use async_trait::async_trait;
use serde_json::Value;

use crate::client::HttpClientExt;
use crate::error::ConnectError;
use crate::provider::Provider;
use crate::user::ConnectUser;

use super::discovery::OidcProvider;

impl OidcProvider {
    pub(crate) async fn get_jwks_for_kid(
        &self,
        kid: &str,
    ) -> Result<crate::provider::JsonWebKeySet, ConnectError> {
        self.jwks_cache
            .get_for_kid(&self.jwks_uri, kid, self.http_client.as_ref())
            .await
    }

    #[tracing::instrument(skip_all, fields(has_nonce = expected_nonce.is_some()))]
    pub(crate) async fn get_user_from_form(
        &self,
        form_data: &(impl serde::Serialize + Sync),
        expected_nonce: Option<&str>,
    ) -> Result<ConnectUser, ConnectError> {
        let token_res = self.post_token_form(form_data).await?;
        self.user_from_token_response(&token_res, expected_nonce)
            .await
    }

    async fn post_token_form(
        &self,
        form_data: &(impl serde::Serialize + Sync),
    ) -> Result<Value, ConnectError> {
        self.client_authentication
            .authorize(
                self.http_client.post(self.token_url()),
                &self.client_id,
                secrecy::ExposeSecret::expose_secret(&self.client_secret),
            )
            .form(form_data)
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await
    }

    async fn user_from_token_response(
        &self,
        token_res: &Value,
        expected_nonce: Option<&str>,
    ) -> Result<ConnectUser, ConnectError> {
        let access_token = token_res["access_token"]
            .as_str()
            .ok_or_else(|| ConnectError::Token("Failed to get access_token".to_string()))?;

        let mut user = if let Some(id_token) = token_res["id_token"].as_str() {
            let claims = self
                .verify_id_token_claims(id_token, expected_nonce)
                .await?;
            user_from_id_token_claims(claims, secrecy::SecretString::from(access_token.to_owned()))?
        } else {
            if expected_nonce.is_some() && !self.credential_mode.is_mock() {
                return Err(ConnectError::Provider(
                    "OIDC nonce-bound login requires an id_token".into(),
                ));
            }
            use crate::provider::Provider;
            self.get_user_from_token(access_token).await?
        };

        user.refresh_token = token_res["refresh_token"]
            .as_str()
            .map(|s| secrecy::SecretString::from(s.to_string()));
        user.expires_in = crate::provider::token_lifetime(token_res)?;

        Ok(user)
    }

    /// Verifies an ID token issued to this application and returns its user.
    ///
    /// Use this to sign in a user whose native or mobile client obtained an ID
    /// token from this issuer for this `client_id` and sent it to your server.
    /// Unlike [`Provider::get_user_from_token`], the result is bound to this
    /// application: the signature is verified through the discovered, rotating
    /// JWKS (RS256/384/512, ES256/384 or EdDSA; a token without `kid` only
    /// when the JWK Set holds exactly one key usable for its algorithm, as
    /// OIDC Core 10.1 permits), `iss` must equal the
    /// discovered issuer exactly, `aud` exactly this `client_id`, `azp` (when
    /// present) this `client_id`, and `exp`, `iat` and `nonce` must be valid.
    /// Generate `expected_nonce` on the server for this sign-in attempt, let
    /// the client pass it to the provider, and consume it once.
    ///
    /// The returned user carries the verified ID token in `access_token`; this
    /// flow yields no provider access or refresh token. The userinfo endpoint
    /// is not called. Profile claims are optional (OIDC Core 5.1): without
    /// `name`, [`ConnectUser::name`] falls back to `given_name` and
    /// `family_name`, then `preferred_username`, then `nickname`, and is empty
    /// when none is present. Mock credentials return a deterministic offline
    /// identity when the `mock` feature is enabled.
    pub async fn verify_id_token(
        &self,
        id_token: &str,
        expected_nonce: &str,
    ) -> Result<ConnectUser, ConnectError> {
        crate::provider::id_token::validate_verification_input(id_token, expected_nonce)?;
        if self.credential_mode.is_mock() {
            return crate::provider::id_token::mock_verified_user("oidc", id_token);
        }
        let claims = self
            .verify_id_token_claims(id_token, Some(expected_nonce))
            .await?;
        user_from_id_token_claims(claims, secrecy::SecretString::from(id_token.to_owned()))
    }

    /// Verifies an ID token's signature through the discovered JWKS, then its
    /// exact issuer, audience, `azp`, lifetime and, when supplied, nonce.
    ///
    /// The key is selected by `kid`. A token without `kid` must use an
    /// asymmetric algorithm and is verified only against a single-key set
    /// whose key fits that algorithm; rotating such a key takes effect when
    /// the cached set expires, because no unknown `kid` can force a refresh.
    pub(crate) async fn verify_id_token_claims(
        &self,
        id_token: &str,
        expected_nonce: Option<&str>,
    ) -> Result<Value, ConnectError> {
        let header = crate::provider::id_token::decode_header(id_token).map_err(|reason| {
            ConnectError::Provider(format!("Failed to decode OIDC id_token header: {reason}"))
        })?;
        let jwks;
        let jwk = match header.kid.as_deref() {
            Some(kid) => {
                jwks = self.get_jwks_for_kid(kid).await?;
                jwks.find(kid).ok_or_else(|| {
                    ConnectError::Provider(format!("OIDC JWK with key ID '{}' not found", kid))
                })?
            }
            // OIDC Core 10.1: `kid` may be omitted only for a single-key set.
            None => {
                let alg = asymmetric_algorithm(header.alg)?;
                jwks = self
                    .jwks_cache
                    .get(&self.jwks_uri, self.http_client.as_ref())
                    .await?;
                super::kidless::sole_verification_key(jwks.jwk_set(), alg)?
            }
        };
        let decoding_key = jsonwebtoken::DecodingKey::from_jwk(jwk).map_err(|e| {
            ConnectError::Provider(format!("Failed to build OIDC decoding key from JWK: {}", e))
        })?;
        let alg = asymmetric_algorithm(header.alg)?;
        let validation =
            crate::provider::id_token::validation(alg, &self.client_id, &[&self.issuer]);

        let claims = jsonwebtoken::decode::<Value>(id_token, &decoding_key, &validation)
            .map_err(|e| {
                ConnectError::Provider(format!(
                    "OIDC id_token signature or claims validation failed: {}",
                    e
                ))
            })?
            .claims;
        crate::provider::id_token::validate_claims(&claims, &self.client_id, expected_nonce)?;
        Ok(claims)
    }
}

/// Accepts only the asymmetric signature algorithms OIDC issuers publish keys for.
fn asymmetric_algorithm(
    alg: jsonwebtoken::Algorithm,
) -> Result<jsonwebtoken::Algorithm, ConnectError> {
    match alg {
        jsonwebtoken::Algorithm::RS256
        | jsonwebtoken::Algorithm::RS384
        | jsonwebtoken::Algorithm::RS512
        | jsonwebtoken::Algorithm::ES256
        | jsonwebtoken::Algorithm::ES384
        | jsonwebtoken::Algorithm::EdDSA => Ok(alg),
        _ => Err(ConnectError::Provider(
            "OIDC token header specifies an insecure or symmetric algorithm".to_string(),
        )),
    }
}

/// Display name from the optional standard profile claims (OIDC Core 5.1):
/// `name`, else `given_name` and `family_name` joined by a space, else
/// `preferred_username`, else `nickname`, else an empty string. Blank values
/// are skipped. `email` and `sub` are never used: a display name is often
/// shown to other users, and both are available in their own fields.
fn display_name(claims: &Value) -> String {
    let claim = |key: &str| {
        claims[key]
            .as_str()
            .filter(|value| !value.trim().is_empty())
    };
    if let Some(name) = claim("name") {
        return name.to_owned();
    }
    let full_name = [claim("given_name"), claim("family_name")]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    if !full_name.is_empty() {
        return full_name.join(" ");
    }
    claim("preferred_username")
        .or_else(|| claim("nickname"))
        .map(str::to_owned)
        .unwrap_or_default()
}

fn user_from_id_token_claims(
    payload: Value,
    access_token: secrecy::SecretString,
) -> Result<ConnectUser, ConnectError> {
    Ok(ConnectUser {
        id: payload["sub"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| ConnectError::Provider("Missing sub in id_token".to_owned()))?,
        name: display_name(&payload),
        email: payload["email"].as_str().map(String::from),
        avatar_url: payload["picture"].as_str().map(String::from),
        email_verified: crate::user::email_verified_claim(&payload["email_verified"]),
        raw_data: payload,
        access_token,
        refresh_token: None,
        expires_in: None,
    })
}

#[async_trait]
impl Provider for OidcProvider {
    fn redirect_url(&self) -> String {
        if self.credential_mode.is_mock() {
            return crate::configuration::mock_redirect_url(
                &self.redirect_url,
                self.state.as_deref(),
                self.pkce_challenge.as_deref(),
            );
        }
        let mut params = crate::provider::build_oauth_params(
            &self.authorization_endpoint,
            &self.client_id,
            &self.redirect_url,
            &self.scopes,
            self.state.as_deref(),
            self.pkce_challenge.as_deref(),
        );
        params.append_pair("response_type", "code");
        params.finish()
    }

    #[tracing::instrument(skip(self, params))]
    async fn get_user(
        &self,
        params: crate::provider::ExchangeParams<'_>,
    ) -> Result<ConnectUser, ConnectError> {
        let form_data = crate::provider::TokenExchangeForm {
            client_id: self.client_id.as_str(),
            client_secret: self
                .client_authentication
                .body_secret(secrecy::ExposeSecret::expose_secret(&self.client_secret)),
            code: params.auth_code,
            grant_type: Some("authorization_code"),
            redirect_uri: self.redirect_url.as_str(),
            code_verifier: params.code_verifier,
        };
        self.get_user_from_form(&form_data, params.expected_nonce)
            .await
    }

    #[tracing::instrument(skip(self, access_token))]
    async fn get_user_from_token(&self, access_token: &str) -> Result<ConnectUser, ConnectError> {
        if self.userinfo_endpoint.is_empty() {
            return Err(ConnectError::InvalidConfiguration {
                field: "userinfo_endpoint",
                reason: "the OIDC provider does not publish a userinfo endpoint".to_owned(),
            });
        }
        let user_res = self
            .http_client
            .get(&self.userinfo_endpoint)
            .bearer_auth(access_token)
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?;

        Ok(ConnectUser {
            id: user_res["sub"].as_str().map(String::from).ok_or_else(|| {
                crate::error::ConnectError::Provider("Missing sub in userinfo".to_owned())
            })?,
            name: display_name(&user_res),
            email: user_res["email"].as_str().map(String::from),
            avatar_url: user_res["picture"].as_str().map(String::from),
            email_verified: crate::user::email_verified_claim(&user_res["email_verified"]),
            raw_data: user_res,
            access_token: secrecy::SecretString::from(access_token.to_owned()),
            refresh_token: None,
            expires_in: None,
        })
    }

    fn token_url(&self) -> String {
        self.token_endpoint.clone()
    }

    async fn refresh_token(&self, refresh_token: &str) -> Result<ConnectUser, ConnectError> {
        let mut form_data = vec![("client_id", self.client_id.as_str())];
        if let Some(secret) = self
            .client_authentication
            .body_secret(secrecy::ExposeSecret::expose_secret(&self.client_secret))
        {
            form_data.push(("client_secret", secret));
        }
        form_data.push(("refresh_token", refresh_token));
        form_data.push(("grant_type", "refresh_token"));
        let token_res = self.post_token_form(&form_data).await?;
        self.user_from_token_response(&token_res, None)
            .await
            .map_err(|source| crate::error::refresh_incomplete(&token_res, source))
    }
}
