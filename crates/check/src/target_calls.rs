//! The calls most self-test steps make, written once (issue #530): the administrator's token, a call that returns the `data`
//! of the answer, and a collection made for a step and removed again.

use super::Target;
use serde_json::{json, Value};

/// Why a step stops when the administrator cannot sign in through the API.
const NO_ADMIN: &str = "the administrator could not sign in through the API";

impl Target {
    /// The administrator's access token from the demo password, None when the sign-in fails.
    pub async fn admin(&self) -> Option<String> {
        self.login("admin@example.com", crate::password::demo())
            .await
    }

    /// The administrator's access token from the demo password, or [`NO_ADMIN`].
    pub async fn admin_token(&self) -> Result<String, String> {
        self.admin().await.ok_or_else(|| NO_ADMIN.to_string())
    }

    /// The tokens of the demo administrator and the demo editor, None for one that cannot sign in.
    pub async fn admin_and_editor(&self) -> (Option<String>, Option<String>) {
        let password = crate::password::demo();
        (
            self.login("admin@example.com", password).await,
            self.login("editor@example.com", password).await,
        )
    }

    /// Call the API as `token` with a JSON body (none for `Value::Null`); the `data` of the answer, Null when it has none.
    pub async fn data(&self, token: &str, method: &'static str, path: &str, body: Value) -> Value {
        self.send(Some(token), method, path, body)
            .await
            .data()
            .clone()
    }

    /// Make a collection from its JSON (its name and fields), or say what the API answered.
    pub async fn make_collection(&self, token: &str, body: Value) -> Result<(), String> {
        let made = self.send(Some(token), "POST", "/collections", body).await;
        refused("could not make the collection", made.status, &made.text)
    }

    /// Link two collections (`POST /relations`), or say what the API answered.
    pub async fn make_relation(&self, token: &str, body: Value) -> Result<(), String> {
        let made = self.send(Some(token), "POST", "/relations", body).await;
        refused("could not make the link", made.status, &made.text)
    }

    /// Delete these collections in this order, whatever the answers: the clean-up at the end of a step.
    pub async fn drop_collections(&self, token: &str, names: &[&str]) {
        for name in names {
            self.send(
                Some(token),
                "DELETE",
                &format!("/collections/{name}"),
                Value::Null,
            )
            .await;
        }
    }

    /// Run `body` as the administrator on what `make` sets up, then delete the collection `name` whatever `make` or `body`
    /// returned: the frame of a step that makes a collection of its own.
    pub async fn on_collection<T>(
        &self,
        name: &str,
        make: impl AsyncFnOnce(&Target, &str) -> Result<(), String>,
        body: impl AsyncFnOnce(&str) -> Result<T, String>,
    ) -> Result<T, String> {
        self.then_drop(&[name], async move |token| {
            make(self, token).await?;
            body(token).await
        })
        .await
    }

    /// Run `body` as the administrator, then delete the collections `names` in this order, whatever `body` returned: the frame
    /// of a step that builds collections of its own.
    pub async fn then_drop<T>(
        &self,
        names: &[&str],
        body: impl AsyncFnOnce(&str) -> Result<T, String>,
    ) -> Result<T, String> {
        let token = self.admin_token().await?;
        let result = body(&token).await;
        self.drop_collections(&token, names).await;
        result
    }

    /// Run `body` as the administrator while draft articles with these titles and slugs exist; they are deleted afterwards,
    /// whatever `body` returned.
    pub async fn on_articles<T>(
        &self,
        rows: impl IntoIterator<Item = (String, String)>,
        body: impl AsyncFnOnce(&str) -> Result<T, String>,
    ) -> Result<T, String> {
        let draft = |(title, slug)| json!({"title": title, "slug": slug, "status": "draft"});
        self.while_made("/items/articles", rows.into_iter().map(draft), body)
            .await
    }

    /// Run `body` as the administrator while API tokens with these names exist; they are revoked afterwards, whatever `body` returned.
    pub async fn on_tokens<T>(
        &self,
        names: impl IntoIterator<Item = String>,
        body: impl AsyncFnOnce(&str) -> Result<T, String>,
    ) -> Result<T, String> {
        let role = headla::libs::core::AUTHENTICATED_ROLE;
        // A far end and a first use, so the date columns of the list show real dates (issue #982).
        let named = |name| json!({"name": name, "role": role, "expires": "2090-12-28T12:00:00Z"});
        self.while_made("/tokens", names.into_iter().map(named), body)
            .await
    }

    /// Run `body` as the administrator while `rows` exist at `path`; they are deleted afterwards, whatever `body` returned.
    async fn while_made<T>(
        &self,
        path: &str,
        rows: impl Iterator<Item = Value>,
        body: impl AsyncFnOnce(&str) -> Result<T, String>,
    ) -> Result<T, String> {
        let token = self.admin_token().await?;
        let mut made = vec![];
        for row in rows {
            let row = self.data(&token, "POST", path, row).await;
            // A token that was just made is used once, which gives it a "last used" moment.
            if let Some(secret) = row["secret"].as_str() {
                self.send(Some(secret), "GET", "/tokens", Value::Null).await;
            }
            made.push(row["id"].clone());
        }
        let result = body(&token).await;
        for id in &made {
            let id = id.as_str().map_or_else(|| id.to_string(), String::from);
            let path = format!("{path}/{id}");
            self.send(Some(&token), "DELETE", &path, Value::Null).await;
        }
        result
    }

    /// Add a field to the articles as `token`, or say what the API answered.
    pub async fn add_article_field(&self, token: Option<&str>, field: Value) -> Result<(), String> {
        let made = self.send(token, "POST", "/fields/articles", field).await;
        if made.status != 200 {
            return Err(format!("could not make the field: {}", made.status));
        }
        Ok(())
    }
}

/// An answer with a status of 300 or more is an error that carries the answer's text, so a step stops at the refused call and not later.
pub(crate) fn refused(what: &str, status: u16, text: &str) -> Result<(), String> {
    if status >= 300 {
        return Err(format!("{what}: {text}"));
    }
    Ok(())
}
