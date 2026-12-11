use crate::{geometry::Rect, geometry::Size};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    Rgb888,
    Bgr888,
    Xrgb8888,
}

impl PixelFormat {
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgb888 | Self::Bgr888 => 3,
            Self::Xrgb8888 => 4,
        }
    }
}

/// Discrete sizes for the original built-in desktop bitmap font.
/// `Compact` keeps the existing 6-by-8 cell used by text editing and DOS;
/// `Display` doubles its 5-by-7 glyph pixels for prominent labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextSize {
    Compact,
    Display,
}

impl TextSize {
    pub const fn scale(self) -> i32 {
        match self {
            Self::Compact => 1,
            Self::Display => 2,
        }
    }

    pub const fn advance(self) -> i32 {
        6 * self.scale()
    }

    pub const fn line_height(self) -> i32 {
        8 * self.scale()
    }
}

/// Returns the pixel width of the widest line rendered at `size`.
pub fn text_width(text: &str, size: TextSize) -> u32 {
    let mut widest = 0u32;
    let mut current = 0u32;
    for character in text.chars() {
        if character == '\n' {
            widest = widest.max(current);
            current = 0;
        } else {
            current = current.saturating_add(size.advance() as u32);
        }
    }
    widest.max(current).saturating_sub(if text.is_empty() {
        0
    } else {
        size.scale() as u32
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderError {
    Empty,
    StrideTooSmall,
    BufferTooSmall,
    SizeOverflow,
}

/// A bounded, borrowed pixel surface. Row stride is in bytes; 32-bit channels
/// are stored as B,G,R,X bytes for Xrgb8888 (little-endian framebuffer order).
pub struct Surface<'a> {
    pixels: &'a mut [u8],
    size: Size,
    stride_bytes: usize,
    format: PixelFormat,
    clip: Rect,
}

impl<'a> Surface<'a> {
    pub fn new(
        pixels: &'a mut [u8],
        width: u32,
        height: u32,
        stride_bytes: usize,
        format: PixelFormat,
    ) -> Result<Self, RenderError> {
        if width == 0 || height == 0 {
            return Err(RenderError::Empty);
        }
        let row = (width as usize)
            .checked_mul(format.bytes_per_pixel())
            .ok_or(RenderError::SizeOverflow)?;
        if stride_bytes < row {
            return Err(RenderError::StrideTooSmall);
        }
        let required = stride_bytes
            .checked_mul(height as usize)
            .ok_or(RenderError::SizeOverflow)?;
        if pixels.len() < required {
            return Err(RenderError::BufferTooSmall);
        }
        Ok(Self {
            pixels,
            size: Size { width, height },
            stride_bytes,
            format,
            clip: Rect::new(0, 0, width, height),
        })
    }

    pub fn size(&self) -> Size {
        self.size
    }
    pub fn stride_bytes(&self) -> usize {
        self.stride_bytes
    }
    pub fn format(&self) -> PixelFormat {
        self.format
    }
    pub fn buffer(&self) -> &[u8] {
        self.pixels
    }

    pub fn set_clip(&mut self, clip: Rect) {
        self.clip = clip
            .intersection(Rect::new(0, 0, self.size.width, self.size.height))
            .unwrap_or(Rect::new(0, 0, 0, 0));
    }
    pub fn reset_clip(&mut self) {
        self.clip = Rect::new(0, 0, self.size.width, self.size.height);
    }

    pub fn clear(&mut self, color: Color) {
        self.fill_rect(Rect::new(0, 0, self.size.width, self.size.height), color);
    }

    pub fn set_pixel(&mut self, x: i32, y: i32, color: Color) {
        self.write_pixel(x, y, color);
    }

    fn write_pixel(&mut self, x: i32, y: i32, color: Color) {
        let point = crate::geometry::Point { x, y };
        if !self.clip.contains(point) {
            return;
        }
        let bpp = self.format.bytes_per_pixel();
        let offset = y as usize * self.stride_bytes + x as usize * bpp;
        match self.format {
            PixelFormat::Rgb888 => {
                self.pixels[offset..offset + 3].copy_from_slice(&[color.r, color.g, color.b])
            }
            PixelFormat::Bgr888 => {
                self.pixels[offset..offset + 3].copy_from_slice(&[color.b, color.g, color.r])
            }
            PixelFormat::Xrgb8888 => {
                self.pixels[offset..offset + 4].copy_from_slice(&[color.b, color.g, color.r, 0])
            }
        }
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        let Some(rect) = rect.intersection(self.clip) else {
            return;
        };
        let bpp = self.format.bytes_per_pixel();
        for y in rect.y as usize..rect.y as usize + rect.height as usize {
            let row = y * self.stride_bytes;
            for x in rect.x as usize..rect.x as usize + rect.width as usize {
                let offset = row + x * bpp;
                match self.format {
                    PixelFormat::Rgb888 => self.pixels[offset..offset + 3]
                        .copy_from_slice(&[color.r, color.g, color.b]),
                    PixelFormat::Bgr888 => self.pixels[offset..offset + 3]
                        .copy_from_slice(&[color.b, color.g, color.r]),
                    PixelFormat::Xrgb8888 => self.pixels[offset..offset + 4]
                        .copy_from_slice(&[color.b, color.g, color.r, 0]),
                }
            }
        }
    }

    pub fn stroke_rect(&mut self, rect: Rect, thickness: u32, color: Color) {
        if rect.is_empty() || thickness == 0 {
            return;
        }
        let t = thickness.min(rect.width).min(rect.height);
        self.fill_rect(Rect::new(rect.x, rect.y, rect.width, t), color);
        let bottom = (rect.y as i64 + rect.height as i64 - t as i64)
            .clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        let right = (rect.x as i64 + rect.width as i64 - t as i64)
            .clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        self.fill_rect(Rect::new(rect.x, bottom, rect.width, t), color);
        self.fill_rect(Rect::new(rect.x, rect.y, t, rect.height), color);
        self.fill_rect(Rect::new(right, rect.y, t, rect.height), color);
    }

    pub fn hline(&mut self, x: i32, y: i32, width: u32, color: Color) {
        self.fill_rect(Rect::new(x, y, width, 1), color);
    }
    pub fn vline(&mut self, x: i32, y: i32, height: u32, color: Color) {
        self.fill_rect(Rect::new(x, y, 1, height), color);
    }

    pub fn blit(&mut self, x: i32, y: i32, source: ImageView<'_>) {
        let target = Rect::new(x, y, source.width, source.height);
        let Some(visible) = target.intersection(self.clip) else {
            return;
        };
        let source_bpp = source.format.bytes_per_pixel();
        for dy in visible.y..visible.y + visible.height as i32 {
            for dx in visible.x..visible.x + visible.width as i32 {
                let sx = (dx as i64 - x as i64) as usize;
                let sy = (dy as i64 - y as i64) as usize;
                let offset = sy * source.stride_bytes + sx * source_bpp;
                let color = match source.format {
                    PixelFormat::Rgb888 => Color::rgb(
                        source.bytes[offset],
                        source.bytes[offset + 1],
                        source.bytes[offset + 2],
                    ),
                    PixelFormat::Bgr888 => Color::rgb(
                        source.bytes[offset + 2],
                        source.bytes[offset + 1],
                        source.bytes[offset],
                    ),
                    PixelFormat::Xrgb8888 => Color::rgb(
                        source.bytes[offset + 2],
                        source.bytes[offset + 1],
                        source.bytes[offset],
                    ),
                };
                self.write_pixel(dx, dy, color);
            }
        }
    }

    pub fn text(&mut self, x: i32, y: i32, text: &str, color: Color) {
        self.text_sized(x, y, text, color, TextSize::Compact);
    }

    pub fn text_sized(&mut self, x: i32, y: i32, text: &str, color: Color, size: TextSize) {
        let scale = size.scale();
        let mut cursor_x = x;
        let mut cursor_y = y;
        for character in text.chars() {
            if character == '\n' {
                cursor_x = x;
                cursor_y = cursor_y.saturating_add(size.line_height());
                continue;
            }
            let character = match character {
                '—' => b'-',
                character if character.is_ascii() => character as u8,
                _ => b'?',
            };
            let rows = glyph(character);
            for (row, bits) in rows.iter().copied().enumerate() {
                for col in 0..5 {
                    if bits & (1 << (4 - col)) != 0 {
                        let px = cursor_x.saturating_add(col as i32 * scale);
                        let py = cursor_y.saturating_add(row as i32 * scale);
                        if scale == 1 {
                            self.write_pixel(px, py, color);
                        } else {
                            self.fill_rect(Rect::new(px, py, scale as u32, scale as u32), color);
                        }
                    }
                }
            }
            cursor_x = cursor_x.saturating_add(size.advance());
        }
    }
}

#[derive(Clone, Copy)]
pub struct ImageView<'a> {
    pub bytes: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub stride_bytes: usize,
    pub format: PixelFormat,
}

impl<'a> ImageView<'a> {
    pub fn new(
        bytes: &'a [u8],
        width: u32,
        height: u32,
        stride_bytes: usize,
        format: PixelFormat,
    ) -> Result<Self, RenderError> {
        if width == 0 || height == 0 {
            return Err(RenderError::Empty);
        }
        let row = (width as usize)
            .checked_mul(format.bytes_per_pixel())
            .ok_or(RenderError::SizeOverflow)?;
        if stride_bytes < row {
            return Err(RenderError::StrideTooSmall);
        }
        let required = stride_bytes
            .checked_mul(height as usize)
            .ok_or(RenderError::SizeOverflow)?;
        if bytes.len() < required {
            return Err(RenderError::BufferTooSmall);
        }
        Ok(Self {
            bytes,
            width,
            height,
            stride_bytes,
            format,
        })
    }
}

fn glyph(character: u8) -> [u8; 7] {
    if character.is_ascii_lowercase() {
        return match character {
            b'a' => [0, 14, 1, 15, 17, 19, 13],
            b'b' => [16, 16, 30, 17, 17, 17, 30],
            b'c' => [0, 14, 17, 16, 16, 17, 14],
            b'd' => [1, 1, 15, 17, 17, 19, 13],
            b'e' => [0, 14, 17, 31, 16, 17, 14],
            b'f' => [6, 8, 30, 8, 8, 8, 8],
            b'g' => [0, 15, 17, 17, 15, 1, 14],
            b'h' => [16, 16, 30, 17, 17, 17, 17],
            b'i' => [4, 0, 12, 4, 4, 4, 14],
            b'j' => [2, 0, 6, 2, 2, 18, 12],
            b'k' => [16, 16, 18, 20, 24, 20, 18],
            b'l' => [12, 4, 4, 4, 4, 4, 14],
            b'm' => [0, 26, 21, 21, 21, 21, 21],
            b'n' => [0, 30, 17, 17, 17, 17, 17],
            b'o' => [0, 14, 17, 17, 17, 17, 14],
            b'p' => [0, 30, 17, 17, 30, 16, 16],
            b'q' => [0, 15, 17, 17, 15, 1, 1],
            b'r' => [0, 22, 25, 16, 16, 16, 16],
            b's' => [0, 15, 16, 14, 1, 1, 30],
            b't' => [8, 8, 30, 8, 8, 9, 6],
            b'u' => [0, 17, 17, 17, 17, 19, 13],
            b'v' => [0, 17, 17, 17, 17, 10, 4],
            b'w' => [0, 17, 17, 21, 21, 21, 10],
            b'x' => [0, 17, 10, 4, 10, 17, 17],
            b'y' => [0, 17, 17, 17, 15, 1, 14],
            b'z' => [0, 31, 2, 4, 8, 16, 31],
            _ => unreachable!(),
        };
    }
    match character.to_ascii_uppercase() {
        b'A' => [14, 17, 17, 31, 17, 17, 17],
        b'B' => [30, 17, 17, 30, 17, 17, 30],
        b'C' => [14, 17, 16, 16, 16, 17, 14],
        b'D' => [30, 17, 17, 17, 17, 17, 30],
        b'E' => [31, 16, 16, 30, 16, 16, 31],
        b'F' => [31, 16, 16, 30, 16, 16, 16],
        b'G' => [14, 17, 16, 23, 17, 17, 15],
        b'H' => [17, 17, 17, 31, 17, 17, 17],
        b'I' => [14, 4, 4, 4, 4, 4, 14],
        b'J' => [7, 2, 2, 2, 18, 18, 12],
        b'K' => [17, 18, 20, 24, 20, 18, 17],
        b'L' => [16, 16, 16, 16, 16, 16, 31],
        b'M' => [17, 27, 21, 21, 17, 17, 17],
        b'N' => [17, 25, 21, 19, 17, 17, 17],
        b'O' => [14, 17, 17, 17, 17, 17, 14],
        b'P' => [30, 17, 17, 30, 16, 16, 16],
        b'Q' => [14, 17, 17, 17, 21, 18, 13],
        b'R' => [30, 17, 17, 30, 20, 18, 17],
        b'S' => [15, 16, 16, 14, 1, 1, 30],
        b'T' => [31, 4, 4, 4, 4, 4, 4],
        b'U' => [17, 17, 17, 17, 17, 17, 14],
        b'V' => [17, 17, 17, 17, 17, 10, 4],
        b'W' => [17, 17, 17, 21, 21, 21, 10],
        b'X' => [17, 17, 10, 4, 10, 17, 17],
        b'Y' => [17, 17, 10, 4, 4, 4, 4],
        b'Z' => [31, 1, 2, 4, 8, 16, 31],
        b'0' => [14, 17, 19, 21, 25, 17, 14],
        b'1' => [4, 12, 4, 4, 4, 4, 14],
        b'2' => [14, 17, 1, 2, 4, 8, 31],
        b'3' => [30, 1, 1, 14, 1, 1, 30],
        b'4' => [2, 6, 10, 18, 31, 2, 2],
        b'5' => [31, 16, 16, 30, 1, 1, 30],
        b'6' => [14, 16, 16, 30, 17, 17, 14],
        b'7' => [31, 1, 2, 4, 8, 8, 8],
        b'8' => [14, 17, 17, 14, 17, 17, 14],
        b'9' => [14, 17, 17, 15, 1, 1, 14],
        b' ' => [0; 7],
        b'.' => [0, 0, 0, 0, 0, 12, 12],
        b',' => [0, 0, 0, 0, 4, 4, 8],
        b':' => [0, 12, 12, 0, 12, 12, 0],
        b'(' => [2, 4, 8, 8, 8, 4, 2],
        b')' => [8, 4, 2, 2, 2, 4, 8],
        b'-' => [0, 0, 0, 31, 0, 0, 0],
        b'/' => [1, 2, 2, 4, 8, 8, 16],
        b'?' => [14, 17, 1, 2, 4, 0, 4],
        b'!' => [4, 4, 4, 4, 4, 0, 4],
        b'+' => [0, 4, 4, 31, 4, 4, 0],
        b'=' => [0, 31, 0, 31, 0, 0, 0],
        _ => [31, 17, 5, 4, 4, 0, 4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_dimensions_stride_and_length() {
        assert_eq!(
            Surface::new(&mut [0; 12], 2, 2, 5, PixelFormat::Rgb888).err(),
            Some(RenderError::StrideTooSmall)
        );
        assert_eq!(
            Surface::new(&mut [0; 11], 2, 2, 6, PixelFormat::Rgb888).err(),
            Some(RenderError::BufferTooSmall)
        );
        assert!(Surface::new(&mut [0; 12], 2, 2, 6, PixelFormat::Rgb888).is_ok());
    }
    #[test]
    fn honors_format_stride_and_clipping() {
        let mut bytes = [0x55; 24];
        {
            let mut s = Surface::new(&mut bytes, 2, 2, 12, PixelFormat::Bgr888).unwrap();
            s.clear(Color::rgb(1, 2, 3));
            s.set_clip(Rect::new(1, 0, 1, 1));
            s.set_pixel(-1, 0, Color::WHITE);
            s.fill_rect(Rect::new(0, 0, 2, 2), Color::rgb(9, 8, 7));
        }
        assert_eq!(&bytes[0..3], &[3, 2, 1]);
        assert_eq!(&bytes[3..6], &[7, 8, 9]);
        assert_eq!(&bytes[6..12], &[0x55; 6]);
        assert_eq!(&bytes[12..15], &[3, 2, 1]);
    }

    #[test]
    fn text_renders_the_em_dash_and_parentheses_used_by_dos_hello() {
        let mut ascii = [0u8; 6 * 8 * 3];
        let mut unicode = [0u8; 6 * 8 * 3];
        Surface::new(&mut ascii, 6, 8, 18, PixelFormat::Rgb888)
            .unwrap()
            .text(0, 0, "-", Color::WHITE);
        Surface::new(&mut unicode, 6, 8, 18, PixelFormat::Rgb888)
            .unwrap()
            .text(0, 0, "—", Color::WHITE);
        assert_eq!(ascii, unicode);

        let mut parentheses = [0u8; 12 * 8 * 3];
        Surface::new(&mut parentheses, 12, 8, 36, PixelFormat::Rgb888)
            .unwrap()
            .text(0, 0, "()", Color::WHITE);
        assert!(parentheses.iter().any(|byte| *byte != 0));
    }
    #[test]
    fn clips_negative_and_oversized_rectangles_without_touching_guards() {
        let mut bytes = [0xa5; 3 * 3 * 3 + 4];
        {
            let mut s = Surface::new(&mut bytes[..27], 3, 3, 9, PixelFormat::Rgb888).unwrap();
            s.fill_rect(Rect::new(-2, -1, 4, 3), Color::WHITE);
            s.stroke_rect(Rect::new(-100, 1, u32::MAX, 2), 1, Color::rgb(3, 4, 5));
            s.text(i32::MIN, i32::MAX, "TEST", Color::WHITE);
        }
        assert_eq!(&bytes[27..], &[0xa5; 4]);
    }
    #[test]
    fn blits_clipped_source_in_bgr_and_draws_text() {
        let src = [30, 20, 10, 60, 50, 40];
        let mut dest = [0; 12];
        let view = ImageView::new(&src, 2, 1, 6, PixelFormat::Bgr888).unwrap();
        let mut s = Surface::new(&mut dest, 2, 2, 6, PixelFormat::Rgb888).unwrap();
        s.blit(-1, 0, view);
        s.text(0, 0, "A", Color::WHITE);
        assert_eq!(&s.buffer()[0..3], &[40, 50, 60]);
        assert_eq!(&s.buffer()[3..6], &[255, 255, 255]);
    }

    #[test]
    fn discrete_text_sizes_and_multiline_measurement_match_rendering() {
        assert_eq!(TextSize::Compact.advance(), 6);
        assert_eq!(TextSize::Compact.line_height(), 8);
        assert_eq!(TextSize::Display.advance(), 12);
        assert_eq!(TextSize::Display.line_height(), 16);
        assert_eq!(text_width("Hi", TextSize::Compact), 11);
        assert_eq!(text_width("Hi", TextSize::Display), 22);
        assert_eq!(text_width("a\nlong", TextSize::Compact), 23);

        let mut compact = [0; 32 * 8 * 3];
        let mut display = [0; 32 * 16 * 3];
        Surface::new(&mut compact, 32, 8, 96, PixelFormat::Rgb888)
            .unwrap()
            .text(0, 0, "A", Color::WHITE);
        Surface::new(&mut display, 32, 16, 96, PixelFormat::Rgb888)
            .unwrap()
            .text_sized(0, 0, "A", Color::WHITE, TextSize::Display);
        for y in 0..7usize {
            for x in 0..5usize {
                let on = compact[(y * 32 + x) * 3] != 0;
                for yy in 0..2usize {
                    for xx in 0..2usize {
                        assert_eq!(display[((y * 2 + yy) * 32 + x * 2 + xx) * 3] != 0, on,);
                    }
                }
            }
        }

        let mut mixed_case = [0; 12 * 8 * 3];
        let mut upper_case = [0; 12 * 8 * 3];
        Surface::new(&mut mixed_case, 12, 8, 36, PixelFormat::Rgb888)
            .unwrap()
            .text(0, 0, "ProtoOS", Color::WHITE);
        Surface::new(&mut upper_case, 12, 8, 36, PixelFormat::Rgb888)
            .unwrap()
            .text(0, 0, "PROTOOS", Color::WHITE);
        assert_ne!(mixed_case, upper_case);
    }

    #[test]
    fn text_newline_advances_by_selected_font_line_height() {
        let mut buffer = [0; 12 * 24 * 3];
        let mut surface = Surface::new(&mut buffer, 12, 24, 36, PixelFormat::Rgb888).unwrap();
        surface.text_sized(0, 0, "A\nA", Color::WHITE, TextSize::Compact);
        assert!(buffer[..12 * 8 * 3].iter().any(|byte| *byte != 0));
        assert!(buffer[12 * 8 * 3..].iter().any(|byte| *byte != 0));
    }
}
