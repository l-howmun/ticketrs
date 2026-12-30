use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use miniz_oxide::deflate::compress_to_vec_zlib;
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};
use subsetter::GlyphRemapper;

pub const A4_WIDTH: f32 = 595.28;
pub const A4_HEIGHT: f32 = 841.89;

const DEFAULT_FONT_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
    "/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    "/Library/Fonts/Arial Unicode.ttf",
];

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

#[derive(Clone)]
struct FontSource {
    bytes: Arc<Vec<u8>>,
    units_per_em: f32,
    ascent: i16,
    descent: i16,
    cap_height: i16,
    bbox: [i16; 4],
}

impl FontSource {
    fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        let font = FontRef::from_index(&bytes, 0).ok()?;
        let mut probe = GlyphRemapper::new();
        if let Some(gid) = font.charmap().map(' ')
            && let Ok(gid_u16) = u16::try_from(gid.to_u32())
        {
            probe.remap(gid_u16);
        }
        subsetter::subset(&bytes, 0, &probe).ok()?;

        let metrics = font.metrics(Size::unscaled(), LocationRef::default());
        let units_per_em = f32::from(metrics.units_per_em.max(1));
        let ascent = metrics.ascent.round() as i16;
        let descent = metrics.descent.round() as i16;
        let cap_height = metrics.cap_height.map_or(ascent, |v| v.round() as i16);
        let bbox = metrics.bounds.map_or([0, descent, 1000, ascent], |b| {
            [
                b.x_min.round() as i16,
                b.y_min.round() as i16,
                b.x_max.round() as i16,
                b.y_max.round() as i16,
            ]
        });

        Some(Self {
            bytes: Arc::new(bytes),
            units_per_em,
            ascent,
            descent,
            cap_height,
            bbox,
        })
    }

    fn glyph_for(&self, ch: char) -> Option<(u16, f32)> {
        let font = FontRef::from_index(&self.bytes, 0).ok()?;
        let gid = font.charmap().map(ch)?;
        let gid_u16 = u16::try_from(gid.to_u32()).ok()?;
        if gid_u16 == 0 {
            return None;
        }
        let advance = font
            .glyph_metrics(Size::unscaled(), LocationRef::default())
            .advance_width(gid)
            .unwrap_or(self.units_per_em * 0.6);
        Some((gid_u16, advance / self.units_per_em))
    }

    fn pdf_width(&self, advance_ratio: f32) -> u16 {
        (advance_ratio * 1000.0).round().clamp(0.0, f32::from(u16::MAX)) as u16
    }
}

struct EmbeddedFont {
    source_index: usize,
    remapper: GlyphRemapper,
    unicode_map: BTreeMap<u16, char>,
    widths: BTreeMap<u16, u16>,
}

impl EmbeddedFont {
    fn new(source_index: usize) -> Self {
        Self {
            source_index,
            remapper: GlyphRemapper::new(),
            unicode_map: BTreeMap::new(),
            widths: BTreeMap::new(),
        }
    }

    fn record(&mut self, old_gid: u16, ch: char, pdf_width: u16) -> u16 {
        let new_gid = self.remapper.remap(old_gid);
        self.unicode_map.entry(new_gid).or_insert(ch);
        self.widths.entry(new_gid).or_insert(pdf_width);
        new_gid
    }
}

enum TextRun<'a> {
    WinAnsi(String),
    Unicode { slot: usize, gids: Vec<u16>, width: f32 },
    _Marker(std::marker::PhantomData<&'a ()>),
}

pub struct PdfDocument {
    pages: Vec<String>,
    width: f32,
    height: f32,
    fonts: Arc<[FontSource]>,
    embedded: Vec<EmbeddedFont>,
    source_to_slot: BTreeMap<usize, usize>,
}

impl Default for PdfDocument {
    fn default() -> Self {
        Self::new_a4()
    }
}

impl PdfDocument {
    pub fn new_a4() -> Self {
        Self::new_a4_with_configured_fonts(None)
    }

    pub fn new_a4_with_configured_fonts(configured_paths: Option<&str>) -> Self {
        Self::with_fonts(system_unicode_fonts(configured_paths))
    }

    pub fn new_a4_with_font_paths<P: AsRef<Path>>(paths: &[P]) -> Self {
        Self::with_fonts(load_fonts_from_paths(paths))
    }

    fn with_fonts(fonts: Arc<[FontSource]>) -> Self {
        Self {
            pages: vec![String::new()],
            width: A4_WIDTH,
            height: A4_HEIGHT,
            fonts,
            embedded: Vec::new(),
            source_to_slot: BTreeMap::new(),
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
        if is_win_ansi_text(text) || self.fonts.is_empty() {
            let escaped = escape_pdf_string(text);
            let stream = self.current_page_mut();
            let _ = writeln!(stream, "BT");
            let _ = writeln!(stream, "{} {size:.2} Tf", font.resource_name());
            let _ = writeln!(stream, "{:.3} {:.3} {:.3} rg", color.r, color.g, color.b);
            let _ = writeln!(stream, "1 0 0 1 {x:.2} {y:.2} Tm");
            let _ = writeln!(stream, "({escaped}) Tj");
            let _ = writeln!(stream, "ET");
            return;
        }

        let runs = self.split_runs(text, font, size);
        let mut cursor_x = x;
        let stream = self.current_page_mut();
        for run in runs {
            match run {
                TextRun::WinAnsi(segment) => {
                    let advance = estimate_win_ansi_width(&segment, font, size);
                    let escaped = escape_pdf_string(&segment);
                    let _ = writeln!(stream, "BT");
                    let _ = writeln!(stream, "{} {size:.2} Tf", font.resource_name());
                    let _ = writeln!(stream, "{:.3} {:.3} {:.3} rg", color.r, color.g, color.b);
                    let _ = writeln!(stream, "1 0 0 1 {cursor_x:.2} {y:.2} Tm");
                    let _ = writeln!(stream, "({escaped}) Tj");
                    let _ = writeln!(stream, "ET");
                    cursor_x += advance;
                }
                TextRun::Unicode { slot, gids, width } => {
                    let mut hex = String::with_capacity(gids.len() * 4);
                    for gid in gids {
                        let _ = write!(hex, "{gid:04X}");
                    }
                    let _ = writeln!(stream, "BT");
                    let _ = writeln!(stream, "/FU{slot} {size:.2} Tf");
                    let _ = writeln!(stream, "{:.3} {:.3} {:.3} rg", color.r, color.g, color.b);
                    let _ = writeln!(stream, "1 0 0 1 {cursor_x:.2} {y:.2} Tm");
                    let _ = writeln!(stream, "<{hex}> Tj");
                    let _ = writeln!(stream, "ET");
                    cursor_x += width;
                }
                TextRun::_Marker(_) => {}
            }
        }
    }

    pub fn draw_text_right(&mut self, text: &str, right_x: f32, y_top: f32, font: PdfFont, size: f32, color: RgbColor) {
        let estimated_width = self.measure_text_width(text, font, size);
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
        let lines = wrap_text_with_fonts(text, max_width, font, size, &self.fonts);
        let mut cursor = y_top;
        for line in lines {
            self.draw_text(&line, x, cursor, font, size, color);
            cursor += line_height;
        }
        cursor
    }

    fn measure_text_width(&self, text: &str, font: PdfFont, size: f32) -> f32 {
        measure_text_width_with_fonts(text, font, size, &self.fonts)
    }

    fn split_runs(&mut self, text: &str, font: PdfFont, size: f32) -> Vec<TextRun<'static>> {
        let _ = font;
        let mut runs: Vec<TextRun<'static>> = Vec::new();
        for ch in text.chars() {
            if let Some(mapped) = map_win_ansi_char(ch) {
                match runs.last_mut() {
                    Some(TextRun::WinAnsi(buf)) => buf.push(mapped),
                    _ => runs.push(TextRun::WinAnsi(mapped.to_string())),
                }
                continue;
            }
            if ch.is_control() {
                continue;
            }

            if let Some((source_index, old_gid, advance_ratio)) = self.find_glyph(ch) {
                let slot = self.ensure_slot(source_index);
                let pdf_width = self.fonts[source_index].pdf_width(advance_ratio);
                let new_gid = self.embedded[slot].record(old_gid, ch, pdf_width);
                let char_width = advance_ratio * size;
                match runs.last_mut() {
                    Some(TextRun::Unicode {
                        slot: existing_slot,
                        gids,
                        width,
                    }) if *existing_slot == slot => {
                        gids.push(new_gid);
                        *width += char_width;
                    }
                    _ => runs.push(TextRun::Unicode {
                        slot,
                        gids: vec![new_gid],
                        width: char_width,
                    }),
                }
            } else {
                match runs.last_mut() {
                    Some(TextRun::WinAnsi(buf)) => buf.push('?'),
                    _ => runs.push(TextRun::WinAnsi("?".to_owned())),
                }
            }
        }
        runs
    }

    fn find_glyph(&self, ch: char) -> Option<(usize, u16, f32)> {
        for (idx, font) in self.fonts.iter().enumerate() {
            if let Some((gid, advance)) = font.glyph_for(ch) {
                return Some((idx, gid, advance));
            }
        }
        None
    }

    fn ensure_slot(&mut self, source_index: usize) -> usize {
        if let Some(&slot) = self.source_to_slot.get(&source_index) {
            return slot;
        }
        let slot = self.embedded.len();
        self.embedded.push(EmbeddedFont::new(source_index));
        self.source_to_slot.insert(source_index, slot);
        slot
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
        // 3..=5: Built-in Type1 fonts (/F1, /F2, /F3)
        // 6..: Optional Unicode Type0 font sets (5 objects per embedded font slot)
        // Next: Page / Content stream pairs
        let embedded_count = self.embedded.len();
        let page_start_id = 6 + embedded_count * 5;
        let mut objects: Vec<Vec<u8>> = Vec::with_capacity(5 + embedded_count * 5 + page_count * 2);

        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());

        let kids: Vec<String> = (0..page_count)
            .map(|i| format!("{} 0 R", page_start_id + i * 2))
            .collect();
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

        let mut font_resources = String::from("/F1 3 0 R /F2 4 0 R /F3 5 0 R");
        for (slot, embedded) in self.embedded.iter().enumerate() {
            let base_id = 6 + slot * 5;
            let cid_id = base_id + 1;
            let desc_id = base_id + 2;
            let fontfile_id = base_id + 3;
            let tounicode_id = base_id + 4;
            let source = &self.fonts[embedded.source_index];
            let base_name = format!("TKR{:03}+TicketRSFont{slot}", slot + 1);

            let _ = write!(font_resources, " /FU{slot} {base_id} 0 R");

            let subset_bytes = subsetter::subset(&source.bytes, 0, &embedded.remapper)
                .unwrap_or_else(|_| source.bytes.as_ref().clone());
            let compressed = compress_to_vec_zlib(&subset_bytes, 6);

            let scale = 1000.0 / source.units_per_em;
            let ascent = (f32::from(source.ascent) * scale).round() as i32;
            let descent = (f32::from(source.descent) * scale).round() as i32;
            let cap_height = (f32::from(source.cap_height) * scale).round() as i32;
            let [bx0, by0, bx1, by1] = source.bbox.map(|v| (f32::from(v) * scale).round() as i32);

            let widths_entries: Vec<String> = embedded
                .widths
                .iter()
                .map(|(gid, width)| format!("{gid} [{width}]"))
                .collect();
            let tounicode_stream = build_to_unicode_cmap(&embedded.unicode_map);

            objects.push(
                format!(
                    "<< /Type /Font /Subtype /Type0 /BaseFont /{base_name} /Encoding /Identity-H /DescendantFonts [{cid_id} 0 R] /ToUnicode {tounicode_id} 0 R >>"
                )
                .into_bytes(),
            );
            objects.push(
                format!(
                    "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{base_name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {desc_id} 0 R /CIDToGIDMap /Identity /DW 1000 /W [{}] >>",
                    widths_entries.join(" ")
                )
                .into_bytes(),
            );
            objects.push(
                format!(
                    "<< /Type /FontDescriptor /FontName /{base_name} /Flags 4 /FontBBox [{bx0} {by0} {bx1} {by1}] /ItalicAngle 0 /Ascent {ascent} /Descent {descent} /CapHeight {cap_height} /StemV 80 /FontFile2 {fontfile_id} 0 R >>"
                )
                .into_bytes(),
            );

            let mut font_stream_obj = format!(
                "<< /Length {} /Length1 {} /Filter /FlateDecode >>\nstream\n",
                compressed.len(),
                subset_bytes.len()
            )
            .into_bytes();
            font_stream_obj.extend_from_slice(&compressed);
            font_stream_obj.extend_from_slice(b"\nendstream");
            objects.push(font_stream_obj);

            let cmap_bytes = tounicode_stream.into_bytes();
            let mut cmap_obj = format!("<< /Length {} >>\nstream\n", cmap_bytes.len()).into_bytes();
            cmap_obj.extend_from_slice(&cmap_bytes);
            cmap_obj.extend_from_slice(b"\nendstream");
            objects.push(cmap_obj);
        }

        for (i, content) in pages_list.into_iter().enumerate() {
            let content_id = page_start_id + i * 2 + 1;
            let page_obj = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << {font_resources} >> >> /Contents {content_id} 0 R >>",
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

fn build_to_unicode_cmap(map: &BTreeMap<u16, char>) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n\
         /CMapType 2 def\n\
         1 begincodespacerange\n\
         <0000> <FFFF>\n\
         endcodespacerange\n",
    );

    let entries: Vec<(&u16, &char)> = map.iter().collect();
    for chunk in entries.chunks(100) {
        let _ = writeln!(out, "{} beginbfchar", chunk.len());
        for (gid, ch) in chunk {
            let mut utf16 = [0u16; 2];
            let units = ch.encode_utf16(&mut utf16);
            let mut encoded = String::with_capacity(units.len() * 4);
            for unit in units {
                let _ = write!(encoded, "{unit:04X}");
            }
            let _ = writeln!(out, "<{gid:04X}> <{encoded}>");
        }
        out.push_str("endbfchar\n");
    }

    out.push_str(
        "endcmap\n\
         CMapName currentdict /CMap defineresource pop\n\
         end\n\
         end",
    );
    out
}

fn system_unicode_fonts(configured_paths: Option<&str>) -> Arc<[FontSource]> {
    static CACHE: OnceLock<Arc<[FontSource]>> = OnceLock::new();
    if let Some(raw) = configured_paths.map(str::trim).filter(|s| !s.is_empty()) {
        let mut paths: Vec<String> = raw
            .split(':')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        for fallback in DEFAULT_FONT_CANDIDATES {
            if !paths.iter().any(|p| p == fallback) {
                paths.push((*fallback).to_owned());
            }
        }
        return load_fonts_from_paths(&paths);
    }

    Arc::clone(CACHE.get_or_init(|| load_fonts_from_paths(DEFAULT_FONT_CANDIDATES)))
}

fn load_fonts_from_paths<P: AsRef<Path>>(paths: &[P]) -> Arc<[FontSource]> {
    let mut loaded = Vec::new();
    for path in paths {
        let Ok(bytes) = std::fs::read(path.as_ref()) else {
            continue;
        };
        if let Some(source) = FontSource::from_bytes(bytes) {
            loaded.push(source);
        }
    }
    Arc::from(loaded)
}

fn is_win_ansi_text(text: &str) -> bool {
    text.chars()
        .all(|ch| map_win_ansi_char(ch).is_some() || ch.is_control())
}

fn map_win_ansi_char(ch: char) -> Option<char> {
    match ch {
        '\n' | '\r' | '\t' => Some(' '),
        '–' | '—' | '−' => Some('-'),
        '‘' | '’' => Some('\''),
        '“' | '”' => Some('"'),
        '•' | '·' => Some('*'),
        '×' => Some('x'),
        '\u{0020}'..='\u{007E}' | '\u{00A0}'..='\u{00FF}' => Some(ch),
        _ => None,
    }
}

fn estimate_win_ansi_width(text: &str, font: PdfFont, size: f32) -> f32 {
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
            _ if !ch.is_ascii() => 1.10,
            _ => 1.0,
        };
        width += size * factor * ch_scale;
    }
    width
}

fn measure_text_width_with_fonts(text: &str, font: PdfFont, size: f32, fonts: &[FontSource]) -> f32 {
    let mut width = 0.0_f32;
    let factor = font.char_width_factor();
    for ch in text.chars() {
        if let Some(mapped) = map_win_ansi_char(ch) {
            let ch_scale = match mapped {
                'i' | 'l' | '!' | '.' | ',' | ':' | ';' | '|' => 0.55,
                'I' | 't' | 'f' | 'r' | 'j' => 0.70,
                'W' | 'M' => 1.45,
                'm' | 'w' => 1.35,
                ' ' => 0.55,
                _ if font == PdfFont::Mono => 1.0,
                _ if mapped.is_ascii_uppercase() => 1.15,
                _ => 1.0,
            };
            width += size * factor * ch_scale;
        } else if !ch.is_control() {
            let ratio = fonts
                .iter()
                .find_map(|source| source.glyph_for(ch).map(|(_, ratio)| ratio))
                .unwrap_or(1.0);
            width += size * ratio;
        }
    }
    width
}

pub fn estimate_text_width(text: &str, font: PdfFont, size: f32) -> f32 {
    measure_text_width_with_fonts(text, font, size, &[])
}

pub fn wrap_text(text: &str, max_width: f32, font: PdfFont, size: f32) -> Vec<String> {
    wrap_text_with_fonts(text, max_width, font, size, &[])
}

fn wrap_text_with_fonts(text: &str, max_width: f32, font: PdfFont, size: f32, fonts: &[FontSource]) -> Vec<String> {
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
            if !current.is_empty() && measure_text_width_with_fonts(&candidate, font, size, fonts) > max_width {
                lines.push(std::mem::take(&mut current));
                current = push_or_split_long_word(word, max_width, font, size, fonts, &mut lines);
            } else if current.is_empty() && measure_text_width_with_fonts(word, font, size, fonts) > max_width {
                current = push_or_split_long_word(word, max_width, font, size, fonts, &mut lines);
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

fn push_or_split_long_word(
    word: &str,
    max_width: f32,
    font: PdfFont,
    size: f32,
    fonts: &[FontSource],
    lines: &mut Vec<String>,
) -> String {
    let mut chunk = String::new();
    for ch in word.chars() {
        let mut candidate = chunk.clone();
        candidate.push(ch);
        if !chunk.is_empty() && measure_text_width_with_fonts(&candidate, font, size, fonts) > max_width {
            lines.push(std::mem::take(&mut chunk));
        }
        chunk.push(ch);
    }
    chunk
}

/// Converts arbitrary UTF-8 text into a WinAnsi-safe escaped PDF literal string body.
pub fn escape_pdf_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match map_win_ansi_char(ch) {
            Some('\\') => out.push_str("\\\\"),
            Some('(') => out.push_str("\\("),
            Some(')') => out.push_str("\\)"),
            Some(c @ '\u{0020}'..='\u{007E}') => out.push(c),
            Some(c @ '\u{00A0}'..='\u{00FF}') => {
                let code = c as u32;
                let _ = write!(out, "\\{code:03o}");
            }
            _ if ch.is_control() => {}
            _ => out.push('?'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_pdf_xref(bytes: &[u8]) {
        assert!(bytes.starts_with(b"%PDF-1.4\n"));
        assert!(bytes.ends_with(b"%%EOF\n"));

        let text = String::from_utf8_lossy(bytes);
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
        assert_valid_pdf_xref(&bytes);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("(TAX INVOICE \\(INV-TK-1234\\) \\\\ Test) Tj"));
    }

    #[test]
    fn embeds_subsetted_unicode_font_with_valid_xref_and_tounicode() {
        let candidates = [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
        ];
        let Some(font_path) = candidates.iter().find(|p| Path::new(p).exists()) else {
            return;
        };

        let mut doc = PdfDocument::new_a4_with_font_paths(&[font_path]);
        doc.draw_text(
            "Nguyễn Văn A — Vé hội nghị",
            44.0,
            100.0,
            PdfFont::Regular,
            11.0,
            RgbColor::new(0.1, 0.1, 0.1),
        );
        let bytes = doc.build();
        assert_valid_pdf_xref(&bytes);

        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Subtype /Type0"));
        assert!(text.contains("/Encoding /Identity-H"));
        assert!(text.contains("/Subtype /CIDFontType2"));
        assert!(text.contains("/ToUnicode "));
        assert!(text.contains("/Filter /FlateDecode"));
        assert!(text.contains("/FU0 11.00 Tf"));
        assert!(text.contains("1EC5") || text.contains("1EC7"));
    }

    #[test]
    fn embeds_cjk_text_when_cjk_font_is_available() {
        let cjk_candidates = [
            "/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        ];
        let Some(font_path) = cjk_candidates.iter().find(|p| Path::new(p).exists()) else {
            return;
        };

        let mut doc = PdfDocument::new_a4_with_font_paths(&[font_path]);
        doc.draw_text(
            "領収書 東京カンファレンス",
            44.0,
            100.0,
            PdfFont::Regular,
            12.0,
            RgbColor::new(0.1, 0.1, 0.1),
        );
        let bytes = doc.build();
        assert_valid_pdf_xref(&bytes);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Subtype /Type0"));
        assert!(!text.contains("(???)"));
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

        let cjk_lines = wrap_text(
            "日本語の長いタイトルで改行されるテスト文字列です",
            90.0,
            PdfFont::Regular,
            10.0,
        );
        assert!(cjk_lines.len() >= 2);
    }
}
