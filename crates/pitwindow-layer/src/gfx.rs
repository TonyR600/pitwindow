//! Hochladen fertiger Bilder in OpenXR-Swapchain-Texturen (D3D11 und D3D12).
//! Gezeichnet wird auf der CPU (siehe pitwindow_core::raster); hier wird nur kopiert.

use std::ffi::c_void;
use std::mem::{ManuallyDrop, transmute_copy};

use openxr_sys as xr;
use pitwindow_core::raster::Image;
use windows::Win32::Foundation::{CloseHandle, E_POINTER, HANDLE};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::Interface;

/// Rohzeiger auf eine Swapchain-Textur (ID3D11Texture2D bzw. ID3D12Resource).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageHandle(pub *mut c_void);

pub enum Gfx {
    D3D11(D3D11Gfx),
    D3D12(D3D12Gfx),
}

pub struct D3D11Gfx {
    _device: ID3D11Device,
    context: ID3D11DeviceContext,
}

pub struct D3D12Gfx {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    fence: ID3D12Fence,
    fence_value: u64,
    event: HANDLE,
}

impl Drop for D3D12Gfx {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.event);
        }
    }
}

impl Gfx {
    pub unsafe fn from_d3d11(device: *mut c_void) -> windows::core::Result<Gfx> {
        unsafe {
            let device = ID3D11Device::from_raw_borrowed(&device)
                .ok_or_else(|| windows::core::Error::from(E_POINTER))?
                .clone();
            let context = device.GetImmediateContext()?;
            Ok(Gfx::D3D11(D3D11Gfx { _device: device, context }))
        }
    }

    pub unsafe fn from_d3d12(device: *mut c_void, queue: *mut c_void) -> windows::core::Result<Gfx> {
        unsafe {
            let device = ID3D12Device::from_raw_borrowed(&device)
                .ok_or_else(|| windows::core::Error::from(E_POINTER))?
                .clone();
            let queue = ID3D12CommandQueue::from_raw_borrowed(&queue)
                .ok_or_else(|| windows::core::Error::from(E_POINTER))?
                .clone();
            let list_type = queue.GetDesc().Type;
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(list_type)?;
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, list_type, &allocator, None::<&ID3D12PipelineState>)?;
            list.Close()?;
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            let event = CreateEventW(None, false, false, None)?;
            Ok(Gfx::D3D12(D3D12Gfx { device, queue, allocator, list, fence, fence_value: 0, event }))
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Gfx::D3D11(_) => "Direct3D 11",
            Gfx::D3D12(_) => "Direct3D 12",
        }
    }

    /// Liest die Texturen einer Swapchain aus.
    pub unsafe fn enumerate_images(
        &self,
        enumerate: xr::pfn::EnumerateSwapchainImages,
        swapchain: xr::Swapchain,
    ) -> Result<Vec<ImageHandle>, xr::Result> {
        unsafe {
            let mut count = 0u32;
            let r = enumerate(swapchain, 0, &mut count, std::ptr::null_mut());
            if r.into_raw() < 0 {
                return Err(r);
            }
            match self {
                Gfx::D3D11(_) => {
                    let mut imgs = vec![
                        xr::SwapchainImageD3D11KHR {
                            ty: xr::SwapchainImageD3D11KHR::TYPE,
                            next: std::ptr::null_mut(),
                            texture: std::ptr::null_mut(),
                        };
                        count as usize
                    ];
                    let r = enumerate(swapchain, count, &mut count, imgs.as_mut_ptr() as *mut _);
                    if r.into_raw() < 0 {
                        return Err(r);
                    }
                    Ok(imgs.iter().take(count as usize).map(|i| ImageHandle(i.texture)).collect())
                }
                Gfx::D3D12(_) => {
                    let mut imgs = vec![
                        xr::SwapchainImageD3D12KHR {
                            ty: xr::SwapchainImageD3D12KHR::TYPE,
                            next: std::ptr::null_mut(),
                            texture: std::ptr::null_mut(),
                        };
                        count as usize
                    ];
                    let r = enumerate(swapchain, count, &mut count, imgs.as_mut_ptr() as *mut _);
                    if r.into_raw() < 0 {
                        return Err(r);
                    }
                    Ok(imgs.iter().take(count as usize).map(|i| ImageHandle(i.texture)).collect())
                }
            }
        }
    }

    /// Kopiert `img` (RGBA8 bzw. bereits passend umgewandelt) in die Textur.
    pub unsafe fn upload(&mut self, target: ImageHandle, img: &Image) -> windows::core::Result<()> {
        unsafe {
            match self {
                Gfx::D3D11(g) => {
                    let tex = ID3D11Texture2D::from_raw_borrowed(&target.0)
                        .ok_or_else(|| windows::core::Error::from(E_POINTER))?;
                    g.context.UpdateSubresource(
                        tex,
                        0,
                        None,
                        img.rgba.as_ptr() as *const c_void,
                        img.width * 4,
                        0,
                    );
                    g.context.Flush();
                    Ok(())
                }
                Gfx::D3D12(g) => g.upload(target, img),
            }
        }
    }
}

fn transition(resource: &ID3D12Resource, before: D3D12_RESOURCE_STATES, after: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // Nur geliehen: kein AddRef, kein Release.
                pResource: unsafe { transmute_copy(resource) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}

impl D3D12Gfx {
    unsafe fn upload(&mut self, target: ImageHandle, img: &Image) -> windows::core::Result<()> {
        unsafe {
            let tex = ID3D12Resource::from_raw_borrowed(&target.0)
                .ok_or_else(|| windows::core::Error::from(E_POINTER))?;
            let desc = tex.GetDesc();

            let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
            let mut rows = 0u32;
            let mut row_size = 0u64;
            let mut total = 0u64;
            self.device.GetCopyableFootprints(
                &desc,
                0,
                1,
                0,
                Some(&mut footprint),
                Some(&mut rows),
                Some(&mut row_size),
                Some(&mut total),
            );

            let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
            let buf_desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Alignment: 0,
                Width: total,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_UNKNOWN,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                Flags: D3D12_RESOURCE_FLAG_NONE,
            };
            let mut upload: Option<ID3D12Resource> = None;
            self.device.CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &buf_desc,
                D3D12_RESOURCE_STATE_GENERIC_READ,
                None,
                &mut upload,
            )?;
            let upload = upload.ok_or_else(|| windows::core::Error::from(E_POINTER))?;

            let mut mapped: *mut c_void = std::ptr::null_mut();
            upload.Map(0, None, Some(&mut mapped))?;
            let base = (mapped as *mut u8).add(footprint.Offset as usize);
            let pitch = footprint.Footprint.RowPitch as usize;
            let src_row = (img.width * 4) as usize;
            let copy_rows = (rows as usize).min(img.height as usize);
            let copy_bytes = src_row.min(row_size as usize);
            for y in 0..copy_rows {
                std::ptr::copy_nonoverlapping(img.rgba.as_ptr().add(y * src_row), base.add(y * pitch), copy_bytes);
            }
            upload.Unmap(0, None);

            self.allocator.Reset()?;
            self.list.Reset(&self.allocator, None::<&ID3D12PipelineState>)?;
            self.list.ResourceBarrier(&[transition(tex, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_DEST)]);
            let dst = D3D12_TEXTURE_COPY_LOCATION {
                pResource: transmute_copy(tex),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let src = D3D12_TEXTURE_COPY_LOCATION {
                pResource: transmute_copy(&upload),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: footprint },
            };
            self.list.CopyTextureRegion(&dst, 0, 0, 0, &src, None);
            self.list.ResourceBarrier(&[transition(tex, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
            self.list.Close()?;

            let list: ID3D12CommandList = self.list.cast()?;
            self.queue.ExecuteCommandLists(&[Some(list)]);
            self.fence_value += 1;
            self.queue.Signal(&self.fence, self.fence_value)?;
            if self.fence.GetCompletedValue() < self.fence_value {
                self.fence.SetEventOnCompletion(self.fence_value, self.event)?;
                WaitForSingleObject(self.event, 5000);
            }
            // `upload` wird erst hier freigegeben, nachdem die GPU fertig ist.
            drop(upload);
            Ok(())
        }
    }
}
