//! Zustand pro OpenXR-Sitzung: eigene Swapchains fuer die Masken und die
//! Textanzeige, Referenzraeume, Einstellungen, Bearbeitungsmodus.

use std::ffi::CStr;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant, SystemTime};

use openxr_sys as xr;
use pitwindow_core::config::{Anchor, Config, Mask};
use pitwindow_core::math::{Quat, Vec3};
use pitwindow_core::raster::{self, Image};
use pitwindow_core::text::TextRenderer;
use pitwindow_core::lang::Lang;
use pitwindow_core::paths;
use xr::Handle;

use crate::editor::{self, EditState, Head, Keyboard};
use crate::gfx::{Gfx, ImageHandle};
use crate::log::log;

/// Funktionen der naechsten Schicht (Runtime oder weiterer Layer).
#[derive(Clone, Copy)]
pub struct Fns {
    pub get_system_properties: xr::pfn::GetSystemProperties,
    pub enumerate_swapchain_formats: xr::pfn::EnumerateSwapchainFormats,
    pub create_swapchain: xr::pfn::CreateSwapchain,
    pub destroy_swapchain: xr::pfn::DestroySwapchain,
    pub enumerate_swapchain_images: xr::pfn::EnumerateSwapchainImages,
    pub acquire_swapchain_image: xr::pfn::AcquireSwapchainImage,
    pub wait_swapchain_image: xr::pfn::WaitSwapchainImage,
    pub release_swapchain_image: xr::pfn::ReleaseSwapchainImage,
    pub create_reference_space: xr::pfn::CreateReferenceSpace,
    pub destroy_space: xr::pfn::DestroySpace,
    pub locate_space: xr::pfn::LocateSpace,
}

pub unsafe fn load_fn<T: Copy>(gipa: xr::pfn::GetInstanceProcAddr, instance: xr::Instance, name: &CStr) -> Option<T> {
    unsafe {
        let mut f: Option<xr::pfn::VoidFunction> = None;
        let r = gipa(instance, name.as_ptr(), &mut f);
        if r != xr::Result::SUCCESS {
            return None;
        }
        debug_assert_eq!(size_of::<T>(), size_of::<xr::pfn::VoidFunction>());
        f.map(|f| std::mem::transmute_copy::<xr::pfn::VoidFunction, T>(&f))
    }
}

impl Fns {
    pub unsafe fn load(gipa: xr::pfn::GetInstanceProcAddr, i: xr::Instance) -> Option<Fns> {
        unsafe {
            Some(Fns {
                get_system_properties: load_fn(gipa, i, c"xrGetSystemProperties")?,
                enumerate_swapchain_formats: load_fn(gipa, i, c"xrEnumerateSwapchainFormats")?,
                create_swapchain: load_fn(gipa, i, c"xrCreateSwapchain")?,
                destroy_swapchain: load_fn(gipa, i, c"xrDestroySwapchain")?,
                enumerate_swapchain_images: load_fn(gipa, i, c"xrEnumerateSwapchainImages")?,
                acquire_swapchain_image: load_fn(gipa, i, c"xrAcquireSwapchainImage")?,
                wait_swapchain_image: load_fn(gipa, i, c"xrWaitSwapchainImage")?,
                release_swapchain_image: load_fn(gipa, i, c"xrReleaseSwapchainImage")?,
                create_reference_space: load_fn(gipa, i, c"xrCreateReferenceSpace")?,
                destroy_space: load_fn(gipa, i, c"xrDestroySpace")?,
                locate_space: load_fn(gipa, i, c"xrLocateSpace")?,
            })
        }
    }
}

/// Short message shown in the headset when a game with masks starts.
fn startup_toast(l: Lang, masks: usize) -> String {
    match (l, masks) {
        (Lang::En, 1) => "PitWindow active (1 mask) · Ctrl+Shift+E edit · H help".into(),
        (Lang::En, n) => format!("PitWindow active ({n} masks) · Ctrl+Shift+E edit · H help"),
        (Lang::De, 1) => "PitWindow aktiv (1 Maske) · Strg+Umschalt+E bearbeiten · H Hilfe".into(),
        (Lang::De, n) => format!("PitWindow aktiv ({n} Masken) · Strg+Umschalt+E bearbeiten · H Hilfe"),
    }
}

fn failed(r: xr::Result) -> bool {
    r.into_raw() < 0
}

/// Bevorzugte Formate (DXGI): sRGB vor UNORM, RGBA vor BGRA.
const FORMATS: [(i64, bool, bool); 4] = [
    (29, true, false), // R8G8B8A8_UNORM_SRGB
    (91, true, true),  // B8G8R8A8_UNORM_SRGB
    (28, false, false), // R8G8B8A8_UNORM
    (87, false, true), // B8G8R8A8_UNORM
];

const HUD_W: u32 = 900;
const HUD_H: u32 = 820;
const HUD_FONT_PX: f32 = 30.0;
const HUD_WIDTH_M: f32 = 0.40;
const HUD_DISTANCE_M: f32 = 0.65;
const MAX_ERRORS: u32 = 30;

#[derive(Default)]
struct Slot {
    swapchain: xr::Swapchain,
    images: Vec<ImageHandle>,
    width: u32,
    height: u32,
    content: Option<u64>,
}

pub struct SessionState {
    session: xr::Session,
    fns: Fns,
    gfx: Gfx,
    format: i64,
    srgb: bool,
    bgra: bool,
    max_layers: u32,
    max_tex: u32,
    stage: xr::Space,
    local: xr::Space,
    view: xr::Space,
    exe: String,
    config: Config,
    config_mtime: Option<SystemTime>,
    last_check: Instant,
    profile: Option<usize>,
    masks: Vec<Slot>,
    hud: Slot,
    cross: Slot,
    hud_height: u32,
    text: Option<Option<TextRenderer>>,
    keys: Keyboard,
    edit: EditState,
    dirty_since: Option<Instant>,
    errors: u32,
    disabled: bool,
    first_frame_done: bool,
    frames: u64,
}

// Die COM-Zeiger werden nur unter dem Mutex der Sitzung benutzt.
unsafe impl Send for SessionState {}

fn mtime() -> Option<SystemTime> {
    std::fs::metadata(paths::config_path()).and_then(|m| m.modified()).ok()
}

impl SessionState {
    pub unsafe fn new(
        instance: xr::Instance,
        fns: Fns,
        info: &xr::SessionCreateInfo,
        session: xr::Session,
    ) -> Result<SessionState, String> {
        unsafe {
            // Grafik-Anbindung suchen.
            let mut gfx = None;
            let mut p = info.next as *const xr::BaseInStructure;
            while !p.is_null() {
                match (*p).ty {
                    xr::StructureType::GRAPHICS_BINDING_D3D11_KHR => {
                        let b = &*(p as *const xr::GraphicsBindingD3D11KHR);
                        gfx = Some(Gfx::from_d3d11(b.device).map_err(|e| format!("D3D11: {e}"))?);
                    }
                    xr::StructureType::GRAPHICS_BINDING_D3D12_KHR => {
                        let b = &*(p as *const xr::GraphicsBindingD3D12KHR);
                        gfx = Some(Gfx::from_d3d12(b.device, b.queue).map_err(|e| format!("D3D12: {e}"))?);
                    }
                    _ => {}
                }
                p = (*p).next;
            }
            let gfx = gfx.ok_or("Graphics API not supported (Direct3D 11/12 only)")?;

            // Format waehlen.
            let mut n = 0u32;
            let r = (fns.enumerate_swapchain_formats)(session, 0, &mut n, std::ptr::null_mut());
            if failed(r) {
                return Err(format!("xrEnumerateSwapchainFormats: {r:?}"));
            }
            let mut formats = vec![0i64; n as usize];
            let r = (fns.enumerate_swapchain_formats)(session, n, &mut n, formats.as_mut_ptr());
            if failed(r) {
                return Err(format!("xrEnumerateSwapchainFormats: {r:?}"));
            }
            formats.truncate(n as usize);
            let (format, srgb, bgra) = *FORMATS
                .iter()
                .find(|(f, _, _)| formats.contains(f))
                .ok_or_else(|| format!("no suitable format (offered: {formats:?})"))?;

            // Systemgrenzen.
            let mut props: xr::SystemProperties = std::mem::zeroed();
            props.ty = xr::SystemProperties::TYPE;
            let r = (fns.get_system_properties)(instance, info.system_id, &mut props);
            let (max_layers, max_tex) = if failed(r) {
                (xr::MIN_COMPOSITION_LAYERS_SUPPORTED as u32, 2048)
            } else {
                let g = props.graphics_properties;
                (
                    g.max_layer_count.max(1),
                    g.max_swapchain_image_width.min(g.max_swapchain_image_height).clamp(256, 2048),
                )
            };

            let space = |t: xr::ReferenceSpaceType| {
                let ci = xr::ReferenceSpaceCreateInfo {
                    ty: xr::ReferenceSpaceCreateInfo::TYPE,
                    next: std::ptr::null(),
                    reference_space_type: t,
                    pose_in_reference_space: identity_pose(),
                };
                let mut s = xr::Space::NULL;
                let r = (fns.create_reference_space)(session, &ci, &mut s);
                if failed(r) {
                    log!("Reference space {t:?} not available: {r:?}");
                    xr::Space::NULL
                } else {
                    s
                }
            };
            let stage = space(xr::ReferenceSpaceType::STAGE);
            let local = space(xr::ReferenceSpaceType::LOCAL);
            let view = space(xr::ReferenceSpaceType::VIEW);
            if local == xr::Space::NULL && stage == xr::Space::NULL {
                return Err("neither STAGE nor LOCAL available".into());
            }

            let exe = crate::log::exe_name();
            let config = match Config::load(&paths::config_path()) {
                Ok(c) => c,
                Err(e) => {
                    log!("Settings broken, using defaults: {e}");
                    Config::default()
                }
            };
            let profile = config.profile_index(&exe);
            log!(
                "Session ready: {}, format {format}, max. {max_layers} layers, profile: {}",
                gfx.name(),
                profile.map(|i| config.games[i].name.as_str()).unwrap_or("none")
            );

            Ok(SessionState {
                session,
                fns,
                gfx,
                format,
                srgb,
                bgra,
                max_layers,
                max_tex,
                stage,
                local,
                view,
                exe,
                config,
                config_mtime: mtime(),
                last_check: Instant::now(),
                profile,
                masks: Vec::new(),
                hud: Slot::default(),
                cross: Slot::default(),
                hud_height: 0,
                text: None,
                keys: Keyboard::default(),
                edit: EditState::default(),
                dirty_since: None,
                errors: 0,
                disabled: false,
                first_frame_done: false,
                frames: 0,
            })
        }
    }

    fn anchor_space(&self) -> xr::Space {
        let want = self.profile.map(|i| self.config.games[i].anchor).unwrap_or_default();
        match want {
            Anchor::Stage if self.stage != xr::Space::NULL => self.stage,
            _ if self.local != xr::Space::NULL => self.local,
            _ => self.stage,
        }
    }

    unsafe fn head(&self, time: xr::Time, base: xr::Space) -> Option<Head> {
        if self.view == xr::Space::NULL {
            return None;
        }
        unsafe {
            let mut loc: xr::SpaceLocation = std::mem::zeroed();
            loc.ty = xr::SpaceLocation::TYPE;
            let r = (self.fns.locate_space)(self.view, base, time, &mut loc);
            let need = xr::SpaceLocationFlags::POSITION_VALID | xr::SpaceLocationFlags::ORIENTATION_VALID;
            if failed(r) || !loc.location_flags.contains(need) {
                return None;
            }
            let p = loc.pose.position;
            let o = loc.pose.orientation;
            Some(Head { pos: Vec3::new(p.x, p.y, p.z), rot: Quat { x: o.x, y: o.y, z: o.z, w: o.w }.normalize() })
        }
    }

    fn maybe_reload(&mut self, now: Instant) {
        if now.duration_since(self.last_check) < Duration::from_secs(1) || self.dirty_since.is_some() {
            return;
        }
        self.last_check = now;
        let m = mtime();
        if m.is_none() || m == self.config_mtime {
            return;
        }
        match Config::load(&paths::config_path()) {
            Ok(c) => {
                self.config_mtime = m;
                if c != self.config {
                    self.config = c;
                    self.profile = self.config.profile_index(&self.exe);
                    log!("Settings reloaded");
                }
            }
            Err(e) => {
                // Evtl. gerade halb geschrieben: beim naechsten Mal nochmal.
                log!("Settings not readable: {e}");
            }
        }
    }

    fn save(&mut self) {
        match self.config.save(&paths::config_path()) {
            Ok(()) => {
                self.config_mtime = mtime();
                log!("Settings saved");
            }
            Err(e) => log!("Saving failed: {e}"),
        }
        self.dirty_since = None;
    }

    /// Wird in xrEndFrame aufgerufen. Liefert die zusaetzlichen Ebenen.
    pub unsafe fn prepare_frame(&mut self, info: &xr::FrameEndInfo) -> Vec<xr::CompositionLayerQuad> {
        if self.disabled || info.layer_count == 0 {
            return Vec::new();
        }
        self.frames += 1;
        let now = Instant::now();
        self.maybe_reload(now);

        if !self.first_frame_done {
            self.first_frame_done = true;
            if let Some(pi) = self.profile {
                let g = &self.config.games[pi];
                if self.config.enabled && g.enabled {
                    self.edit.toast(
                        startup_toast(self.config.lang(), g.masks.len()),
                        now,
                        6,
                    );
                }
            }
        }

        let anchor = self.anchor_space();
        let head = unsafe { self.head(info.display_time, anchor) };

        if self.config.hotkeys.enabled {
            let actions = self.keys.poll(now, editor::real_key_down);
            for a in actions {
                if editor::apply(a, &mut self.edit, &mut self.config, &mut self.profile, &self.exe, head.as_ref(), now) {
                    self.dirty_since = Some(now);
                }
            }
        }
        if let Some(t) = self.dirty_since {
            if now.duration_since(t) > Duration::from_millis(1500) || !self.edit.editing {
                self.save();
            }
        }

        let budget = self.max_layers.saturating_sub(info.layer_count) as usize;
        let mut out = Vec::new();
        let anchor = self.anchor_space(); // Profil kann gerade neu angelegt worden sein

        let mut wanted = 0;
        if let Some(pi) = self.profile {
            let g = &self.config.games[pi];
            let show = self.edit.visible && (self.edit.editing || (self.config.enabled && g.enabled));
            if show {
                let masks: Vec<Mask> = g.masks.clone();
                wanted = masks.len();
                let sel = self.edit.selected.min(masks.len().saturating_sub(1));
                let draw = if self.edit.editing { self.edit.draw.clone() } else { None };
                for (i, m) in masks.iter().enumerate() {
                    if out.len() >= budget {
                        break;
                    }
                    let d = draw.as_ref().filter(|_| i == sel);
                    match unsafe { self.mask_layer(i, m, self.edit.editing && i == sel, d, anchor) } {
                        Ok(Some(q)) => out.push(q),
                        Ok(None) => {}
                        Err(e) => self.error(&format!("Mask {}: {e}", i + 1)),
                    }
                }
            }
        }
        // Nicht mehr gebrauchte Swapchains freigeben.
        while self.masks.len() > wanted {
            let mut s = self.masks.pop().unwrap();
            unsafe { self.destroy_slot(&mut s) };
        }

        if self.edit.editing && self.edit.draw.is_some() && out.len() < budget {
            let dist = editor::gaze(&self.edit, &self.config, self.profile, head.as_ref()).map(|(_, t)| t).unwrap_or(0.6);
            match unsafe { self.cross_layer(dist) } {
                Ok(Some(q)) => out.push(q),
                Ok(None) => {}
                Err(e) => self.error(&format!("Crosshair: {e}")),
            }
        }

        if let Some(lines) = editor::hud_lines(&self.edit, &self.config, self.profile, &self.exe, now) {
            if out.len() < budget {
                match unsafe { self.hud_layer(&lines) } {
                    Ok(Some(q)) => out.push(q),
                    Ok(None) => {}
                    Err(e) => self.error(&format!("HUD: {e}")),
                }
            }
        }
        out
    }

    fn error(&mut self, msg: &str) {
        self.errors += 1;
        if self.errors <= 10 {
            log!("Error: {msg}");
        }
        if self.errors >= MAX_ERRORS {
            log!("Too many errors – PitWindow is switched off for this session");
            self.disabled = true;
        }
    }

    unsafe fn mask_layer(
        &mut self,
        i: usize,
        m: &Mask,
        selected: bool,
        draw: Option<&editor::Draw>,
        space: xr::Space,
    ) -> Result<Option<xr::CompositionLayerQuad>, String> {
        if !m.enabled && !selected {
            return Ok(None);
        }
        let ppm = self.config.pixels_per_meter;
        let (size_w, size_h) = match draw {
            Some(d) => (d.canvas[0], d.canvas[1]),
            None => (m.width, m.height),
        };
        // Zeichenflaeche mit etwas geringerer Aufloesung, sie ist gross.
        let sized = Mask { width: size_w, height: size_h, ..Mask::default() };
        let (w, h) = raster::texture_size(&sized, if draw.is_some() { ppm.min(500.0) } else { ppm }, self.max_tex);
        let round = |v: u32| v.div_ceil(32).saturating_mul(32).clamp(32, self.max_tex);
        let (w, h) = (round(w), round(h));
        let color = if m.enabled || draw.is_some() { self.config.key_color } else { [110, 110, 110] };
        let outline = selected.then(|| ([255u8, 210, 0], (w.max(h) / 90).max(3)));

        let mut hasher = std::hash::DefaultHasher::new();
        (m.shape, m.width.to_bits(), m.height.to_bits(), m.ring_thickness.to_bits(), m.corner_radius.to_bits()).hash(&mut hasher);
        (m.smooth, m.points.iter().map(|p| (p[0].to_bits(), p[1].to_bits())).collect::<Vec<_>>()).hash(&mut hasher);
        (color, outline, w, h).hash(&mut hasher);
        if let Some(d) = draw {
            (d.canvas.map(f32::to_bits), d.points.iter().map(|p| (p[0].to_bits(), p[1].to_bits())).collect::<Vec<_>>())
                .hash(&mut hasher);
        }
        let content = hasher.finish();

        while self.masks.len() <= i {
            self.masks.push(Slot::default());
        }
        let mut slot = std::mem::take(&mut self.masks[i]);
        let result = unsafe { self.ensure_slot(&mut slot, w, h) }.and_then(|()| {
            if slot.content != Some(content) {
                let img = match draw {
                    Some(d) => raster::rasterize_draw_canvas(d.canvas, &d.points, m.smooth, color, w, h),
                    None => raster::rasterize_mask(m, color, w, h, outline),
                };
                unsafe { self.upload(&mut slot, img) }?;
                slot.content = Some(content);
            }
            Ok(())
        });
        let q = quad(
            space,
            &slot,
            w,
            h,
            pose(Quat::from_euler_deg(m.rotation), Vec3::from_array(m.position)),
            size_w,
            size_h,
        );
        self.masks[i] = slot;
        result.map(|()| Some(q))
    }

    /// Fadenkreuz in Blickrichtung, in der Entfernung der Zeichenflaeche.
    unsafe fn cross_layer(&mut self, distance: f32) -> Result<Option<xr::CompositionLayerQuad>, String> {
        if self.view == xr::Space::NULL {
            return Ok(None);
        }
        const SIZE: u32 = 64;
        let mut slot = std::mem::take(&mut self.cross);
        let result = unsafe { self.ensure_slot(&mut slot, SIZE, SIZE) }.and_then(|()| {
            if slot.content.is_none() {
                unsafe { self.upload(&mut slot, raster::crosshair(SIZE)) }?;
                slot.content = Some(1);
            }
            Ok(())
        });
        // Gleiche Winkelgroesse in jeder Entfernung (etwa 3,5 Grad).
        let size = 0.06 * distance;
        let q = quad(self.view, &slot, SIZE, SIZE, pose(Quat::IDENTITY, Vec3::new(0.0, 0.0, -distance)), size, size);
        self.cross = slot;
        result.map(|()| Some(q))
    }

    unsafe fn hud_layer(&mut self, lines: &[pitwindow_core::text::Line]) -> Result<Option<xr::CompositionLayerQuad>, String> {
        if self.view == xr::Space::NULL {
            return Ok(None);
        }
        let text = self.text.take().unwrap_or_else(|| {
            let r = TextRenderer::from_system();
            if r.is_none() {
                log!("No system font found – no text display");
            }
            r
        });
        let result = match text.as_ref() {
            Some(renderer) => unsafe { self.hud_layer_with(renderer, lines) },
            None => Ok(None),
        };
        self.text = Some(text);
        result
    }

    unsafe fn hud_layer_with(
        &mut self,
        renderer: &TextRenderer,
        lines: &[pitwindow_core::text::Line],
    ) -> Result<Option<xr::CompositionLayerQuad>, String> {
        let mut hasher = std::hash::DefaultHasher::new();
        for l in lines {
            (&l.text, l.color, l.scale.to_bits()).hash(&mut hasher);
        }
        let content = hasher.finish();
        let mut slot = std::mem::take(&mut self.hud);
        let result = unsafe { self.ensure_slot(&mut slot, HUD_W, HUD_H) }.and_then(|()| {
            if slot.content != Some(content) {
                let panel = renderer.render_panel(lines, HUD_W, HUD_FONT_PX);
                let used = panel.height.min(HUD_H);
                let mut canvas = Image::new(HUD_W, HUD_H);
                let bytes = (HUD_W * used * 4) as usize;
                canvas.rgba[..bytes].copy_from_slice(&panel.rgba[..bytes]);
                unsafe { self.upload(&mut slot, canvas) }?;
                slot.content = Some(content);
                self.hud_height = used;
            }
            Ok(())
        });
        let used = self.hud_height.max(1);
        let m_per_px = HUD_WIDTH_M / HUD_W as f32;
        let height_m = used as f32 * m_per_px;
        // Oberhalb der Blickmitte, damit der Bereich unten (Lenkrad) frei bleibt.
        let pos = Vec3::new(0.0, 0.03 + height_m * 0.5, -HUD_DISTANCE_M);
        let q = quad(self.view, &slot, HUD_W, used, pose(Quat::IDENTITY, pos), HUD_WIDTH_M, height_m);
        self.hud = slot;
        result.map(|()| Some(q))
    }

    unsafe fn ensure_slot(&mut self, slot: &mut Slot, w: u32, h: u32) -> Result<(), String> {
        if slot.swapchain != xr::Swapchain::NULL && slot.width == w && slot.height == h {
            return Ok(());
        }
        unsafe {
            self.destroy_slot(slot);
            let ci = xr::SwapchainCreateInfo {
                ty: xr::SwapchainCreateInfo::TYPE,
                next: std::ptr::null(),
                create_flags: xr::SwapchainCreateFlags::EMPTY,
                usage_flags: xr::SwapchainUsageFlags::COLOR_ATTACHMENT
                    | xr::SwapchainUsageFlags::TRANSFER_DST
                    | xr::SwapchainUsageFlags::SAMPLED,
                format: self.format,
                sample_count: 1,
                width: w,
                height: h,
                face_count: 1,
                array_size: 1,
                mip_count: 1,
            };
            let mut sc = xr::Swapchain::NULL;
            let r = (self.fns.create_swapchain)(self.session, &ci, &mut sc);
            if failed(r) {
                return Err(format!("xrCreateSwapchain {w}x{h}: {r:?}"));
            }
            let images = match self.gfx.enumerate_images(self.fns.enumerate_swapchain_images, sc) {
                Ok(i) if !i.is_empty() => i,
                Ok(_) => {
                    (self.fns.destroy_swapchain)(sc);
                    return Err("swapchain without images".into());
                }
                Err(r) => {
                    (self.fns.destroy_swapchain)(sc);
                    return Err(format!("xrEnumerateSwapchainImages: {r:?}"));
                }
            };
            *slot = Slot { swapchain: sc, images, width: w, height: h, content: None };
        }
        Ok(())
    }

    unsafe fn destroy_slot(&mut self, slot: &mut Slot) {
        if slot.swapchain != xr::Swapchain::NULL {
            unsafe { (self.fns.destroy_swapchain)(slot.swapchain) };
        }
        *slot = Slot::default();
    }

    unsafe fn upload(&mut self, slot: &mut Slot, mut img: Image) -> Result<(), String> {
        if !self.srgb {
            img.srgb_to_linear_in_place();
        }
        if self.bgra {
            img.swap_red_blue();
        }
        unsafe {
            let acq = xr::SwapchainImageAcquireInfo { ty: xr::SwapchainImageAcquireInfo::TYPE, next: std::ptr::null() };
            let mut index = 0u32;
            let r = (self.fns.acquire_swapchain_image)(slot.swapchain, &acq, &mut index);
            if failed(r) {
                return Err(format!("xrAcquireSwapchainImage: {r:?}"));
            }
            let wait = xr::SwapchainImageWaitInfo {
                ty: xr::SwapchainImageWaitInfo::TYPE,
                next: std::ptr::null(),
                timeout: xr::Duration::from_nanos(500_000_000),
            };
            let mut ok = false;
            for _ in 0..4 {
                let r = (self.fns.wait_swapchain_image)(slot.swapchain, &wait);
                if failed(r) {
                    return Err(format!("xrWaitSwapchainImage: {r:?}"));
                }
                if r == xr::Result::SUCCESS {
                    ok = true;
                    break;
                }
            }
            if !ok {
                return Err("xrWaitSwapchainImage: timeout".into());
            }
            let target = *slot.images.get(index as usize).ok_or("invalid image index")?;
            let up = self.gfx.upload(target, &img).map_err(|e| format!("upload: {e}"));
            let rel = xr::SwapchainImageReleaseInfo { ty: xr::SwapchainImageReleaseInfo::TYPE, next: std::ptr::null() };
            let r = (self.fns.release_swapchain_image)(slot.swapchain, &rel);
            up?;
            if failed(r) {
                return Err(format!("xrReleaseSwapchainImage: {r:?}"));
            }
        }
        Ok(())
    }

    /// Vor xrDestroySession: eigene Objekte freigeben, ungespeicherte Aenderungen sichern.
    pub unsafe fn shutdown(&mut self, destroy_handles: bool) {
        if self.dirty_since.is_some() {
            self.save();
        }
        if destroy_handles {
            unsafe {
                let mut slots = std::mem::take(&mut self.masks);
                for s in &mut slots {
                    self.destroy_slot(s);
                }
                let mut hud = std::mem::take(&mut self.hud);
                self.destroy_slot(&mut hud);
                let mut cross = std::mem::take(&mut self.cross);
                self.destroy_slot(&mut cross);
                for s in [self.stage, self.local, self.view] {
                    if s != xr::Space::NULL {
                        (self.fns.destroy_space)(s);
                    }
                }
            }
        }
        self.stage = xr::Space::NULL;
        self.local = xr::Space::NULL;
        self.view = xr::Space::NULL;
        log!("Session ended after {} frames", self.frames);
    }

}

fn identity_pose() -> xr::Posef {
    xr::Posef {
        orientation: xr::Quaternionf { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
        position: xr::Vector3f { x: 0.0, y: 0.0, z: 0.0 },
    }
}

fn pose(q: Quat, p: Vec3) -> xr::Posef {
    xr::Posef {
        orientation: xr::Quaternionf { x: q.x, y: q.y, z: q.z, w: q.w },
        position: xr::Vector3f { x: p.x, y: p.y, z: p.z },
    }
}

fn quad(space: xr::Space, slot: &Slot, w: u32, h: u32, pose: xr::Posef, width_m: f32, height_m: f32) -> xr::CompositionLayerQuad {
    xr::CompositionLayerQuad {
        ty: xr::CompositionLayerQuad::TYPE,
        next: std::ptr::null(),
        layer_flags: xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA,
        space,
        eye_visibility: xr::EyeVisibility::BOTH,
        sub_image: xr::SwapchainSubImage {
            swapchain: slot.swapchain,
            image_rect: xr::Rect2Di {
                offset: xr::Offset2Di { x: 0, y: 0 },
                extent: xr::Extent2Di { width: w as i32, height: h as i32 },
            },
            image_array_index: 0,
        },
        pose,
        size: xr::Extent2Df { width: width_m, height: height_m },
    }
}
