//! Anbindung an den OpenXR-Loader: Aushandeln, Instanz anlegen und die
//! abgefangenen Funktionen. Alles, was nicht abgefangen wird, geht unveraendert
//! an die naechste Schicht.

use std::collections::HashMap;
use std::ffi::{CStr, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, RwLock};

use openxr_sys as xr;
use pitwindow_core::paths::LAYER_NAME;
use xr::Handle;

use crate::log::log;
use crate::session::{Fns, SessionState, load_fn};

pub struct Instance {
    next_gipa: xr::pfn::GetInstanceProcAddr,
    destroy_instance: xr::pfn::DestroyInstance,
    create_session: xr::pfn::CreateSession,
    destroy_session: xr::pfn::DestroySession,
    end_frame: xr::pfn::EndFrame,
    fns: Option<Fns>,
}

struct SessionEntry {
    instance: xr::Instance,
    inst: Arc<Instance>,
    state: Option<Arc<Mutex<SessionState>>>,
}

static INSTANCES: LazyLock<RwLock<HashMap<u64, Arc<Instance>>>> = LazyLock::new(Default::default);
static SESSIONS: LazyLock<Mutex<HashMap<u64, SessionEntry>>> = LazyLock::new(Default::default);
static LAST_NEXT_GIPA: Mutex<Option<xr::pfn::GetInstanceProcAddr>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn instance(h: xr::Instance) -> Option<Arc<Instance>> {
    INSTANCES.read().unwrap_or_else(|e| e.into_inner()).get(&h.into_raw()).cloned()
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "?".into())
}

fn guard(fallback: xr::Result, f: impl FnOnce() -> xr::Result) -> xr::Result {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(p) => {
            log!("Interner Fehler (abgefangen): {}", panic_text(&*p));
            fallback
        }
    }
}

pub unsafe fn negotiate(
    loader_info: *const xr::NegotiateLoaderInfo,
    layer_name: *const c_char,
    request: *mut xr::NegotiateApiLayerRequest,
) -> xr::Result {
    unsafe {
        if loader_info.is_null() || request.is_null() {
            return xr::Result::ERROR_INITIALIZATION_FAILED;
        }
        let li = &*loader_info;
        if li.struct_type != xr::NegotiateLoaderInfo::TYPE
            || li.struct_version != xr::NegotiateLoaderInfo::VERSION
            || li.struct_size != size_of::<xr::NegotiateLoaderInfo>()
        {
            return xr::Result::ERROR_INITIALIZATION_FAILED;
        }
        let rq = &mut *request;
        if rq.struct_type != xr::NegotiateApiLayerRequest::TYPE
            || rq.struct_version != xr::NegotiateApiLayerRequest::VERSION
            || rq.struct_size != size_of::<xr::NegotiateApiLayerRequest>()
        {
            return xr::Result::ERROR_INITIALIZATION_FAILED;
        }
        let iface = xr::CURRENT_LOADER_API_LAYER_VERSION as u32;
        if li.min_interface_version > iface || li.max_interface_version < iface {
            return xr::Result::ERROR_INITIALIZATION_FAILED;
        }
        if !layer_name.is_null() && CStr::from_ptr(layer_name).to_bytes() != LAYER_NAME.as_bytes() {
            return xr::Result::ERROR_INITIALIZATION_FAILED;
        }
        // Wir benutzen nur Funktionen aus OpenXR 1.0.
        let api = if li.max_api_version.into_raw() < xr::CURRENT_API_VERSION.into_raw() {
            li.max_api_version
        } else {
            xr::CURRENT_API_VERSION
        };
        rq.layer_interface_version = iface;
        rq.layer_api_version = api;
        rq.get_instance_proc_addr = Some(hook_gipa);
        rq.create_api_layer_instance = Some(create_api_layer_instance);
        log!("Mit dem OpenXR-Loader verbunden ({})", crate::log::exe_name());
        xr::Result::SUCCESS
    }
}

unsafe extern "system" fn create_api_layer_instance(
    info: *const xr::InstanceCreateInfo,
    layer_info: *const xr::ApiLayerCreateInfo,
    out: *mut xr::Instance,
) -> xr::Result {
    guard(xr::Result::ERROR_INITIALIZATION_FAILED, || unsafe {
        if layer_info.is_null() || (*layer_info).next_info.is_null() || out.is_null() {
            return xr::Result::ERROR_INITIALIZATION_FAILED;
        }
        let next = *(*layer_info).next_info;
        let name = CStr::from_ptr(next.layer_name.as_ptr());
        if name.to_bytes() != LAYER_NAME.as_bytes() {
            log!("Unerwartete Layer-Kette: {name:?}");
            return xr::Result::ERROR_INITIALIZATION_FAILED;
        }
        let (Some(next_gipa), Some(next_create)) = (next.next_get_instance_proc_addr, next.next_create_api_layer_instance) else {
            return xr::Result::ERROR_INITIALIZATION_FAILED;
        };
        let mut li = *layer_info;
        li.next_info = next.next;
        let r = next_create(info, &li, out);
        if r.into_raw() < 0 {
            log!("Instanz konnte nicht angelegt werden: {r:?}");
            return r;
        }
        let handle = *out;
        *lock(&LAST_NEXT_GIPA) = Some(next_gipa);

        if !info.is_null() {
            let app = CStr::from_ptr((*info).application_info.application_name.as_ptr()).to_string_lossy();
            let engine = CStr::from_ptr((*info).application_info.engine_name.as_ptr()).to_string_lossy();
            log!("Instanz angelegt: Anwendung „{app}“, Engine „{engine}“");
        }

        let core = (|| {
            Some((
                load_fn::<xr::pfn::DestroyInstance>(next_gipa, handle, c"xrDestroyInstance")?,
                load_fn::<xr::pfn::CreateSession>(next_gipa, handle, c"xrCreateSession")?,
                load_fn::<xr::pfn::DestroySession>(next_gipa, handle, c"xrDestroySession")?,
                load_fn::<xr::pfn::EndFrame>(next_gipa, handle, c"xrEndFrame")?,
            ))
        })();
        let Some((destroy_instance, create_session, destroy_session, end_frame)) = core else {
            log!("Grundfunktionen fehlen – PitWindow bleibt passiv");
            return r;
        };
        let fns = Fns::load(next_gipa, handle);
        if fns.is_none() {
            log!("Benötigte Funktionen fehlen – PitWindow bleibt passiv");
        }
        let inst = Arc::new(Instance { next_gipa, destroy_instance, create_session, destroy_session, end_frame, fns });
        INSTANCES.write().unwrap_or_else(|e| e.into_inner()).insert(handle.into_raw(), inst);
        r
    })
}

unsafe fn as_void<T: Copy>(f: T) -> Option<xr::pfn::VoidFunction> {
    unsafe { Some(std::mem::transmute_copy::<T, xr::pfn::VoidFunction>(&f)) }
}

unsafe extern "system" fn hook_gipa(
    inst: xr::Instance,
    name: *const c_char,
    function: *mut Option<xr::pfn::VoidFunction>,
) -> xr::Result {
    guard(xr::Result::ERROR_RUNTIME_FAILURE, || unsafe {
        if name.is_null() || function.is_null() {
            return xr::Result::ERROR_VALIDATION_FAILURE;
        }
        let n = CStr::from_ptr(name).to_bytes();
        if n == b"xrGetInstanceProcAddr" {
            *function = as_void::<xr::pfn::GetInstanceProcAddr>(hook_gipa);
            return xr::Result::SUCCESS;
        }
        let Some(i) = instance(inst) else {
            let next = *lock(&LAST_NEXT_GIPA);
            return match next {
                Some(g) => g(inst, name, function),
                None => {
                    *function = None;
                    xr::Result::ERROR_HANDLE_INVALID
                }
            };
        };
        let r = (i.next_gipa)(inst, name, function);
        if r != xr::Result::SUCCESS || (*function).is_none() {
            return r;
        }
        let active = i.fns.is_some();
        let hook = match n {
            b"xrDestroyInstance" => as_void::<xr::pfn::DestroyInstance>(hook_destroy_instance),
            b"xrCreateSession" if active => as_void::<xr::pfn::CreateSession>(hook_create_session),
            b"xrDestroySession" => as_void::<xr::pfn::DestroySession>(hook_destroy_session),
            b"xrEndFrame" => as_void::<xr::pfn::EndFrame>(hook_end_frame),
            _ => None,
        };
        if hook.is_some() {
            *function = hook;
        }
        r
    })
}

unsafe extern "system" fn hook_destroy_instance(inst: xr::Instance) -> xr::Result {
    guard(xr::Result::ERROR_RUNTIME_FAILURE, || unsafe {
        let removed = INSTANCES.write().unwrap_or_else(|e| e.into_inner()).remove(&inst.into_raw());
        let Some(i) = removed else {
            return xr::Result::ERROR_HANDLE_INVALID;
        };
        // Sitzungen dieser Instanz verschwinden mit ihr.
        let orphans: Vec<SessionEntry> = {
            let mut s = lock(&SESSIONS);
            let keys: Vec<u64> = s.iter().filter(|(_, e)| e.instance == inst).map(|(k, _)| *k).collect();
            keys.into_iter().filter_map(|k| s.remove(&k)).collect()
        };
        for e in orphans {
            if let Some(st) = e.state {
                lock(&st).shutdown(false);
            }
        }
        (i.destroy_instance)(inst)
    })
}

unsafe extern "system" fn hook_create_session(
    inst: xr::Instance,
    info: *const xr::SessionCreateInfo,
    out: *mut xr::Session,
) -> xr::Result {
    guard(xr::Result::ERROR_RUNTIME_FAILURE, || unsafe {
        let Some(i) = instance(inst) else {
            return xr::Result::ERROR_HANDLE_INVALID;
        };
        let r = (i.create_session)(inst, info, out);
        if r.into_raw() < 0 || info.is_null() || out.is_null() {
            return r;
        }
        let session = *out;
        let state = match i.fns {
            Some(fns) => match catch_unwind(AssertUnwindSafe(|| SessionState::new(inst, fns, &*info, session))) {
                Ok(Ok(s)) => Some(Arc::new(Mutex::new(s))),
                Ok(Err(e)) => {
                    log!("PitWindow bleibt in dieser Sitzung passiv: {e}");
                    None
                }
                Err(p) => {
                    log!("Interner Fehler beim Sitzungsstart: {}", panic_text(&*p));
                    None
                }
            },
            None => None,
        };
        lock(&SESSIONS).insert(session.into_raw(), SessionEntry { instance: inst, inst: i, state });
        r
    })
}

unsafe extern "system" fn hook_destroy_session(session: xr::Session) -> xr::Result {
    guard(xr::Result::ERROR_RUNTIME_FAILURE, || unsafe {
        let entry = lock(&SESSIONS).remove(&session.into_raw());
        let Some(e) = entry else {
            return xr::Result::ERROR_HANDLE_INVALID;
        };
        if let Some(st) = e.state {
            let _ = catch_unwind(AssertUnwindSafe(|| lock(&st).shutdown(true)));
        }
        (e.inst.destroy_session)(session)
    })
}

unsafe extern "system" fn hook_end_frame(session: xr::Session, info: *const xr::FrameEndInfo) -> xr::Result {
    guard(xr::Result::ERROR_RUNTIME_FAILURE, || unsafe {
        let (inst, state) = {
            let s = lock(&SESSIONS);
            match s.get(&session.into_raw()) {
                Some(e) => (e.inst.clone(), e.state.clone()),
                None => return xr::Result::ERROR_HANDLE_INVALID,
            }
        };
        let (Some(state), false) = (state, info.is_null()) else {
            return (inst.end_frame)(session, info);
        };
        let mut st = lock(&state);
        let extra = match catch_unwind(AssertUnwindSafe(|| st.prepare_frame(&*info))) {
            Ok(v) => v,
            Err(p) => {
                log!("Interner Fehler im Frame (abgefangen): {}", panic_text(&*p));
                Vec::new()
            }
        };
        if extra.is_empty() {
            return (inst.end_frame)(session, info);
        }
        let orig = &*info;
        let mut layers: Vec<*const xr::CompositionLayerBaseHeader> =
            Vec::with_capacity(orig.layer_count as usize + extra.len());
        if orig.layer_count > 0 && !orig.layers.is_null() {
            layers.extend_from_slice(std::slice::from_raw_parts(orig.layers, orig.layer_count as usize));
        }
        layers.extend(extra.iter().map(|q| q as *const xr::CompositionLayerQuad as *const xr::CompositionLayerBaseHeader));
        let mut patched = *orig;
        patched.layer_count = layers.len() as u32;
        patched.layers = layers.as_ptr();
        let r = (inst.end_frame)(session, &patched);
        if r.into_raw() < 0 {
            log!("xrEndFrame mit Masken abgelehnt: {r:?} – sende ohne Masken");
            drop(st);
            return (inst.end_frame)(session, info);
        }
        r
    })
}
