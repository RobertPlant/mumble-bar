use std::ffi::{CStr, c_char, c_void};

pub type PluginId = u32;
pub type ConnectionId = i32;
/// The user's session on this connection, not their registered account
pub type UserId = u32;
pub type ChannelId = i32;
pub type ErrorCode = i32;

pub const OK: ErrorCode = 0;

#[repr(C)]
pub struct Version {
    pub major: i32,
    pub minor: i32,
    pub patch: i32,
}

#[repr(C)]
pub struct StringWrapper {
    pub data: *const c_char,
    pub size: usize,
    pub needs_releasing: bool,
}

/// The first ten fields of MumbleAPI_v_1_x, in the order of plugins/MumblePlugin.h in Mumble's
/// source (https://github.com/mumble-voip/mumble). The plugin only ever reads this struct, so the
/// fields after these are left out. `get_all_users` and `get_all_channels` aren't called, they're
/// here to keep the later fields at the right offsets. API 1.0 and 1.2 only differ in the last
/// field, `playSample`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawApi {
    free_memory: unsafe extern "C" fn(PluginId, *const c_void) -> ErrorCode,
    get_active_server_connection: unsafe extern "C" fn(PluginId, *mut ConnectionId) -> ErrorCode,
    is_connection_synchronized:
        unsafe extern "C" fn(PluginId, ConnectionId, *mut bool) -> ErrorCode,
    get_local_user_id: unsafe extern "C" fn(PluginId, ConnectionId, *mut UserId) -> ErrorCode,
    get_user_name:
        unsafe extern "C" fn(PluginId, ConnectionId, UserId, *mut *const c_char) -> ErrorCode,
    get_channel_name:
        unsafe extern "C" fn(PluginId, ConnectionId, ChannelId, *mut *const c_char) -> ErrorCode,
    get_all_users:
        unsafe extern "C" fn(PluginId, ConnectionId, *mut *mut UserId, *mut usize) -> ErrorCode,
    get_all_channels:
        unsafe extern "C" fn(PluginId, ConnectionId, *mut *mut ChannelId, *mut usize) -> ErrorCode,
    get_channel_of_user:
        unsafe extern "C" fn(PluginId, ConnectionId, UserId, *mut ChannelId) -> ErrorCode,
    get_users_in_channel: unsafe extern "C" fn(
        PluginId,
        ConnectionId,
        ChannelId,
        *mut *mut UserId,
        *mut usize,
    ) -> ErrorCode,
}

#[derive(Debug, thiserror::Error)]
#[error("Mumble's {call} failed with error {code}")]
pub struct ApiError {
    call: &'static str,
    code: ErrorCode,
}

fn check(call: &'static str, code: ErrorCode) -> Result<(), ApiError> {
    match code {
        OK => Ok(()),
        code => Err(ApiError { call, code }),
    }
}

/// Mumble's API with this plugin's ID, so each call only needs its own arguments
#[derive(Clone, Copy)]
pub struct Api {
    pub raw: RawApi,
    pub id: PluginId,
}

impl Api {
    pub fn active_connection(&self) -> Result<ConnectionId, ApiError> {
        let mut connection = 0;
        check("getActiveServerConnection", unsafe {
            (self.raw.get_active_server_connection)(self.id, &mut connection)
        })?;
        Ok(connection)
    }

    pub fn is_synchronized(&self, connection: ConnectionId) -> Result<bool, ApiError> {
        let mut synchronized = false;
        check("isConnectionSynchronized", unsafe {
            (self.raw.is_connection_synchronized)(self.id, connection, &mut synchronized)
        })?;
        Ok(synchronized)
    }

    pub fn local_user(&self, connection: ConnectionId) -> Result<UserId, ApiError> {
        let mut user = 0;
        check("getLocalUserID", unsafe {
            (self.raw.get_local_user_id)(self.id, connection, &mut user)
        })?;
        Ok(user)
    }

    pub fn channel_of(
        &self,
        connection: ConnectionId,
        user: UserId,
    ) -> Result<ChannelId, ApiError> {
        let mut channel = 0;
        check("getChannelOfUser", unsafe {
            (self.raw.get_channel_of_user)(self.id, connection, user, &mut channel)
        })?;
        Ok(channel)
    }

    pub fn channel_name(
        &self,
        connection: ConnectionId,
        channel: ChannelId,
    ) -> Result<String, ApiError> {
        let mut name = std::ptr::null();
        check("getChannelName", unsafe {
            (self.raw.get_channel_name)(self.id, connection, channel, &mut name)
        })?;
        Ok(self.take_string(name))
    }

    pub fn user_name(&self, connection: ConnectionId, user: UserId) -> Result<String, ApiError> {
        let mut name = std::ptr::null();
        check("getUserName", unsafe {
            (self.raw.get_user_name)(self.id, connection, user, &mut name)
        })?;
        Ok(self.take_string(name))
    }

    pub fn users_in(
        &self,
        connection: ConnectionId,
        channel: ChannelId,
    ) -> Result<Vec<UserId>, ApiError> {
        let mut list = std::ptr::null_mut();
        let mut count = 0;
        check("getUsersInChannel", unsafe {
            (self.raw.get_users_in_channel)(self.id, connection, channel, &mut list, &mut count)
        })?;
        if list.is_null() {
            return Ok(Vec::new());
        }
        let users = unsafe { std::slice::from_raw_parts(list, count) }.to_vec();
        self.free(list.cast_const().cast());
        Ok(users)
    }

    /// Copies a string Mumble handed over, then gives its memory back
    fn take_string(&self, text: *const c_char) -> String {
        if text.is_null() {
            return String::new();
        }
        let owned = unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned();
        self.free(text.cast());
        owned
    }

    fn free(&self, pointer: *const c_void) {
        if let Err(error) = check("freeMemory", unsafe {
            (self.raw.free_memory)(self.id, pointer)
        }) {
            crate::log(&error);
        }
    }
}
