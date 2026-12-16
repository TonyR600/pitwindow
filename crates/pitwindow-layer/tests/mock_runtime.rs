//! Ende-zu-Ende-Test des Layers gegen eine simulierte OpenXR-Runtime.
//!
//! Die Simulation legt echte Texturen auf WARP-Geraeten (Software-D3D11/12) an,
//! nimmt die an xrEndFrame uebergebenen Ebenen entgegen und liest die Pixel der
//! Masken-Texturen zurueck.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::mem::{ManuallyDrop, transmute_copy};

use openxr_sys as xr;
use xr::Handle;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::Interface;

const LAYER_NAME: &str = "XR_APILAYER_PITWINDOW_passthrough_masks";

// ---------------------------------------------------------------- Simulation

enum Device {
    D3D11(ID3D11Device),
    D3D12(ID3D12Device, ID3D12CommandQueue),
}

enum Tex {
    D3D11(ID3D11Texture2D),
    D3D12(ID3D12Resource),
}

impl Tex {
    fn raw(&self) -> *mut c_void {
        match self {
            Tex::D3D11(t) => t.as_raw(),
            Tex::D3D12(t) => t.as_raw(),
        }
    }
}

struct MockSwapchain {
    session: u64,
    width: u32,
    height: u32,
    format: i64,
    textures: Vec<Tex>,
    next: u32,
    acquired: Vec<u32>,
    last_released: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
struct Recorded {
    ty: xr::StructureType,
    quad: Option<xr::CompositionLayerQuad>,
}

#[derive(Default)]
struct Mock {
    next_handle: u64,
    sessions: HashMap<u64, Device>,
    formats: HashMap<u64, Vec<i64>>,
    swapchains: HashMap<u64, MockSwapchain>,
    spaces: HashMap<u64, xr::ReferenceSpaceType>,
    frames: Vec<Vec<Recorded>>,
    created_swapchains: u32,
    destroyed_swapchains: u32,
    destroyed_spaces: u32,
    session_formats: Vec<i64>,
}

thread_local! {
    static MOCK: RefCell<Mock> = RefCell::new(Mock { next_handle: 1000, ..Default::default() });
}

fn with<R>(f: impl FnOnce(&mut Mock) -> R) -> R {
    MOCK.with(|m| f(&mut m.borrow_mut()))
}

fn handle() -> u64 {
    with(|m| {
        m.next_handle += 1;
        m.next_handle
    })
}

unsafe extern "system" fn mock_create_instance(
    _info: *const xr::InstanceCreateInfo,
    layer_info: *const xr::ApiLayerCreateInfo,
    instance: *mut xr::Instance,
) -> xr::Result {
    unsafe {
        // Der Layer muss den Kettenzeiger weitergeschoben haben.
        assert!((*layer_info).next_info.is_null());
        *instance = xr::Instance::from_raw(1);
    }
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_destroy_instance(_i: xr::Instance) -> xr::Result {
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_create_session(
    _i: xr::Instance,
    info: *const xr::SessionCreateInfo,
    session: *mut xr::Session,
) -> xr::Result {
    unsafe {
        let b = (*info).next as *const xr::BaseInStructure;
        let dev = match (*b).ty {
            xr::StructureType::GRAPHICS_BINDING_D3D11_KHR => {
                let b = &*(b as *const xr::GraphicsBindingD3D11KHR);
                Device::D3D11(ID3D11Device::from_raw_borrowed(&b.device).unwrap().clone())
            }
            xr::StructureType::GRAPHICS_BINDING_D3D12_KHR => {
                let b = &*(b as *const xr::GraphicsBindingD3D12KHR);
                Device::D3D12(
                    ID3D12Device::from_raw_borrowed(&b.device).unwrap().clone(),
                    ID3D12CommandQueue::from_raw_borrowed(&b.queue).unwrap().clone(),
                )
            }
            _ => return xr::Result::ERROR_GRAPHICS_DEVICE_INVALID,
        };
        let h = handle();
        with(|m| {
            m.sessions.insert(h, dev);
            let f = m.session_formats.clone();
            m.formats.insert(h, f);
        });
        *session = xr::Session::from_raw(h);
    }
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_destroy_session(s: xr::Session) -> xr::Result {
    with(|m| m.sessions.remove(&s.into_raw()));
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_get_system_properties(
    _i: xr::Instance,
    _s: xr::SystemId,
    p: *mut xr::SystemProperties,
) -> xr::Result {
    unsafe {
        (*p).graphics_properties.max_layer_count = 16;
        (*p).graphics_properties.max_swapchain_image_width = 4096;
        (*p).graphics_properties.max_swapchain_image_height = 4096;
    }
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_enumerate_formats(s: xr::Session, cap: u32, n: *mut u32, out: *mut i64) -> xr::Result {
    let f = with(|m| m.formats[&s.into_raw()].clone());
    unsafe {
        *n = f.len() as u32;
        if cap > 0 {
            for (i, v) in f.iter().enumerate().take(cap as usize) {
                *out.add(i) = *v;
            }
        }
    }
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_create_swapchain(
    s: xr::Session,
    ci: *const xr::SwapchainCreateInfo,
    out: *mut xr::Swapchain,
) -> xr::Result {
    unsafe {
        let ci = &*ci;
        assert!(ci.usage_flags.contains(xr::SwapchainUsageFlags::COLOR_ATTACHMENT));
        let fmt = DXGI_FORMAT(ci.format as i32);
        let textures: Vec<Tex> = with(|m| {
            let dev = &m.sessions[&s.into_raw()];
            (0..3)
                .map(|_| match dev {
                    Device::D3D11(d) => {
                        let desc = D3D11_TEXTURE2D_DESC {
                            Width: ci.width,
                            Height: ci.height,
                            MipLevels: 1,
                            ArraySize: 1,
                            Format: fmt,
                            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                            Usage: D3D11_USAGE_DEFAULT,
                            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                            CPUAccessFlags: 0,
                            MiscFlags: 0,
                        };
                        let mut t = None;
                        d.CreateTexture2D(&desc, None, Some(&mut t)).unwrap();
                        Tex::D3D11(t.unwrap())
                    }
                    Device::D3D12(d, _) => {
                        let desc = D3D12_RESOURCE_DESC {
                            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                            Alignment: 0,
                            Width: ci.width as u64,
                            Height: ci.height,
                            DepthOrArraySize: 1,
                            MipLevels: 1,
                            Format: fmt,
                            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
                        };
                        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
                        let mut r: Option<ID3D12Resource> = None;
                        d.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_RENDER_TARGET, None, &mut r)
                            .unwrap();
                        Tex::D3D12(r.unwrap())
                    }
                })
                .collect()
        });
        let h = handle();
        with(|m| {
            m.created_swapchains += 1;
            m.swapchains.insert(
                h,
                MockSwapchain {
                    session: s.into_raw(),
                    width: ci.width,
                    height: ci.height,
                    format: ci.format,
                    textures,
                    next: 0,
                    acquired: Vec::new(),
                    last_released: None,
                },
            );
        });
        *out = xr::Swapchain::from_raw(h);
    }
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_destroy_swapchain(sc: xr::Swapchain) -> xr::Result {
    with(|m| {
        m.swapchains.remove(&sc.into_raw()).expect("unbekannte Swapchain");
        m.destroyed_swapchains += 1;
    });
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_enumerate_images(
    sc: xr::Swapchain,
    cap: u32,
    n: *mut u32,
    out: *mut xr::SwapchainImageBaseHeader,
) -> xr::Result {
    let (raws, d3d12) = with(|m| {
        let s = &m.swapchains[&sc.into_raw()];
        let d3d12 = matches!(m.sessions[&s.session], Device::D3D12(..));
        (s.textures.iter().map(|t| t.raw()).collect::<Vec<_>>(), d3d12)
    });
    unsafe {
        *n = raws.len() as u32;
        if cap == 0 {
            return xr::Result::SUCCESS;
        }
        for (i, raw) in raws.iter().enumerate().take(cap as usize) {
            if d3d12 {
                let p = out as *mut xr::SwapchainImageD3D12KHR;
                assert_eq!((*p.add(i)).ty, xr::StructureType::SWAPCHAIN_IMAGE_D3D12_KHR);
                (*p.add(i)).texture = *raw;
            } else {
                let p = out as *mut xr::SwapchainImageD3D11KHR;
                assert_eq!((*p.add(i)).ty, xr::StructureType::SWAPCHAIN_IMAGE_D3D11_KHR);
                (*p.add(i)).texture = *raw;
            }
        }
    }
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_acquire(sc: xr::Swapchain, _i: *const xr::SwapchainImageAcquireInfo, idx: *mut u32) -> xr::Result {
    let i = with(|m| {
        let s = m.swapchains.get_mut(&sc.into_raw()).unwrap();
        let i = s.next % s.textures.len() as u32;
        s.next += 1;
        s.acquired.push(i);
        i
    });
    unsafe { *idx = i };
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_wait(_sc: xr::Swapchain, _i: *const xr::SwapchainImageWaitInfo) -> xr::Result {
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_release(sc: xr::Swapchain, _i: *const xr::SwapchainImageReleaseInfo) -> xr::Result {
    with(|m| {
        let s = m.swapchains.get_mut(&sc.into_raw()).unwrap();
        assert!(!s.acquired.is_empty(), "Release ohne Acquire");
        let i = s.acquired.remove(0);
        s.last_released = Some(i);
    });
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_create_space(
    _s: xr::Session,
    ci: *const xr::ReferenceSpaceCreateInfo,
    out: *mut xr::Space,
) -> xr::Result {
    let h = handle();
    unsafe {
        with(|m| m.spaces.insert(h, (*ci).reference_space_type));
        *out = xr::Space::from_raw(h);
    }
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_destroy_space(s: xr::Space) -> xr::Result {
    with(|m| {
        m.spaces.remove(&s.into_raw()).expect("unbekannter Raum");
        m.destroyed_spaces += 1;
    });
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_locate(_s: xr::Space, _b: xr::Space, _t: xr::Time, loc: *mut xr::SpaceLocation) -> xr::Result {
    unsafe {
        (*loc).location_flags = xr::SpaceLocationFlags::POSITION_VALID | xr::SpaceLocationFlags::ORIENTATION_VALID;
        (*loc).pose = xr::Posef {
            orientation: xr::Quaternionf { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
            position: xr::Vector3f { x: 0.0, y: 1.2, z: 0.0 },
        };
    }
    xr::Result::SUCCESS
}

unsafe extern "system" fn mock_end_frame(_s: xr::Session, info: *const xr::FrameEndInfo) -> xr::Result {
    unsafe {
        let info = &*info;
        let mut rec = Vec::new();
        for i in 0..info.layer_count as usize {
            let p = *info.layers.add(i);
            let ty = (*p).ty;
            let quad = (ty == xr::StructureType::COMPOSITION_LAYER_QUAD).then(|| *(p as *const xr::CompositionLayerQuad));
            if let Some(q) = quad {
                // Jede gemeldete Swapchain muss schon ein freigegebenes Bild haben.
                let ok = with(|m| m.swapchains.get(&q.sub_image.swapchain.into_raw()).and_then(|s| s.last_released).is_some());
                assert!(ok, "Quad zeigt auf Swapchain ohne freigegebenes Bild");
            }
            rec.push(Recorded { ty, quad });
        }
        with(|m| m.frames.push(rec));
    }
    xr::Result::SUCCESS
}

unsafe fn void<T: Copy>(f: T) -> Option<xr::pfn::VoidFunction> {
    unsafe { Some(transmute_copy::<T, xr::pfn::VoidFunction>(&f)) }
}

unsafe extern "system" fn mock_gipa(_i: xr::Instance, name: *const c_char, out: *mut Option<xr::pfn::VoidFunction>) -> xr::Result {
    unsafe {
        let n = CStr::from_ptr(name).to_str().unwrap();
        let f = match n {
            "xrDestroyInstance" => void::<xr::pfn::DestroyInstance>(mock_destroy_instance),
            "xrCreateSession" => void::<xr::pfn::CreateSession>(mock_create_session),
            "xrDestroySession" => void::<xr::pfn::DestroySession>(mock_destroy_session),
            "xrEndFrame" => void::<xr::pfn::EndFrame>(mock_end_frame),
            "xrGetSystemProperties" => void::<xr::pfn::GetSystemProperties>(mock_get_system_properties),
            "xrEnumerateSwapchainFormats" => void::<xr::pfn::EnumerateSwapchainFormats>(mock_enumerate_formats),
            "xrCreateSwapchain" => void::<xr::pfn::CreateSwapchain>(mock_create_swapchain),
            "xrDestroySwapchain" => void::<xr::pfn::DestroySwapchain>(mock_destroy_swapchain),
            "xrEnumerateSwapchainImages" => void::<xr::pfn::EnumerateSwapchainImages>(mock_enumerate_images),
            "xrAcquireSwapchainImage" => void::<xr::pfn::AcquireSwapchainImage>(mock_acquire),
            "xrWaitSwapchainImage" => void::<xr::pfn::WaitSwapchainImage>(mock_wait),
            "xrReleaseSwapchainImage" => void::<xr::pfn::ReleaseSwapchainImage>(mock_release),
            "xrCreateReferenceSpace" => void::<xr::pfn::CreateReferenceSpace>(mock_create_space),
            "xrDestroySpace" => void::<xr::pfn::DestroySpace>(mock_destroy_space),
            "xrLocateSpace" => void::<xr::pfn::LocateSpace>(mock_locate),
            _ => None,
        };
        *out = f;
        if f.is_some() { xr::Result::SUCCESS } else { xr::Result::ERROR_FUNCTION_UNSUPPORTED }
    }
}

// ------------------------------------------------------------------ Auslesen

/// Liest die zuletzt freigegebene Textur einer Swapchain als (Breite, Hoehe, Zeilen-Bytes).
fn read_back(sc: xr::Swapchain) -> (u32, u32, i64, Vec<u8>) {
    with(|m| {
        let s = &m.swapchains[&sc.into_raw()];
        let tex = &s.textures[s.last_released.unwrap() as usize];
        let dev = &m.sessions[&s.session];
        let (w, h) = (s.width, s.height);
        let mut out = vec![0u8; (w * h * 4) as usize];
        unsafe {
            match (dev, tex) {
                (Device::D3D11(d), Tex::D3D11(t)) => {
                    let mut desc = D3D11_TEXTURE2D_DESC::default();
                    t.GetDesc(&mut desc);
                    desc.Usage = D3D11_USAGE_STAGING;
                    desc.BindFlags = 0;
                    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
                    let mut st = None;
                    d.CreateTexture2D(&desc, None, Some(&mut st)).unwrap();
                    let st = st.unwrap();
                    let ctx = d.GetImmediateContext().unwrap();
                    ctx.CopyResource(&st, t);
                    let mut map = D3D11_MAPPED_SUBRESOURCE::default();
                    ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut map)).unwrap();
                    for y in 0..h as usize {
                        let src = (map.pData as *const u8).add(y * map.RowPitch as usize);
                        std::ptr::copy_nonoverlapping(src, out.as_mut_ptr().add(y * w as usize * 4), w as usize * 4);
                    }
                    ctx.Unmap(&st, 0);
                }
                (Device::D3D12(d, q), Tex::D3D12(t)) => {
                    let desc = t.GetDesc();
                    let mut fp = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
                    let mut total = 0u64;
                    d.GetCopyableFootprints(&desc, 0, 1, 0, Some(&mut fp), None, None, Some(&mut total));
                    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
                    let bdesc = D3D12_RESOURCE_DESC {
                        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                        Width: total,
                        Height: 1,
                        DepthOrArraySize: 1,
                        MipLevels: 1,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                        ..Default::default()
                    };
                    let mut buf: Option<ID3D12Resource> = None;
                    d.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &bdesc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut buf)
                        .unwrap();
                    let buf = buf.unwrap();
                    let alloc: ID3D12CommandAllocator = d.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
                    let list: ID3D12GraphicsCommandList =
                        d.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &alloc, None::<&ID3D12PipelineState>).unwrap();
                    let barrier = |b: D3D12_RESOURCE_STATES, a: D3D12_RESOURCE_STATES| D3D12_RESOURCE_BARRIER {
                        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
                        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                        Anonymous: D3D12_RESOURCE_BARRIER_0 {
                            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                                pResource: transmute_copy(t),
                                Subresource: 0,
                                StateBefore: b,
                                StateAfter: a,
                            }),
                        },
                    };
                    list.ResourceBarrier(&[barrier(D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
                    let dst = D3D12_TEXTURE_COPY_LOCATION {
                        pResource: transmute_copy(&buf),
                        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: fp },
                    };
                    let src = D3D12_TEXTURE_COPY_LOCATION {
                        pResource: transmute_copy(t),
                        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                    };
                    list.CopyTextureRegion(&dst, 0, 0, 0, &src, None);
                    list.ResourceBarrier(&[barrier(D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
                    list.Close().unwrap();
                    q.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
                    let fence: ID3D12Fence = d.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
                    q.Signal(&fence, 1).unwrap();
                    let ev = CreateEventW(None, false, false, None).unwrap();
                    fence.SetEventOnCompletion(1, ev).unwrap();
                    WaitForSingleObject(ev, 10_000);
                    let mut p: *mut c_void = std::ptr::null_mut();
                    buf.Map(0, None, Some(&mut p)).unwrap();
                    for y in 0..h as usize {
                        let src = (p as *const u8).add(fp.Offset as usize + y * fp.Footprint.RowPitch as usize);
                        std::ptr::copy_nonoverlapping(src, out.as_mut_ptr().add(y * w as usize * 4), w as usize * 4);
                    }
                    buf.Unmap(0, None);
                }
                _ => unreachable!(),
            }
        }
        (w, h, s.format, out)
    })
}

fn px(data: &(u32, u32, i64, Vec<u8>), x: u32, y: u32) -> [u8; 4] {
    let i = ((y * data.0 + x) * 4) as usize;
    [data.3[i], data.3[i + 1], data.3[i + 2], data.3[i + 3]]
}

// --------------------------------------------------------------------- Test

struct Api {
    end_frame: xr::pfn::EndFrame,
    create_session: xr::pfn::CreateSession,
    destroy_session: xr::pfn::DestroySession,
    destroy_instance: xr::pfn::DestroyInstance,
    instance: xr::Instance,
}

unsafe fn get<T: Copy>(gipa: xr::pfn::GetInstanceProcAddr, i: xr::Instance, name: &CStr) -> T {
    unsafe {
        let mut f = None;
        assert_eq!(gipa(i, name.as_ptr(), &mut f), xr::Result::SUCCESS, "{name:?}");
        transmute_copy::<xr::pfn::VoidFunction, T>(&f.unwrap())
    }
}

unsafe fn load_layer() -> Api {
    unsafe {
        let loader = xr::NegotiateLoaderInfo {
            struct_type: xr::NegotiateLoaderInfo::TYPE,
            struct_version: xr::NegotiateLoaderInfo::VERSION,
            struct_size: size_of::<xr::NegotiateLoaderInfo>(),
            min_interface_version: 1,
            max_interface_version: 1,
            min_api_version: xr::Version::new(1, 0, 0),
            max_api_version: xr::Version::new(1, 1, 0),
        };
        let mut req = xr::NegotiateApiLayerRequest {
            struct_type: xr::NegotiateApiLayerRequest::TYPE,
            struct_version: xr::NegotiateApiLayerRequest::VERSION,
            struct_size: size_of::<xr::NegotiateApiLayerRequest>(),
            layer_interface_version: 0,
            layer_api_version: xr::Version::new(0, 0, 0),
            get_instance_proc_addr: None,
            create_api_layer_instance: None,
        };
        let name = std::ffi::CString::new(LAYER_NAME).unwrap();
        let r = pitwindow_layer::xrNegotiateLoaderApiLayerInterface(&loader, name.as_ptr(), &mut req);
        assert_eq!(r, xr::Result::SUCCESS);
        assert_eq!(req.layer_interface_version, 1);
        assert_eq!(req.layer_api_version, xr::Version::new(1, 1, 0));
        let gipa = req.get_instance_proc_addr.unwrap();
        let create = req.create_api_layer_instance.unwrap();

        let mut next: xr::ApiLayerNextInfo = std::mem::zeroed();
        next.struct_type = xr::ApiLayerNextInfo::TYPE;
        next.struct_version = xr::ApiLayerNextInfo::VERSION;
        next.struct_size = size_of::<xr::ApiLayerNextInfo>();
        for (i, b) in LAYER_NAME.bytes().enumerate() {
            next.layer_name[i] = b as c_char;
        }
        next.next_get_instance_proc_addr = Some(mock_gipa);
        next.next_create_api_layer_instance = Some(mock_create_instance);
        next.next = std::ptr::null_mut();
        let mut li: xr::ApiLayerCreateInfo = std::mem::zeroed();
        li.struct_type = xr::ApiLayerCreateInfo::TYPE;
        li.struct_version = xr::ApiLayerCreateInfo::VERSION;
        li.struct_size = size_of::<xr::ApiLayerCreateInfo>();
        li.next_info = &mut next;
        let mut ici: xr::InstanceCreateInfo = std::mem::zeroed();
        ici.ty = xr::InstanceCreateInfo::TYPE;
        let mut inst = xr::Instance::NULL;
        assert_eq!(create(&ici, &li, &mut inst), xr::Result::SUCCESS);
        assert_eq!(inst.into_raw(), 1);

        // Nicht abgefangene Funktionen kommen direkt von der Runtime.
        let mut f = None;
        gipa(inst, c"xrLocateSpace".as_ptr(), &mut f);
        assert_eq!(f.map(|f| f as usize), void::<xr::pfn::LocateSpace>(mock_locate).map(|f| f as usize));
        // Abgefangene nicht.
        gipa(inst, c"xrEndFrame".as_ptr(), &mut f);
        assert_ne!(f.map(|f| f as usize), void::<xr::pfn::EndFrame>(mock_end_frame).map(|f| f as usize));

        Api {
            end_frame: get(gipa, inst, c"xrEndFrame"),
            create_session: get(gipa, inst, c"xrCreateSession"),
            destroy_session: get(gipa, inst, c"xrDestroySession"),
            destroy_instance: get(gipa, inst, c"xrDestroyInstance"),
            instance: inst,
        }
    }
}

fn write_config(dir: &std::path::Path, key: [u8; 3]) {
    let text = format!(
        r#"
enabled = true
key_color = [{}, {}, {}]
pixels_per_meter = 400.0

[[games]]
name = "Testspiel"
exe = "TestGame.exe"
anchor = "stage"

[[games.masks]]
name = "Lenkrad"
shape = "ellipse"
width = 0.4
height = 0.4
position = [0.0, 1.0, -0.5]
rotation = [0.0, 0.0, 0.0]

[[games.masks]]
name = "Aus"
enabled = false
shape = "rectangle"
"#,
        key[0], key[1], key[2]
    );
    std::fs::write(dir.join("config.toml"), text).unwrap();
}

unsafe fn end_frame(api: &Api, s: xr::Session, app_layers: u32) -> Vec<Recorded> {
    unsafe {
        let dummy = xr::CompositionLayerBaseHeader {
            ty: xr::StructureType::COMPOSITION_LAYER_PROJECTION,
            next: std::ptr::null(),
            layer_flags: xr::CompositionLayerFlags::EMPTY,
            space: xr::Space::from_raw(1),
        };
        let ptrs: Vec<*const xr::CompositionLayerBaseHeader> = (0..app_layers).map(|_| &dummy as *const _).collect();
        let info = xr::FrameEndInfo {
            ty: xr::FrameEndInfo::TYPE,
            next: std::ptr::null(),
            display_time: xr::Time::from_nanos(1),
            environment_blend_mode: xr::EnvironmentBlendMode::OPAQUE,
            layer_count: app_layers,
            layers: ptrs.as_ptr(),
        };
        assert_eq!((api.end_frame)(s, &info), xr::Result::SUCCESS);
        with(|m| m.frames.pop().unwrap())
    }
}

unsafe fn run_session(api: &Api, home: &std::path::Path, d3d12: bool) {
    unsafe {
        write_config(home, [255, 0, 255]);
        let d11;
        let d12;
        let q12;
        let b11;
        let b12;
        let next: *const c_void = if d3d12 {
            let factory: IDXGIFactory4 = CreateDXGIFactory1().unwrap();
            let adapter: IDXGIAdapter = factory.EnumWarpAdapter().unwrap();
            let mut dev: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut dev).unwrap();
            d12 = dev.unwrap();
            q12 = d12
                .CreateCommandQueue::<ID3D12CommandQueue>(&D3D12_COMMAND_QUEUE_DESC {
                    Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                    ..Default::default()
                })
                .unwrap();
            b12 = xr::GraphicsBindingD3D12KHR {
                ty: xr::GraphicsBindingD3D12KHR::TYPE,
                next: std::ptr::null(),
                device: d12.as_raw(),
                queue: q12.as_raw(),
            };
            // Nur BGRA ohne sRGB anbieten: prueft Farbtausch und Umrechnung.
            with(|m| m.session_formats = vec![87]);
            &b12 as *const _ as *const c_void
        } else {
            let mut dev: Option<ID3D11Device> = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                None,
            )
            .unwrap();
            d11 = dev.unwrap();
            b11 = xr::GraphicsBindingD3D11KHR {
                ty: xr::GraphicsBindingD3D11KHR::TYPE,
                next: std::ptr::null(),
                device: d11.as_raw(),
            };
            with(|m| m.session_formats = vec![10, 28, 29]);
            &b11 as *const _ as *const c_void
        };

        let sci = xr::SessionCreateInfo {
            ty: xr::SessionCreateInfo::TYPE,
            next,
            create_flags: xr::SessionCreateFlags::EMPTY,
            system_id: xr::SystemId::from_raw(1),
        };
        let mut s = xr::Session::NULL;
        assert_eq!((api.create_session)(api.instance, &sci, &mut s), xr::Result::SUCCESS);

        // Ohne Ebenen des Spiels haengt der Layer nichts an.
        assert!(end_frame(api, s, 0).is_empty());

        // Erstes richtiges Bild: Spiel-Ebene + Lenkrad-Maske + Startmeldung.
        let layers = end_frame(api, s, 1);
        assert_eq!(layers.len(), 3, "{layers:?}");
        assert_eq!(layers[0].ty, xr::StructureType::COMPOSITION_LAYER_PROJECTION);
        let mask = layers[1].quad.expect("Maske als Quad");
        let hud = layers[2].quad.expect("Startmeldung als Quad");
        assert!(mask.layer_flags.contains(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA));
        assert_eq!(with(|m| m.spaces[&mask.space.into_raw()]), xr::ReferenceSpaceType::STAGE);
        assert_eq!(with(|m| m.spaces[&hud.space.into_raw()]), xr::ReferenceSpaceType::VIEW);
        assert!((mask.size.width - 0.4).abs() < 1e-6 && (mask.size.height - 0.4).abs() < 1e-6);
        assert!((mask.pose.position.y - 1.0).abs() < 1e-6 && (mask.pose.position.z + 0.5).abs() < 1e-6);
        assert!((mask.pose.orientation.w - 1.0).abs() < 1e-6);

        let tex = read_back(mask.sub_image.swapchain);
        assert_eq!((tex.0, tex.1), (160, 160), "0,4 m bei 400 px/m");
        assert_eq!(mask.sub_image.image_rect.extent.width, 160);
        let center = px(&tex, 80, 80);
        let corner = px(&tex, 1, 1);
        if d3d12 {
            assert_eq!(tex.2, 87);
            assert_eq!(center, [255, 0, 255, 255], "BGRA-Magenta bleibt Magenta");
        } else {
            assert_eq!(tex.2, 29, "sRGB-RGBA bevorzugt");
            assert_eq!(center, [255, 0, 255, 255]);
        }
        assert_eq!(corner, [0, 0, 0, 0], "ausserhalb der Ellipse durchsichtig");

        let hud_tex = read_back(hud.sub_image.swapchain);
        let used = hud.sub_image.image_rect.extent.height as u32;
        assert!(used > 20 && used < hud_tex.1);
        let opaque = (0..used).flat_map(|y| (0..hud_tex.0).map(move |x| (x, y))).filter(|&(x, y)| px(&hud_tex, x, y)[3] > 200).count();
        assert!(opaque > 1000, "Textfeld sichtbar");

        // Zweites Bild: nichts neu hochladen.
        let before = with(|m| m.swapchains[&mask.sub_image.swapchain.into_raw()].next);
        let layers = end_frame(api, s, 1);
        assert_eq!(layers.len(), 3);
        assert_eq!(layers[1].quad.unwrap().sub_image.swapchain, mask.sub_image.swapchain);
        assert_eq!(with(|m| m.swapchains[&mask.sub_image.swapchain.into_raw()].next), before, "kein unnoetiger Upload");

        // Einstellungen aendern sich auf der Platte -> wird live uebernommen.
        std::thread::sleep(std::time::Duration::from_millis(1200));
        write_config(home, [255, 128, 0]);
        let layers = end_frame(api, s, 1);
        let mask2 = layers[1].quad.unwrap();
        let tex = read_back(mask2.sub_image.swapchain);
        let c = px(&tex, 80, 80);
        if d3d12 {
            // BGRA, linear: Orange (255,128,0) sRGB -> (255,55,0) linear -> B,G,R,A.
            assert_eq!(c, [0, 55, 255, 255], "{c:?}");
        } else {
            assert_eq!(c, [255, 128, 0, 255], "{c:?}");
        }

        // Freiform: Dreieck mit der Spitze nach oben.
        std::thread::sleep(std::time::Duration::from_millis(1200));
        let text = std::fs::read_to_string(home.join("config.toml")).unwrap().replace(
            "shape = \"ellipse\"",
            "shape = \"polygon\"\npoints = [[-0.5, -0.5], [0.5, -0.5], [0.0, 0.5]]",
        );
        std::fs::write(home.join("config.toml"), text).unwrap();
        let layers = end_frame(api, s, 1);
        let tri = read_back(layers[1].quad.unwrap().sub_image.swapchain);
        assert_eq!(px(&tri, 80, 150)[3], 255, "Grundseite gefuellt");
        assert_eq!(px(&tri, 80, 5)[3], 255, "Spitze gefuellt");
        assert_eq!(px(&tri, 5, 5)[3], 0, "neben der Spitze frei");
        assert_eq!(px(&tri, 154, 5)[3], 0, "neben der Spitze frei");

        // Spiel meldet viele eigene Ebenen: Grenze von 16 wird eingehalten.
        let layers = end_frame(api, s, 15);
        assert_eq!(layers.len(), 16);
        let layers = end_frame(api, s, 16);
        assert_eq!(layers.len(), 16);

        assert_eq!((api.destroy_session)(s), xr::Result::SUCCESS);
        with(|m| {
            assert_eq!(m.created_swapchains, m.destroyed_swapchains, "alle eigenen Swapchains freigegeben");
            assert!(m.swapchains.is_empty());
            assert!(m.spaces.is_empty(), "alle eigenen Raeume freigegeben");
        });
    }
}

#[test]
fn layer_against_simulated_runtime() {
    let home = std::env::temp_dir().join(format!("pitwindow-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    unsafe {
        std::env::set_var("PITWINDOW_HOME", &home);
        std::env::set_var("PITWINDOW_EXE_OVERRIDE", "TestGame.exe");
    }
    unsafe {
        let api = load_layer();
        run_session(&api, &home, false);
        run_session(&api, &home, true);
        assert_eq!((api.destroy_instance)(api.instance), xr::Result::SUCCESS);
    }
    let log = std::fs::read_to_string(home.join("logs").join("TestGame.log")).unwrap();
    assert!(log.contains("Direct3D 11") && log.contains("Direct3D 12"), "{log}");
    assert!(!log.contains("Fehler"), "{log}");
    let _ = std::fs::remove_dir_all(&home);
}
