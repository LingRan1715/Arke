// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only

//! Native Windows 11 corners when possible. A software desktop (including basic
//! Hyper-V) can accept the DWM preference without actually rounding the frame.

use std::{cell::Cell, sync::OnceLock};

use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    },
    core::{BOOL, s, w},
};

use crate::{WindowsWindowInner, software_adapter, windows_build_number};

fn hyper_v_guest() -> bool {
    // A basic Hyper-V console can expose a display adapter without DXGI's
    // software flag. Check the guest's model, never the host's hypervisor bit.
    static GUEST: OnceLock<bool> = OnceLock::new();
    *GUEST.get_or_init(|| {
        windows_registry::LOCAL_MACHINE
            .open(r"HARDWARE\DESCRIPTION\System\BIOS")
            .and_then(|bios| bios.get_string("SystemProductName"))
            .is_ok_and(|model| model.trim().eq_ignore_ascii_case("Virtual Machine"))
    })
}

fn limited_desktop() -> bool {
    software_adapter() || unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 || hyper_v_guest()
}

/// The system backdrop API first appeared in Windows 11 22H2.
pub fn needs_material_fallback() -> bool {
    windows_build_number() < 22621 || limited_desktop()
}

#[derive(Default)]
pub(crate) struct WindowCorners {
    fallback: Cell<bool>,
    updating: Cell<bool>,
    applied: Cell<Option<Shape>>,
}

impl WindowCorners {
    pub(crate) fn install(&self, hwnd: HWND, custom_frame: bool) {
        let preference = DWMWCP_ROUND;
        let native = windows_build_number() >= 22000
            && unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&raw const preference).cast(),
                    size_of_val(&preference) as u32,
                )
            }
            .is_ok();
        self.fallback
            .set(custom_frame && (!native || limited_desktop()));
    }

    pub(crate) fn uses_region(&self) -> bool {
        self.fallback.get()
    }
}

impl WindowsWindowInner {
    pub(crate) fn update_corners(&self, hwnd: HWND) {
        let corners = &self.corners;
        if !corners.uses_region() || corners.updating.get() || unsafe { IsIconic(hwnd) }.as_bool() {
            return;
        }
        let shape = if self.state.is_fullscreen() || self.state.is_maximized() || snapped(hwnd) {
            None
        } else {
            Shape::for_window(hwnd)
        };
        if shape == corners.applied.get() {
            return;
        }
        // Setting a region sends synchronous position messages. Do not re-enter
        // this update or let a failed resize leave the previous, smaller clip.
        corners.updating.set(true);
        let region = shape.and_then(Shape::region);
        let redraw = unsafe { IsWindowVisible(hwnd) }.as_bool();
        if unsafe { SetWindowRgn(hwnd, region, redraw) } != 0 {
            // The system now owns the region.
            corners.applied.set(region.and(shape));
        } else if let Some(region) = region {
            unsafe {
                let _ = DeleteObject(region.into());
            }
            if unsafe { SetWindowRgn(hwnd, None, redraw) } != 0 {
                corners.applied.set(None);
            }
        }
        corners.updating.set(false);
    }
}

// Optional since the oldest supported Windows (1809) predates IsWindowArranged.
fn snapped(hwnd: HWND) -> bool {
    type IsArranged = unsafe extern "system" fn(HWND) -> BOOL;
    static ARRANGED: OnceLock<Option<IsArranged>> = OnceLock::new();
    let arranged = ARRANGED.get_or_init(|| unsafe {
        let user32 = GetModuleHandleW(w!("user32.dll")).ok()?;
        let proc = GetProcAddress(user32, s!("IsWindowArranged"))?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            IsArranged,
        >(proc))
    });
    arranged.is_some_and(|check| unsafe { check(hwnd) }.as_bool())
}

#[derive(Clone, Copy, PartialEq)]
struct Shape {
    width: i32,
    height: i32,
    radius: i32,
}

impl Shape {
    fn for_window(hwnd: HWND) -> Option<Self> {
        let mut outer = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut outer) }.ok()?;
        let width = outer.right - outer.left;
        let height = outer.bottom - outer.top;
        let radius = ((unsafe { GetDpiForWindow(hwnd) } as i32 * 8 + 48) / 96).max(1);
        if width <= 2 * radius || height <= 2 * radius {
            return None;
        }
        Some(Self {
            width,
            height,
            radius,
        })
    }

    fn region(self) -> Option<HRGN> {
        let diameter = self.radius * 2;
        let region = unsafe {
            CreateRoundRectRgn(0, 0, self.width + 1, self.height + 1, diameter, diameter)
        };
        (!region.is_invalid()).then_some(region)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_all_four_visible_corners_and_keeps_the_resize_edges() {
        for radius in [8, 10, 12, 16] {
            let shape = Shape {
                width: 814,
                height: 607,
                radius,
            };
            let region = shape.region().expect("rounded region");
            let inside = |x, y| unsafe { PtInRegion(region, x, y).as_bool() };
            let cut = [(0, 0), (813, 0), (0, 606), (813, 606)].map(|(x, y)| !inside(x, y));
            let kept = [
                (0, 300),
                (813, 300),
                (400, 0),
                (400, 606),
                (radius, 0),
                (0, radius),
            ]
            .map(|(x, y)| inside(x, y));
            let outside = inside(814, 300) || inside(400, 607);
            assert!(unsafe { DeleteObject(region.into()) }.as_bool());
            assert_eq!(cut, [true; 4]);
            assert_eq!(kept, [true; 6]);
            assert!(!outside);
        }
    }
}
