#![allow(non_snake_case)]

mod bar;
mod ffi;
mod status;

use std::collections::BTreeSet;
use std::ffi::c_void;
use std::io::Write;
use std::sync::{Mutex, MutexGuard, PoisonError};

use ffi::{Api, ApiError, ChannelId, ConnectionId, ErrorCode, PluginId, RawApi, UserId};

const NAME: &str = "Mumble bar";
// Mumble_TalkingState: 1 talking, 2 whispering, 3 shouting count as talking. 0 is passive and
// 4 is "talking, but muted by you"
const TALKING: i32 = 1;
const SHOUTING: i32 = 3;

/// Mumble's API has no "is this user talking", so the plugin keeps that itself from the events
struct State {
    raw: Option<RawApi>,
    id: PluginId,
    talking: BTreeSet<UserId>,
}

static STATE: Mutex<State> = Mutex::new(State {
    raw: None,
    id: 0,
    talking: BTreeSet::new(),
});

fn lock() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Writes an error and its causes to Mumble's stderr. Never panics: a panic here would unwind
/// into Mumble and abort it
fn log(error: &dyn std::error::Error) {
    let chain: Vec<String> = std::iter::successors(Some(error), |error| error.source())
        .map(ToString::to_string)
        .collect();
    let _ = writeln!(std::io::stderr(), "mumble-bar: {}", chain.join(": "));
}

/// Copies what a refresh needs and lets go of the lock, as the API calls can wait on Mumble's
/// main thread, which could be waiting on the lock for another event
fn snapshot() -> Option<(Api, BTreeSet<UserId>)> {
    let state = lock();
    let raw = state.raw?;
    Some((Api { raw, id: state.id }, state.talking.clone()))
}

/// The status for your current channel, or None while the server is still sending its state
fn channel_status(
    api: &Api,
    connection: ConnectionId,
    talking: &BTreeSet<UserId>,
) -> Result<Option<serde_json::Value>, ApiError> {
    if !api.is_synchronized(connection)? {
        return Ok(None);
    }
    let channel = api.channel_of(connection, api.local_user(connection)?)?;
    let members = api
        .users_in(connection, channel)?
        .into_iter()
        .map(|user| {
            Ok(bar::Member {
                name: api.user_name(connection, user)?,
                is_talking: talking.contains(&user),
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(Some(bar::status(
        &api.channel_name(connection, channel)?,
        &members,
    )))
}

fn show(status: &serde_json::Value) {
    if let Err(error) = status::write(status) {
        log(&error);
    }
}

fn refresh(connection: ConnectionId) {
    let Some((api, talking)) = snapshot() else {
        return;
    };
    match channel_status(&api, connection, &talking) {
        Ok(Some(status)) => show(&status),
        // connecting or disconnecting: hide the block rather than leave the last channel up
        Ok(None) => show(&bar::empty()),
        Err(error) => log(&error),
    }
}

fn forget(user: UserId) {
    lock().talking.remove(&user);
}

/// Mumble copies these strings straight away using `size`, so static text needs no releasing
fn wrap(text: &'static str) -> ffi::StringWrapper {
    ffi::StringWrapper {
        data: text.as_ptr().cast(),
        size: text.len(),
        needs_releasing: false,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_init(id: PluginId) -> ErrorCode {
    lock().id = id;
    // enabled mid-call: show the channel now rather than at the next event. Not connected is the
    // usual case at Mumble's start, so that error is expected and not logged
    if let Some((api, _)) = snapshot()
        && let Ok(connection) = api.active_connection()
    {
        refresh(connection);
    }
    ffi::OK
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_shutdown() {
    lock().talking.clear();
    show(&bar::empty());
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_getName() -> ffi::StringWrapper {
    wrap(NAME)
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_getAuthor() -> ffi::StringWrapper {
    wrap(env!("CARGO_PKG_AUTHORS"))
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_getDescription() -> ffi::StringWrapper {
    wrap(env!("CARGO_PKG_DESCRIPTION"))
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_getAPIVersion() -> ffi::Version {
    // everything used is in 1.0, which Mumble 1.4 and later all provide
    ffi::Version {
        major: 1,
        minor: 0,
        patch: 0,
    }
}

/// # Safety
/// Mumble passes its MumbleAPI struct, which starts with the fields `RawApi` declares
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mumble_registerAPIFunctions(api: *mut c_void) {
    lock().raw = Some(unsafe { *api.cast::<RawApi>() });
}

/// Nothing to release: every string handed to Mumble is static
#[unsafe(no_mangle)]
pub extern "C" fn mumble_releaseResource(_pointer: *const c_void) {}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_onServerSynchronized(connection: ConnectionId) {
    refresh(connection);
}

/// Mumble calls this on its network thread, just before the connection goes, so it only clears
/// state and doesn't call back into the API
#[unsafe(no_mangle)]
pub extern "C" fn mumble_onServerDisconnected(_connection: ConnectionId) {
    lock().talking.clear();
    show(&bar::empty());
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_onChannelEntered(
    connection: ConnectionId,
    _user: UserId,
    _previous: ChannelId,
    _new: ChannelId,
) {
    refresh(connection);
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_onChannelExited(
    connection: ConnectionId,
    user: UserId,
    _channel: ChannelId,
) {
    forget(user);
    // when you move, this fires before Mumble updates your channel, and the enter event comes
    // straight after, so refreshing here would show your old channel without you for a moment
    let is_you = snapshot().is_some_and(|(api, _)| api.local_user(connection).ok() == Some(user));
    if !is_you {
        refresh(connection);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_onChannelRenamed(connection: ConnectionId, _channel: ChannelId) {
    refresh(connection);
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_onUserRemoved(connection: ConnectionId, user: UserId) {
    forget(user);
    refresh(connection);
}

#[unsafe(no_mangle)]
pub extern "C" fn mumble_onUserTalkingStateChanged(
    connection: ConnectionId,
    user: UserId,
    state: i32,
) {
    let is_talking = (TALKING..=SHOUTING).contains(&state);
    {
        let mut locked = lock();
        match is_talking {
            true => locked.talking.insert(user),
            false => locked.talking.remove(&user),
        };
    }
    refresh(connection);
}
