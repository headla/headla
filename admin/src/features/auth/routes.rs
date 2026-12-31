//! The routes of the `auth` feature: the addresses it answers, what each page is called, which right panel it
//! has, and the page it draws (`Screen`).

use super::pages::providers::ProvidersPage;
use super::pages::recovery::{ConfirmEmailPage, ForgotPage, SetPasswordPage};
use super::pages::tokens::TokensPage;
use crate::i18n::t;
use crate::router::{Need, PageKind, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// API tokens: `/admin/tokens`.
    Tokens,
    /// Choosing a password from an emailed link: `/admin/set-password#token=…`.
    SetPassword,
    /// "I forgot my password": `/admin/forgot-password`.
    ForgotPassword,
    /// Confirming a new email address from an emailed link: `/admin/confirm-email#token=…`.
    ConfirmEmail,
    /// The sign-in providers an administrator turns on: `/admin/sign-in-providers`.
    Providers,
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Tokens => [Route::Tokens],
            Route::SetPassword => [Route::SetPassword],
            Route::ForgotPassword => [Route::ForgotPassword],
            Route::ConfirmEmail => [Route::ConfirmEmail],
            Route::Providers => [Route::Providers],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["tokens"] => Some(Route::Tokens),
            ["set-password"] => Some(Route::SetPassword),
            ["forgot-password"] => Some(Route::ForgotPassword),
            ["confirm-email"] => Some(Route::ConfirmEmail),
            ["sign-in-providers"] => Some(Route::Providers),
            _ => None,
        }
    }

    fn path(&self) -> String {
        match self {
            Route::Tokens => "/tokens".into(),
            Route::SetPassword => "/set-password".into(),
            Route::ForgotPassword => "/forgot-password".into(),
            Route::ConfirmEmail => "/confirm-email".into(),
            Route::Providers => "/sign-in-providers".into(),
        }
    }

    fn title(&self) -> String {
        match self {
            Route::Tokens => t!("common-api-tokens"),
            Route::SetPassword => t!("auth-routes-choose-password"),
            Route::ForgotPassword => t!("auth-routes-forgot-your-password"),
            Route::ConfirmEmail => t!("auth-routes-confirm-your-email"),
            Route::Providers => t!("auth-providers-title"),
        }
    }

    fn panel(&self, _: bool) -> Panel {
        match self {
            Route::Tokens => Panel::of("list"),
            Route::Providers => Panel::NOTHING,
            Route::SetPassword | Route::ForgotPassword | Route::ConfirmEmail => Panel::NOTHING,
        }
    }

    /// The sign-in providers are a form; the tokens are a list.
    fn kind(&self, _: bool) -> PageKind {
        match self {
            Route::Providers => PageKind::Form,
            _ => PageKind::List,
        }
    }

    fn section(&self) -> String {
        match self {
            Route::Tokens => "tokens".into(),
            Route::Providers => "sign-in-providers".into(),
            Route::SetPassword | Route::ForgotPassword | Route::ConfirmEmail => "sign-in".into(),
        }
    }

    /// The API tokens need the right to read them and the sign-in providers the right to change the settings; the pages an emailed
    /// link opens need nothing (issue #544).
    fn needs(&self) -> Need {
        match self {
            Route::Tokens => Need::on("headla:tokens", "select"),
            Route::Providers => Need::on("headla:settings", "update"),
            Route::SetPassword | Route::ForgotPassword | Route::ConfirmEmail => Need::Anyone,
        }
    }

    fn render(&self) -> Element {
        match self {
            Route::Tokens => rsx! { TokensPage {} },
            Route::SetPassword => rsx! { SetPasswordPage {} },
            Route::ForgotPassword => rsx! { ForgotPage {} },
            Route::ConfirmEmail => rsx! { ConfirmEmailPage {} },
            Route::Providers => rsx! { ProvidersPage {} },
        }
    }
}
