//! HarmonyOS Node-API 绑定：只在 `target_env = "ohos"` 下编译。

use std::ffi::{CStr, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};

use anyhow::Result;
use serde_json::{Value as JsonValue, json};

use crate::api;

type Env = *mut c_void;
type NapiValue = *mut c_void;
type CallbackInfo = *mut c_void;
type Callback = unsafe extern "C" fn(Env, CallbackInfo) -> NapiValue;

#[repr(C)]
struct PropertyDescriptor {
    utf8name: *const c_char,
    name: NapiValue,
    method: Option<Callback>,
    getter: Option<Callback>,
    setter: Option<Callback>,
    value: NapiValue,
    attributes: u32,
    data: *mut c_void,
}

#[repr(C)]
struct NapiModule {
    nm_version: i32,
    nm_flags: u32,
    nm_filename: *const c_char,
    nm_register_func: Option<unsafe extern "C" fn(Env, NapiValue) -> NapiValue>,
    nm_modname: *const c_char,
    nm_priv: *mut c_void,
    reserved: [*mut c_void; 4],
}

#[repr(transparent)]
struct SyncModule(NapiModule);
unsafe impl Sync for SyncModule {}

#[link(name = "ace_napi.z")]
unsafe extern "C" {
    fn napi_define_properties(
        env: Env,
        object: NapiValue,
        property_count: usize,
        properties: *const PropertyDescriptor,
    ) -> i32;
    fn napi_get_cb_info(
        env: Env,
        cbinfo: CallbackInfo,
        argc: *mut usize,
        argv: *mut NapiValue,
        this_arg: *mut NapiValue,
        data: *mut *mut c_void,
    ) -> i32;
    fn napi_get_value_string_utf8(
        env: Env,
        value: NapiValue,
        buf: *mut c_char,
        bufsize: usize,
        result: *mut usize,
    ) -> i32;
    fn napi_create_string_utf8(
        env: Env,
        str: *const c_char,
        length: usize,
        result: *mut NapiValue,
    ) -> i32;
    fn napi_get_undefined(env: Env, result: *mut NapiValue) -> i32;
    fn napi_module_register(module: *const NapiModule);
}

unsafe fn value_to_string(env: Env, value: NapiValue) -> Option<String> {
    let mut len = 0usize;
    let status =
        unsafe { napi_get_value_string_utf8(env, value, std::ptr::null_mut(), 0, &mut len) };
    if status != 0 {
        return None;
    }
    let mut buf = vec![0u8; len + 1];
    let mut written = 0usize;
    let status = unsafe {
        napi_get_value_string_utf8(env, value, buf.as_mut_ptr().cast(), buf.len(), &mut written)
    };
    if status != 0 {
        return None;
    }
    buf.truncate(written);
    String::from_utf8(buf).ok()
}

unsafe fn callback_args(env: Env, info: CallbackInfo, max: usize) -> Vec<String> {
    let mut argv = vec![std::ptr::null_mut(); max];
    let mut argc = max;
    let status = unsafe {
        napi_get_cb_info(
            env,
            info,
            &mut argc,
            argv.as_mut_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if status != 0 {
        return Vec::new();
    }
    let count = argc.min(max);
    let mut args = Vec::with_capacity(count);
    for value in &argv[..count] {
        args.push(unsafe { value_to_string(env, *value) }.unwrap_or_default());
    }
    args
}

unsafe fn undefined(env: Env) -> NapiValue {
    let mut result: NapiValue = std::ptr::null_mut();
    unsafe { napi_get_undefined(env, &mut result) };
    result
}

unsafe fn string_result(env: Env, text: &str) -> NapiValue {
    let mut result: NapiValue = std::ptr::null_mut();
    let status =
        unsafe { napi_create_string_utf8(env, text.as_ptr().cast(), text.len(), &mut result) };
    if status != 0 {
        return unsafe { undefined(env) };
    }
    result
}

fn call_json(
    env: Env,
    info: CallbackInfo,
    max_args: usize,
    handler: fn(Vec<String>) -> Result<JsonValue>,
) -> NapiValue {
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let args = unsafe { callback_args(env, info, max_args) };
        handler(args).unwrap_or_else(|error| json!({ "ok": false, "error": format!("{error:#}") }))
    }));
    let value = match outcome {
        Ok(value) => value,
        Err(_) => json!({ "ok": false, "error": "内部错误" }),
    };
    unsafe { string_result(env, &value.to_string()) }
}

unsafe extern "C" fn napi_init_store(env: Env, info: CallbackInfo) -> NapiValue {
    call_json(env, info, 1, api::api_init_store)
}

unsafe extern "C" fn napi_judge(env: Env, info: CallbackInfo) -> NapiValue {
    call_json(env, info, 1, api::api_judge)
}

unsafe extern "C" fn napi_save_record(env: Env, info: CallbackInfo) -> NapiValue {
    call_json(env, info, 1, api::api_save_record)
}

unsafe extern "C" fn napi_list_records(env: Env, info: CallbackInfo) -> NapiValue {
    call_json(env, info, 1, api::api_list_records)
}

unsafe extern "C" fn napi_delete_record(env: Env, info: CallbackInfo) -> NapiValue {
    call_json(env, info, 1, api::api_delete_record)
}

unsafe extern "C" fn napi_provinces(env: Env, info: CallbackInfo) -> NapiValue {
    call_json(env, info, 0, api::api_provinces)
}

unsafe extern "C" fn napi_cities(env: Env, info: CallbackInfo) -> NapiValue {
    call_json(env, info, 1, api::api_cities)
}

unsafe extern "C" fn napi_find_city(env: Env, info: CallbackInfo) -> NapiValue {
    call_json(env, info, 2, api::api_find_city)
}

const fn prop(name: &'static CStr, method: Callback) -> PropertyDescriptor {
    PropertyDescriptor {
        utf8name: name.as_ptr(),
        name: std::ptr::null_mut(),
        method: Some(method),
        getter: None,
        setter: None,
        value: std::ptr::null_mut(),
        attributes: 0,
        data: std::ptr::null_mut(),
    }
}

unsafe extern "C" fn init_module(env: Env, exports: NapiValue) -> NapiValue {
    let props = [
        prop(c"initStore", napi_init_store),
        prop(c"judge", napi_judge),
        prop(c"saveRecord", napi_save_record),
        prop(c"listRecords", napi_list_records),
        prop(c"deleteRecord", napi_delete_record),
        prop(c"provinces", napi_provinces),
        prop(c"cities", napi_cities),
        prop(c"findCity", napi_find_city),
    ];
    unsafe {
        napi_define_properties(env, exports, props.len(), props.as_ptr());
    }
    exports
}

static MODULE: SyncModule = SyncModule(NapiModule {
    nm_version: 1,
    nm_flags: 0,
    nm_filename: c"baguabazi_ohos".as_ptr(),
    nm_register_func: Some(init_module),
    nm_modname: c"baguabazi_ohos".as_ptr(),
    nm_priv: std::ptr::null_mut(),
    reserved: [std::ptr::null_mut(); 4],
});

extern "C" fn register_module() {
    unsafe { napi_module_register(&MODULE.0) };
}

#[used]
#[unsafe(link_section = ".init_array")]
static INIT_ARRAY: extern "C" fn() = register_module;
