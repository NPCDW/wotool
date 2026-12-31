//! The tray window temporarily covers the monitor with a frozen, per-pixel selection surface.
use std::{
    cell::RefCell,
    io,
    mem::{size_of, zeroed},
    ptr::null_mut,
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    UI::{
        Input::KeyboardAndMouse::{
            RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, VK_ESCAPE,
        },
        WindowsAndMessaging::*,
    },
};

use super::{Action, Image, dispatch};

const CANCEL: i32 = 5;

struct Overlay {
    info: BITMAPINFO,
    pixels: Vec<u8>,
    dimmed: Vec<u8>,
    buffer: BackBuffer,
    origin: Option<POINT>,
    selection: RECT,
}

struct BackBuffer {
    dc: HDC,
    bitmap: HBITMAP,
}

impl Drop for BackBuffer {
    fn drop(&mut self) {
        // SAFETY: destroying the private DC deselects its bitmap before we delete it.
        unsafe {
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
        }
    }
}

thread_local! { static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) }; }

pub fn active() -> bool {
    OVERLAY.with_borrow(|state| state.is_some())
}

fn monitor() -> io::Result<RECT> {
    // SAFETY: the manifest requests per-monitor V2, so both coordinates and bounds are pixels.
    unsafe {
        let mut cursor = zeroed();
        if GetCursorPos(&mut cursor) == 0 {
            return Err(io::Error::last_os_error());
        }
        let display = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(display, &mut info) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(info.rcMonitor)
    }
}

fn snapshot(bounds: RECT, info: &BITMAPINFO) -> io::Result<(Vec<u8>, BackBuffer)> {
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    let mut pixels = vec![0; width as usize * height as usize * 4];
    // SAFETY: the top-down 32-bit DIB has no row padding. Deselect the bitmap for GetDIBits,
    // then reuse it for painting once the frozen pixels have been copied out.
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return Err(io::Error::last_os_error());
        }
        let buffer = BackBuffer {
            dc: CreateCompatibleDC(screen),
            bitmap: CreateCompatibleBitmap(screen, width, height),
        };
        let copied = if !buffer.dc.is_null() && !buffer.bitmap.is_null() {
            let previous = SelectObject(buffer.dc, buffer.bitmap);
            let ok = BitBlt(
                buffer.dc,
                0,
                0,
                width,
                height,
                screen,
                bounds.left,
                bounds.top,
                SRCCOPY | CAPTUREBLT,
            );
            SelectObject(buffer.dc, previous);
            let mut header = *info;
            ok != 0
                && GetDIBits(
                    screen,
                    buffer.bitmap,
                    0,
                    height as u32,
                    pixels.as_mut_ptr().cast(),
                    &mut header,
                    DIB_RGB_COLORS,
                ) == height
                && !SelectObject(buffer.dc, buffer.bitmap).is_null()
        } else {
            false
        };
        let error = io::Error::last_os_error();
        ReleaseDC(null_mut(), screen);
        if !copied {
            return Err(error);
        }
        Ok((pixels, buffer))
    }
}

pub fn start(hwnd: HWND) -> io::Result<()> {
    if active() {
        return Ok(());
    }
    let bounds = monitor()?;
    let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    // SAFETY: the zeroed compression mode is BI_RGB and all required fields are set below.
    let mut info: BITMAPINFO = unsafe { zeroed() };
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let (pixels, buffer) = snapshot(bounds, &info)?;
    let dimmed = pixels.iter().map(|&v| (v as u16 * 2 / 5) as u8).collect();
    OVERLAY.replace(Some(Overlay {
        info,
        pixels,
        dimmed,
        buffer,
        origin: None,
        selection: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
    }));
    // SAFETY: set the window on the same monitor after capturing, including negative origins.
    unsafe {
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            bounds.left,
            bounds.top,
            width,
            height,
            SWP_SHOWWINDOW,
        ) == 0
        {
            OVERLAY.take();
            return Err(io::Error::last_os_error());
        }
        SetForegroundWindow(hwnd);
        // Windows can leave keyboard focus with the app being captured.
        RegisterHotKey(hwnd, CANCEL, 0, VK_ESCAPE.into());
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
    Ok(())
}

impl Overlay {
    fn clamp(&self, point: POINT) -> POINT {
        POINT {
            x: point.x.clamp(0, self.info.bmiHeader.biWidth),
            y: point.y.clamp(0, -self.info.bmiHeader.biHeight),
        }
    }

    fn select(&mut self, end: POINT) -> Option<(RECT, RECT)> {
        let start = self.origin?;
        let previous = self.selection;
        let POINT { x, y } = self.clamp(end);
        self.selection = RECT {
            left: x.min(start.x),
            top: y.min(start.y),
            right: x.max(start.x),
            bottom: y.max(start.y),
        };
        Some((previous, self.selection))
    }

    fn crop(&self) -> Option<Image> {
        let r = self.selection;
        let width = (r.right - r.left) as u16;
        let height = (r.bottom - r.top) as u16;
        if width == 0 || height == 0 {
            return None;
        }
        let stride = self.info.bmiHeader.biWidth as usize * 4;
        let mut bgra = Vec::with_capacity(width as usize * height as usize * 4);
        for y in r.top..r.bottom {
            let offset = y as usize * stride;
            bgra.extend_from_slice(
                &self.pixels[offset + r.left as usize * 4..offset + r.right as usize * 4],
            );
        }
        Some(Image {
            bgra,
            width,
            height,
        })
    }

    fn paint(&self, target: HDC, dirty: RECT) {
        let dc = self.buffer.dc;
        let w = self.info.bmiHeader.biWidth;
        let h = -self.info.bmiHeader.biHeight;
        let r = self.selection;
        // SAFETY: both DCs cover the same monitor and each slice holds a whole DIB.
        // Only the completed frame should reach the window, including when dragging backwards.
        unsafe {
            IntersectClipRect(dc, dirty.left, dirty.top, dirty.right, dirty.bottom);
            let draw = |bytes: &[u8]| {
                StretchDIBits(
                    dc,
                    0,
                    0,
                    w,
                    h,
                    0,
                    0,
                    w,
                    h,
                    bytes.as_ptr().cast(),
                    &self.info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                )
            };
            draw(&self.dimmed);
            if r.right > r.left && r.bottom > r.top {
                IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
                draw(&self.pixels);
                let brush = CreateSolidBrush(0x00ff9b3e);
                FrameRect(dc, &r, brush);
                DeleteObject(brush);
            }
            SelectClipRgn(dc, null_mut());
            BitBlt(
                target,
                dirty.left,
                dirty.top,
                dirty.right - dirty.left,
                dirty.bottom - dirty.top,
                dc,
                dirty.left,
                dirty.top,
                SRCCOPY,
            );
        }
    }
}

fn finish(hwnd: HWND, accept: bool) {
    let Some(overlay) = OVERLAY.take() else {
        return;
    };
    // SAFETY: remove state first, as hiding the window can synchronously cause a focus change.
    unsafe {
        UnregisterHotKey(hwnd, CANCEL);
        ReleaseCapture();
        ShowWindow(hwnd, SW_HIDE);
        SetWindowPos(
            hwnd,
            HWND_NOTOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
        );
    }
    if accept && let Some(image) = overlay.crop() {
        dispatch(Action::Captured(image));
    }
}

pub fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
    if !active() {
        return false;
    }
    let point = POINT {
        x: lp as i16 as i32,
        y: (lp >> 16) as i16 as i32,
    };
    match msg {
        WM_PAINT => unsafe {
            let mut paint = zeroed();
            let dc = BeginPaint(hwnd, &mut paint);
            OVERLAY.with_borrow(|s| {
                if let Some(s) = s {
                    s.paint(dc, paint.rcPaint);
                }
            });
            EndPaint(hwnd, &paint);
        },
        WM_LBUTTONDOWN => {
            OVERLAY.with_borrow_mut(|s| {
                if let Some(s) = s {
                    s.origin = Some(s.clamp(point));
                }
            });
            unsafe {
                SetCapture(hwnd);
            }
        }
        WM_MOUSEMOVE | WM_LBUTTONUP => {
            let Some((previous, current)) = OVERLAY.with_borrow_mut(|s| s.as_mut()?.select(point))
            else {
                return true;
            };
            if msg == WM_LBUTTONUP {
                finish(hwnd, true);
            } else {
                // SAFETY: both rectangles are in client coordinates, with the border inside.
                unsafe {
                    let mut dirty = RECT::default();
                    if UnionRect(&mut dirty, &previous, &current) != 0 {
                        InvalidateRect(hwnd, &dirty, 0);
                    }
                }
            }
        }
        WM_KEYDOWN if wp == VK_ESCAPE as usize => finish(hwnd, false),
        WM_HOTKEY if wp == CANCEL as usize => finish(hwnd, false),
        WM_RBUTTONDOWN | WM_KILLFOCUS | WM_CLOSE | WM_CANCELMODE | WM_CAPTURECHANGED => {
            finish(hwnd, false)
        }
        _ => return false,
    }
    true
}
