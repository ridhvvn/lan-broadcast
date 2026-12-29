use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};
fn decode(w: &[u16]) -> String {
    String::from_utf16_lossy(w.split(|n| *n == 0).next().unwrap())
}
fn adapter() -> Result<DISPLAY_DEVICEW> {
    let mut found = None;
    for i in 0.. {
        let mut d = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as _,
            ..Default::default()
        };
        if unsafe { EnumDisplayDevicesW(null(), i, &mut d, 0) } == 0 {
            break;
        }
        if decode(&d.DeviceString) == "Virtual Display Driver" {
            ensure!(found.is_none(), "Multiple virtual adapters detected");
            ensure!(
                d.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE == 0,
                "Make your physical monitor primary first"
            );
            found = Some(d);
        }
    }
    found.context("Virtual Display Driver missing. See README.md for the one-time installation.")
}
fn mode(d: &DISPLAY_DEVICEW) -> Option<DEVMODEW> {
    let mut m = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as _,
        ..Default::default()
    };
    (unsafe { EnumDisplaySettingsW(d.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut m) } != 0)
        .then_some(m)
}
pub fn configure(on: bool) -> Result<usize> {
    let d = adapter()?;
    let active = d.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0;
    if !on && !active {
        return Ok(0);
    }
    let mut m = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as _,
        dmFields: DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT,
        ..Default::default()
    };
    if on {
        m.dmPelsWidth = 1920;
        m.dmPelsHeight = 1080;
        m.dmDisplayFrequency = 60;
        m.dmFields |= DM_DISPLAYFREQUENCY;
        let x = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(76)
                + windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(78)
        };
        m.Anonymous1.Anonymous2.dmPosition = mode(&d)
            .filter(|_| active)
            .map(|old| unsafe { old.Anonymous1.Anonymous2.dmPosition })
            .unwrap_or(POINTL { x, y: 0 });
    }
    let rc = unsafe {
        ChangeDisplaySettingsExW(
            d.DeviceName.as_ptr(),
            &m,
            null_mut(),
            CDS_UPDATEREGISTRY | CDS_NORESET,
            null(),
        )
    };
    ensure!(rc == 0, "Windows rejected virtual display change ({rc})");
    let apply = unsafe { ChangeDisplaySettingsExW(null(), null(), null_mut(), 0, null()) };
    ensure!(apply == 0, "Display apply failed {apply}");
    if !on {
        ensure!(
            adapter()?.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0,
            "Virtual display is still attached"
        );
        println!("Virtual display disconnected.");
        return Ok(0);
    }
    let m = mode(&d).context("No active virtual monitor")?;
    ensure!(
        (m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency) == (1920, 1080, 60),
        "Virtual driver did not select 1080p60"
    );
    let p = unsafe { m.Anonymous1.Anonymous2.dmPosition };
    let h = unsafe {
        MonitorFromPoint(
            POINT {
                x: p.x + 960,
                y: p.y + 540,
            },
            MONITOR_DEFAULTTONULL,
        )
    };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as _;
    ensure!(
        unsafe { GetMonitorInfoW(h, &mut info.monitorInfo) } != 0
            && decode(&info.szDevice) == decode(&d.DeviceName),
        "Refusing capture: virtual monitor identity mismatch"
    );
    Ok(h as usize)
}
pub fn check() -> Result<()> {
    adapter().map(|_| ())
}

pub fn output(handle: usize) -> Result<(u32, u32)> {
    use windows::Win32::Graphics::Dxgi::*;
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        for a in 0.. {
            let Ok(adapter) = factory.EnumAdapters1(a) else {
                break;
            };
            for i in 0.. {
                let Ok(out) = adapter.EnumOutputs(i) else {
                    break;
                };
                let mut desc = DXGI_OUTPUT_DESC::default();
                out.GetDesc(&mut desc)?;
                if desc.Monitor.0 as usize == handle && desc.AttachedToDesktop.as_bool() {
                    return Ok((a, i));
                }
            }
        }
    }
    anyhow::bail!("Virtual monitor not available for desktop duplication")
}
