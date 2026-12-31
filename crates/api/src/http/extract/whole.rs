//! The body of a request that is no upload, read whole (issue #1859). How large it may be depends on who sends it and on the route, and is
//! looked at before its first byte is read; so is the room it takes in memory, which it keeps until the request is answered. The body has a
//! time as a whole beside the one for a pause (`middleware::slow_body`).

use super::caller::known_in;
use crate::http::edge::Edge;
use crate::http::holds::{MAX_FEW_FIELDS_BYTES, MAX_VISITOR_BODY_BYTES, SMALL};
use crate::http::middleware::{Stalled, MAX_BODY_BYTES};
use axum::body::{Body, Bytes, HttpBody};
use axum::extract::Request;
use axum::http::Extensions;
use headla_core::{ApiError as CoreError, Caller};
use headla_services::{share_of, Held, Room};
use http_body_util::BodyExt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tower_http::timeout::{DeadlineBody, TimeoutError};

/// Why a body was not read.
#[derive(Debug)]
pub enum NotRead {
    /// It is refused: too large, too slow, or without room.
    Refused(CoreError),
    /// It broke off, or stood still.
    Broken(axum::Error),
}

/// Kept in the extensions of a request of a route that reads only a few fields.
#[derive(Debug, Clone)]
struct FewFields;

/// The request, marked as one whose body has only a few fields: a layer of the routes under `/auth` and `/setup`.
pub async fn few_fields(mut req: Request) -> Request {
    req.extensions_mut().insert(FewFields);
    req
}

/// Is somebody signed in, a person or an API token?
fn signed_in(caller: &Caller) -> bool {
    caller.user.is_some() || caller.token.is_some()
}

/// The largest body of the request. Whoever is signed in is known by now: every route that asks who sends the request does so before it reads
/// the body.
fn most(extensions: &Extensions) -> usize {
    if extensions.get::<FewFields>().is_some() {
        MAX_FEW_FIELDS_BYTES
    } else if known_in(extensions).is_some_and(signed_in) {
        MAX_BODY_BYTES
    } else {
        MAX_VISITOR_BODY_BYTES
    }
}

/// How the body of a request is read, kept in its extensions.
#[derive(Debug, Clone)]
pub struct Reading {
    bodies: Arc<Room>,
    visitor_bodies: Arc<Room>,
    /// A body of this size or less takes no room.
    small: usize,
    limit: Duration,
    /// Whose share the body counts in when nobody is signed in: that of the address.
    address: String,
    /// The length of the body as it was sent (`Content-Length`): the layers around a body do not hand it on.
    length: Option<u64>,
    held: Arc<Mutex<Vec<Held>>>,
}

impl Reading {
    /// The reading of `body`, sent from `address`. The room it takes is free when the last copy of this is dropped.
    pub fn of(edge: &Edge, address: String, body: &Body) -> Reading {
        Reading {
            bodies: edge.holds.bodies.clone(),
            visitor_bodies: edge.holds.visitor_bodies.clone(),
            small: SMALL,
            limit: edge.read_limits.body,
            address,
            length: body.size_hint().upper(),
            held: Arc::default(),
        }
    }

    fn held(&self) -> usize {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.iter().map(Held::bytes).sum()
    }

    /// Take room for `bytes`, or for what the request does not hold of them yet: a body that was read for old keys is read again.
    async fn hold(&self, extensions: &Extensions, bytes: usize) -> Result<(), CoreError> {
        let held = self.held();
        if bytes <= self.small.max(held) {
            return Ok(());
        }
        let signed = known_in(extensions).filter(|c| signed_in(c));
        let (room, who) = match signed {
            Some(caller) => (&self.bodies, share_of(caller)),
            None => (&self.visitor_bodies, self.address.clone()),
        };
        let more = room.take(&who, bytes - held).await?;
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.push(more);
        Ok(())
    }
}

/// The bytes that the body of a request with these extensions will have at most, refused when that is more than it may have.
fn size(extensions: &Extensions, body: &Body) -> Result<usize, CoreError> {
    let most = most(extensions);
    let sent = extensions.get::<Reading>().and_then(|r| r.length);
    let Some(length) = body.size_hint().upper().or(sent) else {
        return Ok(most);
    };
    let length = usize::try_from(length).ok().filter(|n| *n <= most);
    length.ok_or(CoreError::BodyTooLarge)
}

/// All bytes of `body`, of the request with these extensions.
pub async fn whole(extensions: &Extensions, body: Body) -> Result<Bytes, NotRead> {
    let size = size(extensions, &body).map_err(NotRead::Refused)?;
    let reading = extensions.get::<Reading>();
    if let Some(reading) = reading {
        let room = reading.hold(extensions, size).await;
        room.map_err(NotRead::Refused)?;
    }
    let mut body = match reading {
        Some(reading) => Body::new(DeadlineBody::new(reading.limit, body)),
        None => body,
    };
    // All of its memory at once, which has room or is small: it never grows and is never moved.
    let mut bytes = Vec::with_capacity(size);
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|e| broken(extensions, e))?;
        let data = frame.data_ref().map_or(&[][..], |d| d.as_ref());
        if bytes.len() + data.len() > size {
            return Err(NotRead::Refused(CoreError::BodyTooLarge));
        }
        bytes.extend_from_slice(data);
    }
    Ok(Bytes::from(bytes))
}

/// What an error of the body says: that its time as a whole is over, or that it broke off.
fn broken(extensions: &Extensions, error: axum::Error) -> NotRead {
    let error = error.into_inner();
    if error.is::<TimeoutError>() {
        Stalled::note(extensions);
        return NotRead::Refused(CoreError::BodyTooSlow);
    }
    NotRead::Broken(axum::Error::new(error))
}

#[cfg(test)]
#[path = "whole_tests.rs"]
mod tests;
