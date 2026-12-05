//! Native full-screen picker: point, multiple points, or region.
//!
//! Draws a frozen, slightly dimmed screenshot of the whole virtual desktop with
//! a crosshair, a 9x pixel magnifier and the colour under the cursor. All
//! positions come from GetCursorPos, i.e. exact physical pixels.

use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use serde::Serialize;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_BACK, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_UP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::win;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Point,
    Points,
    Region,
}

#[derive(Clone, Debug, Serialize)]
pub struct PickedPoint {
    pub x: i32,
    pub y: i32,
    pub color: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum PickResult {
    Point(PickedPoint),
    Points(Vec<PickedPoint>),
    Region { x: i32, y: i32, x2: i32, y2: i32 },
}

const ZOOM_R: i32 = 8; // pixels each side of the centre in the magnifier

struct State {
    mode: Mode,
    hint: String,
    origin: (i32, i32),
    size: (i32, i32),
    shot: Vec<u8>,
    shot_dc: HDC,
    dim_dc: HDC,
    back_dc: HDC,
    objs: Vec<HGDIOBJ>,
    points: Vec<PickedPoint>,
    region_start: Option<(i32, i32)>,
    result: Option<PickResult>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Exclude our windows from screen capture while the screenshot is taken, so
/// the picker shows what is *behind* LazyPhi without hiding it.
pub fn set_capture_excluded(hwnds: &[isize], excluded: bool) {
    for h in hwnds {
        unsafe { SetWindowDisplayAffinity(*h as HWND, if excluded { 0x11 } else { 0 }) };
    }
}

/// Run the picker on the calling thread (blocks until done). Returns None
/// when cancelled.
pub fn pick(mode: Mode, hint: &str) -> Option<PickResult> {
    unsafe {
        let (l, t, w, h) = win::virtual_screen();
        let shot = win::capture_screen(l, t, w, h);
        let screen = GetDC(null_mut());
        let mk = |data: &[u8], objs: &mut Vec<HGDIOBJ>| -> HDC {
            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let mut bits: *mut core::ffi::c_void = null_mut();
            let bmp = CreateDIBSection(screen, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if !bits.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), bits as *mut u8, data.len());
            }
            let dc = CreateCompatibleDC(screen);
            SelectObject(dc, bmp as _);
            objs.push(bmp as _);
            dc
        };
        let mut objs = Vec::new();
        let dim: Vec<u8> = shot
            .chunks_exact(4)
            .flat_map(|p| [(p[0] as u16 * 62 / 100) as u8, (p[1] as u16 * 62 / 100) as u8, (p[2] as u16 * 64 / 100) as u8, 255])
            .collect();
        let shot_dc = mk(&shot, &mut objs);
        let dim_dc = mk(&dim, &mut objs);
        let back_dc = CreateCompatibleDC(screen);
        let back_bmp = CreateCompatibleBitmap(screen, w, h);
        SelectObject(back_dc, back_bmp as _);
        objs.push(back_bmp as _);
        ReleaseDC(null_mut(), screen);

        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                mode,
                hint: hint.to_string(),
                origin: (l, t),
                size: (w, h),
                shot,
                shot_dc,
                dim_dc,
                back_dc,
                objs,
                points: Vec::new(),
                region_start: None,
                result: None,
            })
        });

        let hmod = GetModuleHandleW(null());
        let class = wide("LazyPhiPicker");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hmod,
            lpszClassName: class.as_ptr(),
            hCursor: null_mut(),
            ..zeroed()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            l,
            t,
            w,
            h,
            null_mut(),
            null_mut(),
            hmod,
            null(),
        );
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        STATE.with(|s| {
            let st = s.borrow_mut().take()?;
            for dc in [st.shot_dc, st.dim_dc, st.back_dc] {
                DeleteDC(dc);
            }
            for o in st.objs {
                DeleteObject(o);
            }
            st.result
        })
    }
}

fn finish(hwnd: HWND, result: Option<PickResult>) {
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.result = result;
        }
    });
    unsafe { DestroyWindow(hwnd) };
}

fn color_at(st: &State, x: i32, y: i32) -> (u8, u8, u8) {
    let (lx, ly) = (x - st.origin.0, y - st.origin.1);
    if lx < 0 || ly < 0 || lx >= st.size.0 || ly >= st.size.1 {
        return (0, 0, 0);
    }
    let i = ((ly * st.size.0 + lx) * 4) as usize;
    (st.shot[i + 2], st.shot[i + 1], st.shot[i])
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SETCURSOR => {
            SetCursor(null_mut()); // we draw our own crosshair
            return 1;
        }
        WM_MOUSEMOVE => {
            InvalidateRect(hwnd, null(), 0);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint(hwnd);
            return 0;
        }
        WM_LBUTTONDOWN => {
            on_click(hwnd);
            return 0;
        }
        WM_LBUTTONUP => {
            on_release(hwnd);
            return 0;
        }
        WM_RBUTTONDOWN => {
            let pts = STATE.with(|s| s.borrow().as_ref().map(|st| (st.mode, st.points.clone())));
            match pts {
                Some((Mode::Points, p)) if !p.is_empty() => finish(hwnd, Some(PickResult::Points(p))),
                _ => finish(hwnd, None),
            }
            return 0;
        }
        WM_KEYDOWN => {
            on_key(hwnd, wparam as u16);
            return 0;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn on_click(hwnd: HWND) {
    let (x, y) = win::cursor_pos();
    let action = STATE.with(|s| {
        let mut b = s.borrow_mut();
        let st = b.as_mut()?;
        let color = win::hex(color_at(st, x, y));
        match st.mode {
            Mode::Point => Some(Some(PickResult::Point(PickedPoint { x, y, color }))),
            Mode::Points => {
                st.points.push(PickedPoint { x, y, color });
                None
            }
            Mode::Region => {
                st.region_start = Some((x, y));
                None
            }
        }
    });
    if let Some(r) = action {
        finish(hwnd, r);
    } else {
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

fn on_release(hwnd: HWND) {
    let (x2, y2) = win::cursor_pos();
    let r = STATE.with(|s| {
        let mut b = s.borrow_mut();
        let st = b.as_mut()?;
        let (x1, y1) = st.region_start.take()?;
        if (x2 - x1).abs() < 3 || (y2 - y1).abs() < 3 {
            return None;
        }
        Some(PickResult::Region { x: x1.min(x2), y: y1.min(y2), x2: x1.max(x2), y2: y1.max(y2) })
    });
    if r.is_some() {
        finish(hwnd, r);
    } else {
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

fn on_key(hwnd: HWND, vk: u16) {
    let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    let step = if shift { 10 } else { 1 };
    let mode = STATE.with(|s| s.borrow().as_ref().map(|st| st.mode)).unwrap_or(Mode::Point);
    match vk {
        VK_ESCAPE => finish(hwnd, None),
        VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
            let (x, y) = win::cursor_pos();
            let (dx, dy) = match vk {
                VK_LEFT => (-step, 0),
                VK_RIGHT => (step, 0),
                VK_UP => (0, -step),
                _ => (0, step),
            };
            win::set_cursor_pos(x + dx, y + dy);
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        VK_SPACE => on_click(hwnd),
        VK_RETURN => {
            if mode == Mode::Points {
                let pts = STATE.with(|s| s.borrow().as_ref().map(|st| st.points.clone())).unwrap_or_default();
                finish(hwnd, if pts.is_empty() { None } else { Some(PickResult::Points(pts)) });
            } else if mode == Mode::Point {
                on_click(hwnd);
            }
        }
        VK_BACK => {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.points.pop();
                }
            });
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ drawing

struct Gdi {
    dc: HDC,
    scale: f64,
    temp: Vec<HGDIOBJ>,
}

impl Gdi {
    fn s(&self, v: f64) -> i32 {
        (v * self.scale).round() as i32
    }
    unsafe fn pen(&mut self, color: u32, width: i32) -> HGDIOBJ {
        let p = CreatePen(PS_SOLID, width, color) as HGDIOBJ;
        self.temp.push(p);
        p
    }
    unsafe fn brush(&mut self, color: u32) -> HGDIOBJ {
        let b = CreateSolidBrush(color) as HGDIOBJ;
        self.temp.push(b);
        b
    }
    unsafe fn font(&mut self, px: f64, bold: bool, face: &str) -> HGDIOBJ {
        let f = wide(face);
        let h = CreateFontW(-self.s(px), 0, 0, 0, if bold { 600 } else { 400 }, 0, 0, 0, 0, 0, 0, 5, 0, f.as_ptr()) as HGDIOBJ;
        self.temp.push(h);
        h
    }
    unsafe fn round_rect(&mut self, r: RECT, radius: i32, fill: u32, border: u32) {
        let b = self.brush(fill);
        let p = self.pen(border, 1);
        SelectObject(self.dc, b);
        SelectObject(self.dc, p);
        RoundRect(self.dc, r.left, r.top, r.right, r.bottom, radius, radius);
    }
    unsafe fn text(&mut self, s: &str, mut r: RECT, color: u32, font: HGDIOBJ, flags: u32) {
        let mut w: Vec<u16> = s.encode_utf16().collect();
        SelectObject(self.dc, font);
        SetTextColor(self.dc, color);
        SetBkMode(self.dc, TRANSPARENT as _);
        DrawTextW(self.dc, w.as_mut_ptr(), w.len() as i32, &mut r, flags);
    }
    unsafe fn text_width(&mut self, s: &str, font: HGDIOBJ) -> i32 {
        let mut w: Vec<u16> = s.encode_utf16().collect();
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        SelectObject(self.dc, font);
        DrawTextW(self.dc, w.as_mut_ptr(), w.len() as i32, &mut r, DT_CALCRECT | DT_SINGLELINE);
        r.right - r.left
    }
    unsafe fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        MoveToEx(self.dc, x1, y1, null_mut());
        LineTo(self.dc, x2, y2);
    }
}

impl Drop for Gdi {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, GetStockObject(NULL_PEN));
            SelectObject(self.dc, GetStockObject(NULL_BRUSH));
            SelectObject(self.dc, GetStockObject(SYSTEM_FONT));
            for o in self.temp.drain(..) {
                DeleteObject(o);
            }
        }
    }
}

const ACCENT: (u8, u8, u8) = (124, 92, 255);
const PANEL: (u8, u8, u8) = (20, 22, 30);
const BORDER: (u8, u8, u8) = (52, 57, 74);

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    STATE.with(|s| {
        let b = s.borrow();
        let Some(st) = b.as_ref() else { return };
        let (w, h) = st.size;
        let dc = st.back_dc;
        BitBlt(dc, 0, 0, w, h, st.dim_dc, 0, 0, SRCCOPY);

        let (px, py) = win::cursor_pos();
        let (cx, cy) = (px - st.origin.0, py - st.origin.1);
        // monitor under the cursor (for DPI scale + banner placement)
        let mon = MonitorFromPoint(POINT { x: px, y: py }, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let mr = RECT {
            left: mi.rcMonitor.left - st.origin.0,
            top: mi.rcMonitor.top - st.origin.1,
            right: mi.rcMonitor.right - st.origin.0,
            bottom: mi.rcMonitor.bottom - st.origin.1,
        };
        let mut g = Gdi { dc, scale: dx as f64 / 96.0, temp: Vec::new() };
        let (pr, pg, pb) = PANEL;
        let (br, bg, bb) = BORDER;
        let (ar, ag, ab) = ACCENT;

        // ---- multi-point markers
        let num_font = g.font(11.0, true, "Segoe UI");
        for (i, p) in st.points.iter().enumerate() {
            let (x, y) = (p.x - st.origin.0, p.y - st.origin.1);
            if i > 0 {
                let q = &st.points[i - 1];
                let pen = CreatePen(PS_DOT, 1, rgb(170, 160, 255)) as HGDIOBJ;
                g.temp.push(pen);
                SelectObject(dc, pen);
                SetBkMode(dc, TRANSPARENT as _);
                g.line(q.x - st.origin.0, q.y - st.origin.1, x, y);
            }
            let r = g.s(11.0);
            let fill = g.brush(rgb(ar, ag, ab));
            let border = g.pen(rgb(255, 255, 255), g.s(2.0).max(1));
            SelectObject(dc, fill);
            SelectObject(dc, border);
            Ellipse(dc, x - r, y - r, x + r, y + r);
            g.text(&(i + 1).to_string(), RECT { left: x - r, top: y - r, right: x + r, bottom: y + r }, rgb(255, 255, 255), num_font, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }

        // ---- region
        if let (Mode::Region, Some((sx, sy))) = (st.mode, st.region_start) {
            let (x1, y1) = (sx - st.origin.0, sy - st.origin.1);
            let r = RECT { left: x1.min(cx), top: y1.min(cy), right: x1.max(cx) + 1, bottom: y1.max(cy) + 1 };
            BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, st.shot_dc, r.left, r.top, SRCCOPY);
            let pen = g.pen(rgb(ar, ag, ab), g.s(1.5).max(1));
            SelectObject(dc, pen);
            SelectObject(dc, GetStockObject(NULL_BRUSH));
            Rectangle(dc, r.left, r.top, r.right, r.bottom);
            let f = g.font(11.0, false, "Consolas");
            let label = format!("{} × {}", r.right - r.left, r.bottom - r.top);
            let tw = g.text_width(&label, f) + g.s(14.0);
            let lr = RECT { left: r.left, top: r.top - g.s(24.0), right: r.left + tw, bottom: r.top - g.s(4.0) };
            g.round_rect(lr, g.s(8.0), rgb(pr, pg, pb), rgb(br, bg, bb));
            g.text(&label, lr, rgb(230, 232, 240), f, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }

        // ---- crosshair
        let gap = g.s(10.0);
        let pen = g.pen(rgb(205, 210, 228), 1);
        SelectObject(dc, pen);
        g.line(0, cy, cx - gap, cy);
        g.line(cx + gap + 1, cy, w, cy);
        g.line(cx, 0, cx, cy - gap);
        g.line(cx, cy + gap + 1, cx, h);
        // the target pixel itself stays visible inside a small red frame
        BitBlt(dc, cx - 2, cy - 2, 5, 5, st.shot_dc, cx - 2, cy - 2, SRCCOPY);
        let red = g.pen(rgb(255, 84, 112), 1);
        SelectObject(dc, red);
        SelectObject(dc, GetStockObject(NULL_BRUSH));
        Rectangle(dc, cx - 3, cy - 3, cx + 4, cy + 4);

        // ---- magnifier
        let cell = g.s(9.0).max(6);
        let n = 2 * ZOOM_R + 1;
        let size = cell * n;
        let pad = g.s(8.0);
        let info_h = g.s(44.0);
        let (pw, ph) = (size + 2 * pad, size + 2 * pad + info_h);
        let off = g.s(26.0);
        let mut mx = cx + off;
        let mut my = cy + off;
        if mx + pw > mr.right {
            mx = cx - off - pw;
        }
        if my + ph > mr.bottom {
            my = cy - off - ph;
        }
        g.round_rect(RECT { left: mx, top: my, right: mx + pw, bottom: my + ph }, g.s(14.0), rgb(pr, pg, pb), rgb(br, bg, bb));
        SetStretchBltMode(dc, COLORONCOLOR);
        StretchBlt(dc, mx + pad, my + pad, size, size, st.shot_dc, cx - ZOOM_R, cy - ZOOM_R, n, n, SRCCOPY);
        // faint pixel grid
        let grid = g.pen(rgb(40, 44, 58), 1);
        SelectObject(dc, grid);
        for i in 1..n {
            g.line(mx + pad + i * cell, my + pad, mx + pad + i * cell, my + pad + size);
            g.line(mx + pad, my + pad + i * cell, mx + pad + size, my + pad + i * cell);
        }
        let hl = g.pen(rgb(255, 84, 112), g.s(2.0).max(2));
        SelectObject(dc, hl);
        SelectObject(dc, GetStockObject(NULL_BRUSH));
        let c0x = mx + pad + ZOOM_R * cell;
        let c0y = my + pad + ZOOM_R * cell;
        Rectangle(dc, c0x, c0y, c0x + cell + 1, c0y + cell + 1);
        // colour + coordinates
        let col = color_at(st, px, py);
        let sw = g.s(22.0);
        let iy = my + pad + size + g.s(10.0);
        g.round_rect(RECT { left: mx + pad, top: iy, right: mx + pad + sw, bottom: iy + sw }, g.s(6.0), rgb(col.0, col.1, col.2), rgb(255, 255, 255));
        let mono = g.font(12.0, true, "Consolas");
        let mono2 = g.font(11.0, false, "Consolas");
        let tx = mx + pad + sw + g.s(10.0);
        g.text(&format!("{px}, {py}"), RECT { left: tx, top: iy - g.s(3.0), right: mx + pw - pad, bottom: iy + g.s(12.0) }, rgb(240, 242, 248), mono, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        g.text(&win::hex(col).to_uppercase(), RECT { left: tx, top: iy + g.s(11.0), right: mx + pw - pad, bottom: iy + g.s(26.0) }, rgb(150, 156, 176), mono2, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        if st.mode == Mode::Points {
            let label = format!("#{}", st.points.len() + 1);
            g.text(&label, RECT { left: tx, top: iy, right: mx + pw - pad, bottom: iy + sw }, rgb(ar, ag, ab), mono, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        }

        // ---- banner (top centre of the monitor under the cursor)
        let help = match st.mode {
            Mode::Point => "Click to pick   ·   Arrows nudge 1 px (Shift 10)   ·   Enter / Space pick   ·   Esc cancel",
            Mode::Points => "Click points in order   ·   Backspace undo   ·   Enter / right-click done   ·   Esc cancel",
            Mode::Region => "Drag to select a region   ·   Esc cancel",
        };
        let title_font = g.font(13.0, true, "Segoe UI");
        let help_font = g.font(12.0, false, "Segoe UI");
        let title = if st.hint.is_empty() {
            match st.mode {
                Mode::Point => "Pick a position",
                Mode::Points => "Pick points",
                Mode::Region => "Select a region",
            }
            .to_string()
        } else {
            st.hint.clone()
        };
        let bw = g.text_width(help, help_font).max(g.text_width(&title, title_font)) + g.s(48.0);
        let bh = g.s(58.0);
        let bx = (mr.left + mr.right - bw) / 2;
        let by = mr.top + g.s(22.0);
        g.round_rect(RECT { left: bx, top: by, right: bx + bw, bottom: by + bh }, g.s(16.0), rgb(pr, pg, pb), rgb(br, bg, bb));
        let dot = g.brush(rgb(ar, ag, ab));
        SelectObject(dc, dot);
        SelectObject(dc, GetStockObject(NULL_PEN));
        let tw = g.text_width(&title, title_font);
        let dot_x = bx + (bw - tw) / 2 - g.s(14.0);
        Ellipse(dc, dot_x, by + g.s(14.0), dot_x + g.s(8.0), by + g.s(22.0));
        g.text(&title, RECT { left: bx, top: by + g.s(7.0), right: bx + bw, bottom: by + g.s(29.0) }, rgb(244, 245, 250), title_font, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        g.text(help, RECT { left: bx, top: by + g.s(29.0), right: bx + bw, bottom: by + g.s(51.0) }, rgb(150, 156, 176), help_font, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        drop(g);
        BitBlt(hdc, 0, 0, w, h, dc, 0, 0, SRCCOPY);
    });
    EndPaint(hwnd, &ps);
}
