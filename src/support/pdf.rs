use std::fmt::Write as _;

pub const A4_WIDTH: f32 = 595.28;
pub const A4_HEIGHT: f32 = 841.89;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfFont {
    Regular,
    Bold,
    Mono,
}

impl PdfFont {
    fn resource_name(self) -> &'static str {
        match self {
            Self::Regular => "/F1",
            Self::Bold => "/F2",
            Self::Mono => "/F3",
        }
    }

    fn base_font(self) -> &'static str {
        match self {
            Self::Regular => "/Helvetica",
            Self::Bold => "/Helvetica-Bold",
            Self::Mono => "/Courier",
        }
    }

    fn char_width_factor(self) -> f32 {
        match self {
            Self::Regular => 0.52,
            Self::Bold => 0.55,
            Self::Mono => 0.60,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RgbColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl RgbColor {
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }
}

pub struct PdfDocument {
    pages: Vec<String>,
    width: f32,
    height: f32,
}

impl Default for PdfDocument {
    fn default() -> Self {
        Self::new_a4()
    }
}

impl PdfDocument {
    pub fn new_a4() -> Self {
        Self {
            pages: vec![String::new()],
            width: A4_WIDTH,
            height: A4_HEIGHT,
        }
    }

    pub fn add_page(&mut self) {
        self.pages.push(String::new());
    }

    pub fn current_page_mut(&mut self) -> &mut String {
        if self.pages.is_empty() {
            self.pages.push(String::new());
        }
        self.pages.last_mut().expect("pages is non-empty")
    }

    pub fn draw_rect(&mut self, x: f32, y_top: f32, width: f32, height: f32, fill: RgbColor, stroke: Option<RgbColor>) {
        let y_bottom = self.height - y_top - height;
        let stream = self.current_page_mut();
        let _ = writeln!(stream, "q");
        let _ = writeln!(stream, "{:.3} {:.3} {:.3} rg", fill.r, fill.g, fill.b);
        if let Some(s) = stroke {
            let _ = writeln!(stream, "{:.3} {:.3} {:.3} RG 0.75 w", s.r, s.g, s.b);
            let _ = writeln!(stream, "{x:.2} {y_bottom:.2} {width:.2} {height:.2} re B");
        } else {
            let _ = writeln!(stream, "{x:.2} {y_bottom:.2} {width:.2} {height:.2} re f");
        }
        let _ = writeln!(stream, "Q");
    }

    pub fn draw_line(&mut self, x1: f32, x2: f32, y_top: f32, color: RgbColor, thickness: f32) {
        let y = self.height - y_top;
        let stream = self.current_page_mut();
        let _ = writeln!(stream, "q");
        let _ = writeln!(
            stream,
            "{:.3} {:.3} {:.3} RG {thickness:.2} w",
            color.r, color.g, color.b
        );
        let _ = writeln!(stream, "{x1:.2} {y:.2} m {x2:.2} {y:.2} l S");
        let _ = writeln!(stream, "Q");
    }

    pub fn draw_text(&mut self, text: &str, x: f32, y_top: f32, font: PdfFont, size: f32, color: RgbColor) {
        let y = self.height - y_top - size;
        let escaped = escape_pdf_string(text);
        let stream = self.current_page_mut();
        let _ = writeln!(stream, "BT");
        let _ = writeln!(stream, "{} {size:.2} Tf", font.resource_name());
        let _ = writeln!(stream, "{:.3} {:.3} {:.3} rg", color.r, color.g, color.b);
        let _ = writeln!(stream, "1 0 0 1 {x:.2} {y:.2} Tm",);
        let _ = writeln!(stream, "({escaped}) Tj");
        let _ = writeln!(stream, "ET");
    }

    pub fn draw_text_right(&mut self, text: &str, right_x: f32, y_top: f32, font: PdfFont, size: f32, color: RgbColor) {
        let estimated_width = estimate_text_width(text, font, size);
        let x = (right_x - estimated_width).max(0.0);
        self.draw_text(text, x, y_top, font, size, color);
    }

    /// Draws word-wrapped lines starting at `y_top` and returns the next `y_top` coordinate.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_wrapped_text(
        &mut self,
        text: &str,
        x: f32,
        y_top: f32,
        max_width: f32,
        font: PdfFont,
        size: f32,
        line_height: f32,
        color: RgbColor,
    ) -> f32 {
        let lines = wrap_text(text, max_width, font, size);
        let mut cursor = y_top;
        for line in lines {
            self.draw_text(&line, x, cursor, font, size, color);
            cursor += line_height;
        }
        cursor
    }

    pub fn build(self) -> Vec<u8> {
        let page_count = self.pages.len().max(1);
        let pages_list = if self.pages.is_empty() {
            vec![String::new()]
        } else {
            self.pages
        };

        // Object layout:
        // 1: Catalog
        // 2: Pages
        // 3: Font Regular (/F1)
        // 4: Font Bold (/F2)
        // 5: Font Mono (/F3)
        // For each page i in 0..page_count:
        //   6 + i*2: Page object
        //   7 + i*2: Content stream object
        let mut objects: Vec<Vec<u8>> = Vec::with_capacity(5 + page_count * 2);

        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());

        let kids: Vec<String> = (0..page_count).map(|i| format!("{} 0 R", 6 + i * 2)).collect();
        objects.push(format!("<< /Type /Pages /Kids [{}] /Count {page_count} >>", kids.join(" ")).into_bytes());

        for font in [PdfFont::Regular, PdfFont::Bold, PdfFont::Mono] {
            objects.push(
                format!(
                    "<< /Type /Font /Subtype /Type1 /BaseFont {} /Encoding /WinAnsiEncoding >>",
                    font.base_font()
                )
                .into_bytes(),
            );
        }

        for (i, content) in pages_list.into_iter().enumerate() {
            let content_id = 7 + i * 2;
            let page_obj = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {content_id} 0 R >>",
                self.width, self.height
            );
            objects.push(page_obj.into_bytes());

            let bytes = content.into_bytes();
            let mut stream_obj = format!("<< /Length {} >>\nstream\n", bytes.len()).into_bytes();
            stream_obj.extend_from_slice(&bytes);
            stream_obj.extend_from_slice(b"endstream");
            objects.push(stream_obj);
        }

        let mut out = Vec::with_capacity(4096);
        out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

        let mut offsets: Vec<usize> = Vec::with_capacity(objects.len() + 1);
        offsets.push(0);

        for (index, body) in objects.iter().enumerate() {
            let obj_num = index + 1;
            offsets.push(out.len());
            out.extend_from_slice(format!("{obj_num} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }

        let xref_offset = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", offsets.len()).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets.iter().skip(1) {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }

        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
                offsets.len()
            )
            .as_bytes(),
        );
        out
    }
}

pub fn estimate_text_width(text: &str, font: PdfFont, size: f32) -> f32 {
    let mut width = 0.0_f32;
    let factor = font.char_width_factor();
    for ch in text.chars() {
        let ch_scale = match ch {
            'i' | 'l' | '!' | '.' | ',' | ':' | ';' | '|' => 0.55,
            'I' | 't' | 'f' | 'r' | 'j' => 0.70,
            'W' | 'M' => 1.45,
            'm' | 'w' => 1.35,
            ' ' => 0.55,
            _ if font == PdfFont::Mono => 1.0,
            _ if ch.is_ascii_uppercase() => 1.15,
            _ => 1.0,
        };
        width += size * factor * ch_scale;
    }
    width
}

pub fn wrap_text(text: &str, max_width: f32, font: PdfFont, size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let trimmed = paragraph.trim();
        if trimmed.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in trimmed.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if !current.is_empty() && estimate_text_width(&candidate, font, size) > max_width {
                lines.push(std::mem::take(&mut current));
                current = word.to_owned();
            } else {
                current = candidate;
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Converts arbitrary UTF-8 text into a WinAnsi-safe escaped PDF literal string body.
pub fn escape_pdf_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\n' | '\r' | '\t' => out.push(' '),
            '–' | '—' => out.push('-'),
            '‘' | '’' => out.push('\''),
            '“' | '”' => out.push('"'),
            '•' | '·' => out.push('*'),
            '×' => out.push('x'),
            '−' => out.push('-'),
            '\u{0020}'..='\u{007E}' => out.push(ch),
            '\u{00A0}'..='\u{00FF}' => {
                let code = ch as u32;
                let _ = write!(out, "\\{code:03o}");
            }
            c if c.is_control() => {}
            _ => out.push('?'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_pdf_1_4_with_exact_xref_offsets() {
        let mut doc = PdfDocument::new_a4();
        doc.draw_rect(36.0, 36.0, 523.0, 64.0, RgbColor::new(0.06, 0.06, 0.07), None);
        doc.draw_text(
            "TAX INVOICE (INV-TK-1234) \\ Test",
            52.0,
            56.0,
            PdfFont::Bold,
            16.0,
            RgbColor::new(1.0, 1.0, 1.0),
        );
        doc.draw_wrapped_text(
            "First line\nSecond long line that should cleanly wrap across narrow column width boundaries.",
            52.0,
            120.0,
            180.0,
            PdfFont::Regular,
            10.0,
            14.0,
            RgbColor::new(0.1, 0.1, 0.1),
        );
        doc.draw_text_right(
            "MYR 120.00",
            550.0,
            120.0,
            PdfFont::Mono,
            11.0,
            RgbColor::new(0.1, 0.1, 0.1),
        );

        let bytes = doc.build();
        assert!(bytes.starts_with(b"%PDF-1.4\n"));
        assert!(bytes.ends_with(b"%%EOF\n"));

        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("(TAX INVOICE \\(INV-TK-1234\\) \\\\ Test) Tj"));

        let startxref_pos = text.rfind("startxref\n").expect("startxref marker");
        let after_startxref = &text[startxref_pos + "startxref\n".len()..];
        let xref_offset: usize = after_startxref
            .lines()
            .next()
            .expect("offset line")
            .parse()
            .expect("numeric xref offset");
        assert!(bytes[xref_offset..].starts_with(b"xref\n"));

        let xref_text = std::str::from_utf8(&bytes[xref_offset..]).expect("xref table is ASCII");
        let mut lines = xref_text.lines();
        assert_eq!(lines.next(), Some("xref"));
        let header: Vec<&str> = lines.next().expect("xref header").split_whitespace().collect();
        let count: usize = header[1].parse().expect("object count");
        assert_eq!(lines.next(), Some("0000000000 65535 f "));

        for obj_num in 1..count {
            let entry = lines.next().expect("xref entry");
            assert_eq!(entry.len(), 19, "xref line content length before newline: {entry:?}");
            let offset: usize = entry[..10].parse().expect("10-digit offset");
            let expected_prefix = format!("{obj_num} 0 obj\n");
            assert!(
                bytes[offset..].starts_with(expected_prefix.as_bytes()),
                "xref offset {offset} for object {obj_num} did not point to {expected_prefix:?}"
            );
        }
    }

    #[test]
    fn escapes_and_wraps_text_predictably() {
        assert_eq!(escape_pdf_string("A (B) \\ C — D"), "A \\(B\\) \\\\ C - D");
        let lines = wrap_text(
            "One two three four five six seven eight nine ten",
            110.0,
            PdfFont::Regular,
            10.0,
        );
        assert!(lines.len() >= 2);
        assert!(lines.iter().all(|l| !l.is_empty()));
    }
}
