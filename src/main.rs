// DSSnip 2.0 - one-shot screen snip in Rust.
// Run -> fullscreen overlay -> drag select -> clipboard + PNG -> exit.
// No hooks, no tray, no scheduled task, no autostart, no resident process.
#![windows_subsystem = "windows"]
#![allow(dead_code)]

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::slice;

type HWND = *mut c_void;
type HDC = *mut c_void;
type HINSTANCE = *mut c_void;
type HGDIOBJ = *mut c_void;
type HGLOBAL = *mut c_void;
type HMENU = *mut c_void;
type LRESULT = isize;
type WPARAM = usize;
type LPARAM = isize;

const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONDOWN: u32 = 0x0204;
const VK_ESCAPE: WPARAM = 0x1B;
const SRCCOPY: u32 = 0x00CC0020;
const CAPTUREBLT: u32 = 0x40000000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const SW_SHOW: i32 = 5;
const CF_DIB: u32 = 8;
const GMEM_MOVEABLE: u32 = 0x0002;
const DT_CENTER: u32 = 0x01;
const DT_VCENTER: u32 = 0x04;
const DT_SINGLELINE: u32 = 0x20;
const DT_CALCRECT: u32 = 0x0400;
const SM_XVIRTUALSCREEN: i32 = 76;
const SM_YVIRTUALSCREEN: i32 = 77;
const SM_CXVIRTUALSCREEN: i32 = 78;
const SM_CYVIRTUALSCREEN: i32 = 79;
const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_CROSS: *const u16 = 32515 as *const u16;

#[repr(C)]
#[derive(Clone, Copy)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    w_param: WPARAM,
    l_param: LPARAM,
    time: u32,
    pt: POINT,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    erase: i32,
    paint: RECT,
    restore: i32,
    inc_update: i32,
    reserved: [u8; 32],
}

type WNDPROC = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
struct WNDCLASSW {
    style: u32,
    proc_: Option<WNDPROC>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: HINSTANCE,
    icon: HGDIOBJ,
    cursor: HGDIOBJ,
    background: HGDIOBJ,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
struct BITMAPINFOHEADER {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_ppm: i32,
    y_ppm: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct SYSTEMTIME {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[repr(C)]
struct GUID {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

const FOLDERID_PICTURES: GUID = GUID {
    d1: 0x33E28130,
    d2: 0x4E1E,
    d3: 0x4676,
    d4: [0x83, 0x5A, 0x98, 0x39, 0x5C, 0x3B, 0xC3, 0xBB],
};

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WNDCLASSW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
    fn UpdateWindow(hwnd: HWND) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn SetFocus(hwnd: HWND) -> HWND;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const MSG) -> i32;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, dc: HDC) -> i32;
    fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> i32;
    fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: i32) -> i32;
    fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn LoadCursorW(instance: HINSTANCE, name: *const u16) -> HGDIOBJ;
    fn SetCursor(cursor: HGDIOBJ) -> HGDIOBJ;
    fn SetCapture(hwnd: HWND) -> HWND;
    fn ReleaseCapture() -> i32;
    fn OpenClipboard(hwnd: HWND) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, data: *mut c_void) -> *mut c_void;
    fn CloseClipboard() -> i32;
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
    fn SetTimer(hwnd: HWND, id: usize, timeout: u32, proc_: *mut c_void) -> usize;
    fn DrawTextW(dc: HDC, text: *const u16, len: i32, rect: *mut RECT, format: u32) -> i32;
    fn FillRect(dc: HDC, rect: *const RECT, brush: HGDIOBJ) -> i32;
    fn SetTextColor(dc: HDC, color: u32) -> u32;
    fn SetBkMode(dc: HDC, mode: i32) -> i32;
    fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, flags: u32) -> i32;
    fn SetProcessDpiAwarenessContext(ctx: isize) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: HDC) -> HDC;
    fn DeleteDC(dc: HDC) -> i32;
    fn CreateDIBSection(
        dc: HDC,
        bmi: *const BITMAPINFOHEADER,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> HGDIOBJ;
    fn SelectObject(dc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    fn BitBlt(dst: HDC, x: i32, y: i32, w: i32, h: i32, src: HDC, sx: i32, sy: i32, rop: u32) -> i32;
    fn DeleteObject(obj: HGDIOBJ) -> i32;
    fn CreatePen(style: i32, width: i32, color: u32) -> HGDIOBJ;
    fn CreateSolidBrush(color: u32) -> HGDIOBJ;
    fn GetStockObject(index: i32) -> HGDIOBJ;
    fn Rectangle(dc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face_name: *const u16,
    ) -> HGDIOBJ;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    fn GlobalAlloc(flags: u32, bytes: usize) -> HGLOBAL;
    fn GlobalLock(mem: HGLOBAL) -> *mut c_void;
    fn GlobalUnlock(mem: HGLOBAL) -> i32;
    fn GlobalFree(mem: HGLOBAL) -> HGLOBAL;
    fn GetLocalTime(st: *mut SYSTEMTIME);
    fn CreateMutexW(attrs: *mut c_void, owner: i32, name: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetKnownFolderPath(id: *const GUID, flags: u32, token: *mut c_void, path: *mut *mut u16) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemFree(p: *mut c_void);
}

struct Dib {
    dc: HDC,
    bmp: HGDIOBJ,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl Dib {
    fn new(w: i32, h: i32) -> Option<Dib> {
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let header = BITMAPINFOHEADER {
                size: 40,
                width: w,
                height: -h, // negative = top-down rows
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_ppm: 0,
                y_ppm: 0,
                clr_used: 0,
                clr_important: 0,
            };
            let mut bits: *mut c_void = null_mut();
            let bmp = CreateDIBSection(dc, &header, 0, &mut bits, null_mut(), 0);
            ReleaseDC(null_mut(), screen);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            Some(Dib { dc, bmp, old, bits: bits as *mut u32, w, h })
        }
    }

    fn capture(x: i32, y: i32, w: i32, h: i32) -> Option<Dib> {
        unsafe {
            let dib = Dib::new(w, h)?;
            let screen = GetDC(null_mut());
            let ok = BitBlt(dib.dc, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT);
            ReleaseDC(null_mut(), screen);
            if ok == 0 { None } else { Some(dib) }
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

struct Overlay {
    shot: Dib,
    dim: Dib,
    frame: Dib,
    start: (i32, i32),
    cur: (i32, i32),
    dragging: bool,
    has_sel: bool,
    sel: (i32, i32, i32, i32),
    composed: Option<(i32, i32, i32, i32)>,
    hint: Option<RECT>,
    font: HGDIOBJ,
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.font) };
    }
}

thread_local! {
    static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) };
    static TOAST_TEXT: RefCell<String> = const { RefCell::new(String::new()) };
}

fn wstr(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}

fn unpack(lp: LPARAM) -> (i32, i32) {
    let v = lp as usize;
    ((v & 0xFFFF) as u16 as i16 as i32, ((v >> 16) & 0xFFFF) as u16 as i16 as i32)
}

unsafe fn create_font() -> HGDIOBJ {
    let face = wstr("Microsoft YaHei UI");
    CreateFontW(-13, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr())
}

fn selection_rect(
    has_sel: bool,
    dragging: bool,
    start: (i32, i32),
    cur: (i32, i32),
    sel: (i32, i32, i32, i32),
    bound_w: i32,
    bound_h: i32,
) -> Option<(i32, i32, i32, i32)> {
    if !has_sel {
        return None;
    }
    if !dragging {
        return Some(sel);
    }
    let x1 = start.0.min(cur.0).clamp(0, bound_w);
    let y1 = start.1.min(cur.1).clamp(0, bound_h);
    let x2 = start.0.max(cur.0).clamp(0, bound_w);
    let y2 = start.1.max(cur.1).clamp(0, bound_h);
    Some((x1, y1, x2 - x1, y2 - y1))
}

fn current_rect(st: &Overlay) -> Option<(i32, i32, i32, i32)> {
    selection_rect(st.has_sel, st.dragging, st.start, st.cur, st.sel, st.shot.w, st.shot.h)
}

/// Selection plus its 2px border and the size badge (drawn above, or below near the top edge).
fn sel_bounds(s: (i32, i32, i32, i32)) -> RECT {
    RECT {
        left: s.0 - 4,
        top: s.1 - 48,
        right: s.0 + s.2 + 4,
        bottom: s.1 + s.3 + 48,
    }
}

fn union(acc: Option<RECT>, r: RECT) -> Option<RECT> {
    Some(match acc {
        None => r,
        Some(p) => RECT {
            left: p.left.min(r.left),
            top: p.top.min(r.top),
            right: p.right.max(r.right),
            bottom: p.bottom.max(r.bottom),
        },
    })
}

/// Invalidate everything that may differ between the last composed frame and the current state.
/// The actual composition happens once per WM_PAINT, so a burst of mouse moves coalesces.
fn invalidate_state(hwnd: HWND, st: &Overlay) {
    let mut u: Option<RECT> = None;
    for s in [st.composed, current_rect(st)].into_iter().flatten() {
        u = union(u, sel_bounds(s));
    }
    if st.has_sel {
        if let Some(h) = st.hint {
            u = union(u, h);
        }
    }
    if let Some(r) = u {
        unsafe { InvalidateRect(hwnd, &r, 0) };
    }
}

unsafe fn badge(dc: HDC, font: HGDIOBJ, screen_w: i32, x: i32, y: i32, w: i32, h: i32) {
    let text = wstr(&format!("{} × {}", w, h));
    let old = SelectObject(dc, font);
    let mut measure = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    DrawTextW(dc, text.as_ptr(), -1, &mut measure, DT_CALCRECT | DT_SINGLELINE);
    let bw = measure.right + 16;
    let bh = measure.bottom + 8;
    let mut bx = x;
    let mut by = y - bh - 6;
    if by < 4 {
        by = y + 6;
    }
    if bx + bw > screen_w - 4 {
        bx = screen_w - bw - 4;
    }
    let box_rc = RECT { left: bx, top: by, right: bx + bw, bottom: by + bh };
    let brush = CreateSolidBrush(rgb(18, 18, 20));
    FillRect(dc, &box_rc, brush);
    DeleteObject(brush);
    SetBkMode(dc, 1);
    SetTextColor(dc, rgb(255, 255, 255));
    let mut text_rc = RECT { left: bx + 8, top: by + 3, right: bx + bw, bottom: by + bh };
    DrawTextW(dc, text.as_ptr(), -1, &mut text_rc, DT_SINGLELINE);
    SelectObject(dc, old);
}

unsafe fn draw_hint(dc: HDC, font: HGDIOBJ, screen_w: i32) -> RECT {
    let text = wstr("拖动选取区域　·　Esc 取消");
    let old = SelectObject(dc, font);
    let mut measure = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    DrawTextW(dc, text.as_ptr(), -1, &mut measure, DT_CALCRECT | DT_SINGLELINE);
    let bw = measure.right + 28;
    let bh = measure.bottom + 12;
    let bx = (screen_w - bw) / 2;
    let by = 56;
    let box_rc = RECT { left: bx, top: by, right: bx + bw, bottom: by + bh };
    let brush = CreateSolidBrush(rgb(20, 20, 22));
    FillRect(dc, &box_rc, brush);
    DeleteObject(brush);
    SetBkMode(dc, 1);
    SetTextColor(dc, rgb(255, 255, 255));
    let mut text_rc = RECT { left: bx + 14, top: by + 6, right: bx + bw, bottom: by + bh };
    DrawTextW(dc, text.as_ptr(), -1, &mut text_rc, DT_SINGLELINE);
    SelectObject(dc, old);
    box_rc
}

unsafe fn paint_overlay(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    OVERLAY.with(|cell| {
        let mut b = cell.borrow_mut();
        let Some(st) = b.as_mut() else { return };
        let target = current_rect(st);
        let hint = if st.has_sel { st.hint.take() } else { None };
        // Recompose only the region that differs from the back buffer, then present atomically.
        let mut u: Option<RECT> = None;
        for s in [st.composed, target].into_iter().flatten() {
            u = union(u, sel_bounds(s));
        }
        if let Some(h) = hint {
            u = union(u, h);
        }
        if let Some(u) = u {
            BitBlt(
                st.frame.dc,
                u.left,
                u.top,
                u.right - u.left,
                u.bottom - u.top,
                st.dim.dc,
                u.left,
                u.top,
                SRCCOPY,
            );
            if let Some((x, y, w, h)) = target.filter(|&(_, _, w, h)| w > 0 && h > 0) {
                BitBlt(st.frame.dc, x, y, w, h, st.shot.dc, x, y, SRCCOPY);
                let pen = CreatePen(0, 2, rgb(0x4D, 0x6B, 0xFE));
                let old_pen = SelectObject(st.frame.dc, pen);
                let old_brush = SelectObject(st.frame.dc, GetStockObject(5)); // NULL_BRUSH
                Rectangle(st.frame.dc, x, y, x + w, y + h);
                SelectObject(st.frame.dc, old_brush);
                SelectObject(st.frame.dc, old_pen);
                DeleteObject(pen);
                badge(st.frame.dc, st.font, st.shot.w, x, y, w, h);
            }
        }
        st.composed = target;
        let rc = ps.paint;
        if rc.right > rc.left && rc.bottom > rc.top {
            BitBlt(
                dc,
                rc.left,
                rc.top,
                rc.right - rc.left,
                rc.bottom - rc.top,
                st.frame.dc,
                rc.left,
                rc.top,
                SRCCOPY,
            );
        }
    });
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint_overlay(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_LBUTTONDOWN => {
            let (x, y) = unpack(lp);
            OVERLAY.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.start = (x.clamp(0, st.shot.w), y.clamp(0, st.shot.h));
                    st.cur = st.start;
                    st.dragging = true;
                    st.has_sel = true;
                    invalidate_state(hwnd, st);
                }
            });
            SetCapture(hwnd);
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = unpack(lp);
            OVERLAY.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if st.dragging {
                        st.cur = (x.clamp(0, st.shot.w), y.clamp(0, st.shot.h));
                        invalidate_state(hwnd, st);
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            let dragging = OVERLAY.with(|c| c.borrow().as_ref().is_some_and(|s| s.dragging));
            if !dragging {
                return 0;
            }
            let sel = OVERLAY.with(|cell| {
                let mut b = cell.borrow_mut();
                let st = b.as_mut()?;
                let r = current_rect(st)?;
                st.dragging = false;
                st.sel = r;
                Some(r)
            });
            match sel {
                Some((x, y, w, h)) if w >= 2 && h >= 2 => finish(hwnd, x, y, w, h),
                _ => cancel(hwnd),
            }
            0
        }
        WM_RBUTTONDOWN => {
            cancel(hwnd);
            0
        }
        WM_KEYDOWN => {
            if wp == VK_ESCAPE {
                cancel(hwnd);
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            PostQuitMessage(0);
            0
        }
        WM_DESTROY => {
            OVERLAY.with(|c| c.borrow_mut().take());
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn timestamp() -> String {
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}",
            st.year, st.month, st.day, st.hour, st.minute, st.second
        )
    }
}

fn pictures_dir() -> PathBuf {
    unsafe {
        let mut p: *mut u16 = null_mut();
        if SHGetKnownFolderPath(&FOLDERID_PICTURES, 0, null_mut(), &mut p) == 0 && !p.is_null() {
            let mut len = 0usize;
            while *p.add(len) != 0 {
                len += 1;
            }
            let s = String::from_utf16_lossy(slice::from_raw_parts(p, len));
            CoTaskMemFree(p as *mut c_void);
            return PathBuf::from(s);
        }
    }
    let profile = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    profile.join("Pictures")
}

fn encode_png(pixels: &[u32], w: u32, h: u32) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        let mut data = Vec::with_capacity((w * h * 4) as usize);
        for &px in pixels {
            let [b, g, r, _] = px.to_le_bytes();
            data.extend_from_slice(&[r, g, b, 255]);
        }
        writer.write_image_data(&data).ok()?;
    }
    Some(out)
}

unsafe fn copy_clipboard(pixels: &[u32], w: i32, h: i32, png: Option<&[u8]>) {
    if OpenClipboard(null_mut()) == 0 {
        return;
    }
    EmptyClipboard();
    let stride = w as usize * 4;
    let image_bytes = stride * h as usize;
    let header = BITMAPINFOHEADER {
        size: 40,
        width: w,
        height: h,
        planes: 1,
        bit_count: 32,
        compression: 0,
        size_image: image_bytes as u32,
        x_ppm: 0,
        y_ppm: 0,
        clr_used: 0,
        clr_important: 0,
    };
    let mem = GlobalAlloc(GMEM_MOVEABLE, 40 + image_bytes);
    if !mem.is_null() {
        let dst = GlobalLock(mem) as *mut u8;
        std::ptr::copy_nonoverlapping(&header as *const BITMAPINFOHEADER as *const u8, dst, 40);
        for row in 0..h as usize {
            let src = &pixels[(h as usize - 1 - row) * w as usize..][..w as usize];
            let row_dst = dst.add(40 + row * stride) as *mut u32;
            for (i, &px) in src.iter().enumerate() {
                row_dst.add(i).write_unaligned(px | 0xFF00_0000);
            }
        }
        GlobalUnlock(mem);
        if SetClipboardData(CF_DIB, mem).is_null() {
            GlobalFree(mem);
        }
    }
    if let Some(bytes) = png {
        let name = wstr("PNG");
        let fmt = RegisterClipboardFormatW(name.as_ptr());
        if fmt != 0 {
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if !mem.is_null() {
                let dst = GlobalLock(mem) as *mut u8;
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
                GlobalUnlock(mem);
                if SetClipboardData(fmt, mem).is_null() {
                    GlobalFree(mem);
                }
            }
        }
    }
    CloseClipboard();
}

unsafe fn show_toast(text: &str) {
    TOAST_TEXT.with(|t| *t.borrow_mut() = text.to_string());
    let screen = GetDC(null_mut());
    let font = create_font();
    let old = SelectObject(screen, font);
    let text_w = wstr(text);
    let mut measure = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    DrawTextW(screen, text_w.as_ptr(), -1, &mut measure, DT_CALCRECT | DT_SINGLELINE);
    SelectObject(screen, old);
    DeleteObject(font);
    ReleaseDC(null_mut(), screen);
    let width = measure.right - measure.left + 36;
    let height = measure.bottom - measure.top + 18;
    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    let x = vx + vw - width - 24;
    let y = vy + vh - height - 24;
    let class = wstr("DSSnipToast");
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class.as_ptr(),
        class.as_ptr(),
        WS_POPUP,
        x,
        y,
        width,
        height,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null_mut(),
    );
    if hwnd.is_null() {
        PostQuitMessage(0);
        return;
    }
    ShowWindow(hwnd, SW_SHOW);
    UpdateWindow(hwnd);
    SetTimer(hwnd, 1, 1400, null_mut());
}

unsafe extern "system" fn toast_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            let brush = CreateSolidBrush(rgb(24, 24, 26));
            FillRect(dc, &rc, brush);
            DeleteObject(brush);
            let text = TOAST_TEXT.with(|t| wstr(&t.borrow()));
            let font = create_font();
            let old = SelectObject(dc, font);
            SetBkMode(dc, 1);
            SetTextColor(dc, rgb(255, 255, 255));
            DrawTextW(dc, text.as_ptr(), -1, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            SelectObject(dc, old);
            DeleteObject(font);
            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn cancel(hwnd: HWND) {
    DestroyWindow(hwnd);
    PostQuitMessage(0);
}

unsafe fn finish(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    let pixels: Vec<u32> = OVERLAY.with(|cell| {
        let b = cell.borrow();
        let st = b.as_ref().unwrap();
        let mut out: Vec<u32> = Vec::with_capacity((w * h) as usize);
        for row in y..y + h {
            let base = row as usize * st.shot.w as usize + x as usize;
            let src = slice::from_raw_parts(st.shot.bits.add(base), w as usize);
            out.extend(src.iter().map(|p| *p | 0xFF00_0000));
        }
        out
    });
    let dir = pictures_dir().join("Screenshots");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("Screenshot-{}.png", timestamp()));
    let png = encode_png(&pixels, w as u32, h as u32);
    let saved = match &png {
        Some(bytes) => std::fs::write(&path, bytes).is_ok(),
        None => false,
    };
    copy_clipboard(&pixels, w, h, png.as_deref());
    DestroyWindow(hwnd);
    let text = if saved {
        format!("{} × {}　已复制 · 已保存", w, h)
    } else {
        format!("{} × {}　已复制", w, h)
    };
    show_toast(&text);
}

fn main() {
    unsafe { run() }
}

unsafe fn run() {
    SetProcessDpiAwarenessContext(-4); // PER_MONITOR_AWARE_V2: work in physical pixels
    let mutex_name = wstr("DSSnip.Overlay");
    let _mutex = CreateMutexW(null_mut(), 0, mutex_name.as_ptr());
    if GetLastError() == 183 {
        return; // an overlay is already open
    }
    let instance = GetModuleHandleW(null());
    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    let shot = match Dib::capture(vx, vy, vw, vh) {
        Some(d) => d,
        None => {
            let title = wstr("DSSnip");
            let text = wstr("截屏失败");
            MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), 0x10);
            return;
        }
    };
    let dim = match Dib::new(vw, vh) {
        Some(d) => d,
        None => return,
    };
    {
        let src = slice::from_raw_parts(shot.bits, (vw * vh) as usize);
        let dst = slice::from_raw_parts_mut(dim.bits, (vw * vh) as usize);
        for (d, s) in dst.iter_mut().zip(src) {
            let p = *s;
            let b = ((p & 0xFF) * 159) >> 8;
            let g = (((p >> 8) & 0xFF) * 159) >> 8;
            let r = (((p >> 16) & 0xFF) * 159) >> 8;
            *d = b | (g << 8) | (r << 16);
        }
    }
    let font = create_font();
    let frame = match Dib::new(vw, vh) {
        Some(d) => d,
        None => return,
    };
    BitBlt(frame.dc, 0, 0, vw, vh, dim.dc, 0, 0, SRCCOPY);
    let hint_rc = draw_hint(frame.dc, font, vw);
    OVERLAY.with(|cell| {
        *cell.borrow_mut() = Some(Overlay {
            shot,
            dim,
            frame,
            start: (0, 0),
            cur: (0, 0),
            dragging: false,
            has_sel: false,
            sel: (0, 0, 0, 0),
            composed: None,
            hint: Some(hint_rc),
            font,
        })
    });

    let overlay_class = wstr("DSSnipOverlay");
    let wc = WNDCLASSW {
        style: 0,
        proc_: Some(overlay_proc),
        cls_extra: 0,
        wnd_extra: 0,
        instance,
        icon: null_mut(),
        cursor: LoadCursorW(null_mut(), IDC_CROSS),
        background: null_mut(),
        menu_name: null(),
        class_name: overlay_class.as_ptr(),
    };
    RegisterClassW(&wc);

    let toast_class = wstr("DSSnipToast");
    let wc2 = WNDCLASSW {
        style: 0,
        proc_: Some(toast_proc),
        cls_extra: 0,
        wnd_extra: 0,
        instance,
        icon: null_mut(),
        cursor: LoadCursorW(null_mut(), IDC_ARROW),
        background: null_mut(),
        menu_name: null(),
        class_name: toast_class.as_ptr(),
    };
    RegisterClassW(&wc2);

    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        overlay_class.as_ptr(),
        overlay_class.as_ptr(),
        WS_POPUP,
        vx,
        vy,
        vw,
        vh,
        null_mut(),
        null_mut(),
        instance,
        null_mut(),
    );
    if hwnd.is_null() {
        return;
    }
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    SetFocus(hwnd);
    UpdateWindow(hwnd);
    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_normalizes_drag_direction() {
        let fwd = selection_rect(true, true, (100, 100), (300, 260), (0, 0, 0, 0), 1920, 1080);
        let back = selection_rect(true, true, (300, 260), (100, 100), (0, 0, 0, 0), 1920, 1080);
        assert_eq!(fwd, Some((100, 100, 200, 160)));
        assert_eq!(back, Some((100, 100, 200, 160)));
    }

    #[test]
    fn selection_clamps_to_bounds() {
        assert_eq!(
            selection_rect(true, true, (1900, 1070), (2100, 1200), (0, 0, 0, 0), 1920, 1080),
            Some((1900, 1070, 20, 10))
        );
        assert_eq!(
            selection_rect(true, true, (-50, -50), (100, 100), (0, 0, 0, 0), 1920, 1080),
            Some((0, 0, 100, 100))
        );
    }

    #[test]
    fn selection_fixed_after_release() {
        assert_eq!(
            selection_rect(true, false, (0, 0), (0, 0), (10, 20, 30, 40), 1920, 1080),
            Some((10, 20, 30, 40))
        );
        assert_eq!(selection_rect(false, false, (0, 0), (0, 0), (0, 0, 0, 0), 1920, 1080), None);
    }

    #[test]
    fn small_selection_is_rejected() {
        let (_, _, w, h) = selection_rect(true, true, (50, 50), (51, 51), (0, 0, 0, 0), 1920, 1080).unwrap();
        assert!(w < 2 || h < 2);
        let (_, _, w, h) = selection_rect(true, true, (50, 50), (52, 52), (0, 0, 0, 0), 1920, 1080).unwrap();
        assert!(w >= 2 && h >= 2);
    }

    #[test]
    fn lparam_unpack_is_signed() {
        assert_eq!(unpack(0x00640064), (100, 100));
        assert_eq!(unpack(((260 as isize) << 16) | 300), (300, 260));
        let lp = (((-10i32 as u32 as usize) << 16) | ((-5i32 as u32 as usize) & 0xFFFF)) as isize;
        assert_eq!(unpack(lp), (-5, -10));
    }

    #[test]
    fn dim_blend_scales_channels() {
        let p: u32 = 0x00FF8040; // b=0x40 g=0x80 r=0xFF
        let b = ((p & 0xFF) * 159) >> 8;
        let g = (((p >> 8) & 0xFF) * 159) >> 8;
        let r = (((p >> 16) & 0xFF) * 159) >> 8;
        assert_eq!((b, g, r), (39, 79, 158));
    }

    #[test]
    fn png_roundtrip() {
        let px = [0xFFFF0000u32, 0xFF00FF00, 0xFF0000FF, 0xFFFFFFFF]; // BGRX
        let bytes = encode_png(&px, 2, 2).unwrap();
        let dec = png::Decoder::new(&bytes[..]);
        let mut reader = dec.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (2, 2));
        assert_eq!(&buf[0..4], &[0xFF, 0x00, 0x00, 255]);
        assert_eq!(&buf[4..8], &[0x00, 0xFF, 0x00, 255]);
        assert_eq!(&buf[8..12], &[0x00, 0x00, 0xFF, 255]);
    }
}
