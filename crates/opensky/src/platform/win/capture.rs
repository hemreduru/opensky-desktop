//! Single-frame Windows Graphics Capture. No monitor-sized fallback.
use std::time::{Duration, Instant};
use windows::{
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::*},
        System::WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop},
    },
    core::{Interface, factory},
};

pub fn png_for_window(hwnd: HWND) -> Option<Vec<u8>> {
    // All D3D objects are created, mapped and released on the same thread.
    unsafe {
        let picker = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().ok()?;
        let item: GraphicsCaptureItem = picker.CreateForWindow(hwnd).ok()?;
        let size = item.Size().ok()?;
        if size.Width < 1
            || size.Height < 1
            || i64::from(size.Width) * i64::from(size.Height) > 16_000_000
        {
            return None;
        }
        let (mut device, mut context) = (None, None);
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
        .ok()?;
        let (device, context) = (device?, context?);
        let dxgi: IDXGIDevice = device.cast().ok()?;
        let winrt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)
            .ok()?
            .cast()
            .ok()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &winrt,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            1,
            size,
        )
        .ok()?;
        let session = pool.CreateCaptureSession(&item).ok()?;
        let _ = session.SetIsCursorCaptureEnabled(false);
        session.StartCapture().ok()?;
        let at = Instant::now();
        let frame = loop {
            if let Ok(frame) = pool.TryGetNextFrame() {
                break Some(frame);
            }
            if at.elapsed() >= Duration::from_secs(2) {
                break None;
            }
            std::thread::sleep(Duration::from_millis(16));
        };
        let frame = frame?;
        let access: IDirect3DDxgiInterfaceAccess = frame.Surface().ok()?.cast().ok()?;
        let texture: ID3D11Texture2D = access.GetInterface().ok()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        texture.GetDesc(&mut desc);
        if desc.Width != size.Width as u32 || desc.Height != size.Height as u32 {
            return None;
        }
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        desc.MiscFlags = 0;
        let mut copy = None;
        device.CreateTexture2D(&desc, None, Some(&mut copy)).ok()?;
        let copy = copy?;
        context.CopyResource(&copy, &texture);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        context
            .Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut map))
            .ok()?;
        if map.pData.is_null() || map.RowPitch < desc.Width.checked_mul(4)? {
            context.Unmap(&copy, 0);
            return None;
        }
        let mut rgb = Vec::with_capacity(desc.Width as usize * desc.Height as usize * 3);
        for y in 0..desc.Height as usize {
            let start = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
            let line = std::slice::from_raw_parts(start, desc.Width as usize * 4);
            for p in line.as_chunks::<4>().0 {
                rgb.extend_from_slice(&[p[2], p[1], p[0]]);
            }
        }
        context.Unmap(&copy, 0);
        drop(texture);
        drop(access);
        let _ = frame.Close();
        let _ = session.Close();
        let _ = pool.Close();
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, desc.Width, desc.Height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        encoder.write_header().ok()?.write_image_data(&rgb).ok()?;
        Some(bytes)
    }
}
