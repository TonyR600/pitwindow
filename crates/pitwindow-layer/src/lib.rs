//! PitWindow – impliziter OpenXR-API-Layer.
//!
//! Haengt an jedes Bild, das ein Spiel an die VR-Runtime schickt, flache
//! Ebenen (Quads) in der Key-Farbe an. Virtual Desktop ersetzt diese Farbe
//! durch das Kamerabild der Quest – so wird an den Stellen, an denen die
//! Masken sitzen (z. B. Lenkrad, Haende, Button-Box), die echte Umgebung sichtbar.

#![allow(clippy::missing_safety_doc)]

mod editor;
mod gfx;
mod hooks;
mod log;
mod session;

use openxr_sys as xr;
use std::ffi::c_char;

/// Einstiegspunkt fuer den OpenXR-Loader (im Layer-Manifest eingetragen).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn xrNegotiateLoaderApiLayerInterface(
    loader_info: *const xr::NegotiateLoaderInfo,
    layer_name: *const c_char,
    request: *mut xr::NegotiateApiLayerRequest,
) -> xr::Result {
    match std::panic::catch_unwind(|| unsafe { hooks::negotiate(loader_info, layer_name, request) }) {
        Ok(r) => r,
        Err(_) => xr::Result::ERROR_INITIALIZATION_FAILED,
    }
}
