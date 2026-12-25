//! Tiny zero-dependency 32-bit DIB software rasterizer with SDF anti-aliasing.
//! Gives crisp rounded cards, toggles, pills, and slider knobs with ZERO GDI+/GPU overhead.

use std::ffi::c_void;
use std::mem;
use std::ptr;

use crate::win32::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, DrawTextW, SelectObject,
    SetBkMode, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, HBITMAP, HDC, HFONT, HGDIOBJ, INT,
    RECT, RGBQUAD,
};

const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const SRCCOPY: u32 = 0x00CC_0020;
const TRANSPARENT: INT = 1;

pub const DT_LEFT: u32 = 0x0000_0000;
pub const DT_CENTER: u32 = 0x0000_0001;
pub const DT_RIGHT: u32 = 0x0000_0002;
pub const DT_VCENTER: u32 = 0x0000_0004;
pub const DT_WORDBREAK: u32 = 0x0000_0010;
pub const DT_SINGLELINE: u32 = 0x0000_0020;
pub const DT_NOPREFIX: u32 = 0x0000_0800;
pub const DT_END_ELLIPSIS: u32 = 0x0000_8000;

/// RGB color as 0x00RRGGBB (matches top-down 32-bit DIB pixel format directly).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u32);

impl Color {
    pub const fn hex(v: u32) -> Self {
        Self(v & 0x00FF_FFFF)
    }

    pub const fn r(self) -> f32 {
        ((self.0 >> 16) & 0xFF) as f32
    }

    pub const fn g(self) -> f32 {
        ((self.0 >> 8) & 0xFF) as f32
    }

    pub const fn b(self) -> f32 {
        (self.0 & 0xFF) as f32
    }

    pub const fn to_colorref(self) -> u32 {
        let r = (self.0 >> 16) & 0xFF;
        let g = (self.0 >> 8) & 0xFF;
        let b = self.0 & 0xFF;
        r | (g << 8) | (b << 16)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    #[inline]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    #[inline]
    pub fn to_win_rect(self) -> RECT {
        RECT {
            left: self.x.round() as i32,
            top: self.y.round() as i32,
            right: (self.x + self.w).round() as i32,
            bottom: (self.y + self.h).round() as i32,
        }
    }
}

#[inline]
fn blend_pixel(dst: u32, src: Color, alpha: f32) -> u32 {
    if alpha <= 0.002 {
        return dst;
    }
    if alpha >= 0.998 {
        return src.0;
    }
    let inv = 1.0 - alpha;
    let dr = ((dst >> 16) & 0xFF) as f32;
    let dg = ((dst >> 8) & 0xFF) as f32;
    let db = (dst & 0xFF) as f32;
    let r = (src.r() * alpha + dr * inv).round().clamp(0.0, 255.0) as u32;
    let g = (src.g() * alpha + dg * inv).round().clamp(0.0, 255.0) as u32;
    let b = (src.b() * alpha + db * inv).round().clamp(0.0, 255.0) as u32;
    (r << 16) | (g << 8) | b
}

#[inline]
fn rounded_rect_sdf(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, radius: f32) -> f32 {
    let r = radius.min(hw).min(hh).max(0.0);
    let qx = (px - cx).abs() - (hw - r);
    let qy = (py - cy).abs() - (hh - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

/// Reusable double-buffer DIB surface for flicker-free rendering.
pub struct Canvas {
    hdc: HDC,
    bitmap: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u32,
    pub width: i32,
    pub height: i32,
}

impl Canvas {
    pub fn new(target_hdc: HDC, width: i32, height: i32) -> Option<Self> {
        let w = width.max(1);
        let h = height.max(1);
        unsafe {
            let mem_dc = CreateCompatibleDC(target_hdc);
            if mem_dc.is_null() {
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [RGBQUAD {
                    rgbBlue: 0,
                    rgbGreen: 0,
                    rgbRed: 0,
                    rgbReserved: 0,
                }],
            };
            let mut raw_bits: *mut c_void = ptr::null_mut();
            let hbm = CreateDIBSection(
                mem_dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut raw_bits,
                ptr::null_mut(),
                0,
            );
            if hbm.is_null() || raw_bits.is_null() {
                if !hbm.is_null() {
                    DeleteObject(hbm);
                }
                DeleteDC(mem_dc);
                return None;
            }
            let old = SelectObject(mem_dc, hbm);
            SetBkMode(mem_dc, TRANSPARENT);
            Some(Self {
                hdc: mem_dc,
                bitmap: hbm,
                old_obj: old,
                bits: raw_bits as *mut u32,
                width: w,
                height: h,
            })
        }
    }

    pub fn ensure_size(&mut self, target_hdc: HDC, width: i32, height: i32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.width == w && self.height == h {
            return;
        }
        if let Some(new_canvas) = Self::new(target_hdc, w, h) {
            *self = new_canvas;
        }
    }

    #[inline]
    fn pixels_mut(&mut self) -> &mut [u32] {
        let len = (self.width * self.height) as usize;
        unsafe { std::slice::from_raw_parts_mut(self.bits, len) }
    }

    pub fn clear(&mut self, color: Color) {
        self.pixels_mut().fill(color.0);
    }

    pub fn fill_round_rect(&mut self, r: RectF, radius: f32, fill: Color) {
        let x0 = (r.x.floor() as i32 - 1).max(0);
        let y0 = (r.y.floor() as i32 - 1).max(0);
        let x1 = ((r.x + r.w).ceil() as i32 + 1).min(self.width);
        let y1 = ((r.y + r.h).ceil() as i32 + 1).min(self.height);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5;
        let hw = r.w * 0.5;
        let hh = r.h * 0.5;
        let rad = radius.min(hw).min(hh).max(0.0);
        let inner_x0 = ((r.x + rad).ceil() as i32).max(x0);
        let inner_x1 = ((r.x + r.w - rad).floor() as i32).min(x1);
        let inner_y0 = ((r.y + 1.0).ceil() as i32).max(y0);
        let inner_y1 = ((r.y + r.h - 1.0).floor() as i32).min(y1);
        let corner_y_top = (r.y + rad).ceil() as i32;
        let corner_y_bot = (r.y + r.h - rad).floor() as i32;
        let stride = self.width as usize;
        let px = self.pixels_mut();

        for y in y0..y1 {
            let fy = y as f32 + 0.5;
            let row = y as usize * stride;
            let flat_band = y >= corner_y_top && y < corner_y_bot;
            if flat_band && y >= inner_y0 && y < inner_y1 {
                let fx0 = (r.x + 1.0).ceil() as i32;
                let fx1 = (r.x + r.w - 1.0).floor() as i32;
                if fx0 < fx1 {
                    let s0 = fx0.max(x0) as usize;
                    let s1 = fx1.min(x1) as usize;
                    px[row + s0..row + s1].fill(fill.0);
                    for x in x0..s0 as i32 {
                        let d = rounded_rect_sdf(x as f32 + 0.5, fy, cx, cy, hw, hh, rad);
                        if d < 0.75 {
                            px[row + x as usize] = blend_pixel(px[row + x as usize], fill, (0.5 - d).clamp(0.0, 1.0));
                        }
                    }
                    for x in s1 as i32..x1 {
                        let d = rounded_rect_sdf(x as f32 + 0.5, fy, cx, cy, hw, hh, rad);
                        if d < 0.75 {
                            px[row + x as usize] = blend_pixel(px[row + x as usize], fill, (0.5 - d).clamp(0.0, 1.0));
                        }
                    }
                    continue;
                }
            }
            if y >= inner_y0 && y < inner_y1 && inner_x0 < inner_x1 {
                let s0 = inner_x0 as usize;
                let s1 = inner_x1 as usize;
                px[row + s0..row + s1].fill(fill.0);
                for x in x0..inner_x0 {
                    let d = rounded_rect_sdf(x as f32 + 0.5, fy, cx, cy, hw, hh, rad);
                    if d < 0.75 {
                        px[row + x as usize] = blend_pixel(px[row + x as usize], fill, (0.5 - d).clamp(0.0, 1.0));
                    }
                }
                for x in inner_x1..x1 {
                    let d = rounded_rect_sdf(x as f32 + 0.5, fy, cx, cy, hw, hh, rad);
                    if d < 0.75 {
                        px[row + x as usize] = blend_pixel(px[row + x as usize], fill, (0.5 - d).clamp(0.0, 1.0));
                    }
                }
            } else {
                for x in x0..x1 {
                    let d = rounded_rect_sdf(x as f32 + 0.5, fy, cx, cy, hw, hh, rad);
                    if d < 0.75 {
                        px[row + x as usize] = blend_pixel(px[row + x as usize], fill, (0.5 - d).clamp(0.0, 1.0));
                    }
                }
            }
        }
    }

    pub fn card(&mut self, r: RectF, radius: f32, fill: Color, border: Color, border_w: f32) {
        let x0 = (r.x.floor() as i32 - 1).max(0);
        let y0 = (r.y.floor() as i32 - 1).max(0);
        let x1 = ((r.x + r.w).ceil() as i32 + 1).min(self.width);
        let y1 = ((r.y + r.h).ceil() as i32 + 1).min(self.height);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5;
        let hw = r.w * 0.5;
        let hh = r.h * 0.5;
        let rad = radius.min(hw).min(hh).max(0.0);
        let inset = border_w + 1.0;
        let inner_y0 = (r.y + inset).ceil() as i32;
        let inner_y1 = (r.y + r.h - inset).floor() as i32;
        let corner_y_top = (r.y + rad + border_w).ceil() as i32;
        let corner_y_bot = (r.y + r.h - rad - border_w).floor() as i32;
        let side_x0 = (r.x + inset).ceil() as i32;
        let side_x1 = (r.x + r.w - inset).floor() as i32;
        let corner_x0 = (r.x + rad + border_w).ceil() as i32;
        let corner_x1 = (r.x + r.w - rad - border_w).floor() as i32;
        let stride = self.width as usize;
        let px = self.pixels_mut();

        for y in y0..y1 {
            let fy = y as f32 + 0.5;
            let row = y as usize * stride;
            let (fx0, fx1) = if y >= corner_y_top && y < corner_y_bot {
                (side_x0, side_x1)
            } else if y >= inner_y0 && y < inner_y1 {
                (corner_x0, corner_x1)
            } else {
                (x1, x0)
            };

            if fx0 < fx1 {
                let s0 = fx0.max(x0) as usize;
                let s1 = fx1.min(x1) as usize;
                px[row + s0..row + s1].fill(fill.0);
                for x in x0..s0 as i32 {
                    let d = rounded_rect_sdf(x as f32 + 0.5, fy, cx, cy, hw, hh, rad);
                    if d < 0.75 {
                        let outer_a = (0.5 - d).clamp(0.0, 1.0);
                        let idx = row + x as usize;
                        if border_w <= 0.0 || d < -border_w - 0.5 {
                            px[idx] = blend_pixel(px[idx], fill, outer_a);
                        } else {
                            let inner_t = (-d - border_w + 0.5).clamp(0.0, 1.0);
                            px[idx] = blend_pixel(px[idx], Color(blend_pixel(border.0, fill, inner_t)), outer_a);
                        }
                    }
                }
                for x in s1 as i32..x1 {
                    let d = rounded_rect_sdf(x as f32 + 0.5, fy, cx, cy, hw, hh, rad);
                    if d < 0.75 {
                        let outer_a = (0.5 - d).clamp(0.0, 1.0);
                        let idx = row + x as usize;
                        if border_w <= 0.0 || d < -border_w - 0.5 {
                            px[idx] = blend_pixel(px[idx], fill, outer_a);
                        } else {
                            let inner_t = (-d - border_w + 0.5).clamp(0.0, 1.0);
                            px[idx] = blend_pixel(px[idx], Color(blend_pixel(border.0, fill, inner_t)), outer_a);
                        }
                    }
                }
            } else {
                for x in x0..x1 {
                    let d = rounded_rect_sdf(x as f32 + 0.5, fy, cx, cy, hw, hh, rad);
                    if d < 0.75 {
                        let outer_a = (0.5 - d).clamp(0.0, 1.0);
                        let idx = row + x as usize;
                        if border_w <= 0.0 || d < -border_w - 0.5 {
                            px[idx] = blend_pixel(px[idx], fill, outer_a);
                        } else {
                            let inner_t = (-d - border_w + 0.5).clamp(0.0, 1.0);
                            px[idx] = blend_pixel(px[idx], Color(blend_pixel(border.0, fill, inner_t)), outer_a);
                        }
                    }
                }
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, fill: Color) {
        let x0 = ((cx - radius).floor() as i32 - 1).max(0);
        let y0 = ((cy - radius).floor() as i32 - 1).max(0);
        let x1 = ((cx + radius).ceil() as i32 + 1).min(self.width);
        let y1 = ((cy + radius).ceil() as i32 + 1).min(self.height);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let stride = self.width as usize;
        let px = self.pixels_mut();

        for y in y0..y1 {
            let dy = (y as f32 + 0.5) - cy;
            let row = y as usize * stride;
            for x in x0..x1 {
                let dx = (x as f32 + 0.5) - cx;
                let d = (dx * dx + dy * dy).sqrt() - radius;
                if d < 0.75 {
                    let a = (0.5 - d).clamp(0.0, 1.0);
                    px[row + x as usize] = blend_pixel(px[row + x as usize], fill, a);
                }
            }
        }
    }

    pub fn circle_bordered(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        fill: Color,
        border: Color,
        border_w: f32,
    ) {
        self.fill_circle(cx, cy, radius, border);
        self.fill_circle(cx, cy, (radius - border_w).max(0.0), fill);
    }

    pub fn draw_text(&mut self, text: &str, r: RectF, font: HFONT, color: Color, flags: u32) {
        if text.is_empty() || font.is_null() {
            return;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut rc = r.to_win_rect();
        unsafe {
            let prev_font = SelectObject(self.hdc, font);
            SetTextColor(self.hdc, color.to_colorref());
            DrawTextW(
                self.hdc,
                wide.as_ptr(),
                wide.len() as INT,
                &mut rc,
                flags | DT_NOPREFIX,
            );
            SelectObject(self.hdc, prev_font);
        }
    }

    pub fn present(&self, target_hdc: HDC) {
        unsafe {
            BitBlt(target_hdc, 0, 0, self.width, self.height, self.hdc, 0, 0, SRCCOPY);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            if !self.old_obj.is_null() {
                SelectObject(self.hdc, self.old_obj);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.hdc.is_null() {
                DeleteDC(self.hdc);
            }
        }
    }
}
