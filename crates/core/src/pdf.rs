//! Génération PDF sans dépendance : polices standard (Helvetica), encodage
//! WinAnsi, mise en page en flux avec sauts de page. Sert aux factures et
//! aux contrats, identiques côté serveur et dans l'app desktop.

use crate::pdf_metrics::{HELVETICA, HELVETICA_BOLD};

pub const A4: (f32, f32) = (595.28, 841.89);

/// Caractère Unicode → octet WinAnsi (cp1252). Les espaces fines deviennent
/// des espaces insécables ; l'inconnu devient « ? ».
fn win_ansi(c: char) -> u8 {
    match c {
        '\u{202f}' | '\u{2009}' | '\u{a0}' => 0xa0,
        '€' => 0x80, '‚' => 0x82, 'ƒ' => 0x83, '„' => 0x84, '…' => 0x85, '†' => 0x86, '‡' => 0x87,
        'ˆ' => 0x88, '‰' => 0x89, 'Š' => 0x8a, '‹' => 0x8b, 'Œ' => 0x8c, 'Ž' => 0x8e,
        '‘' => 0x91, '’' => 0x92, '“' => 0x93, '”' => 0x94, '•' => 0x95, '–' => 0x96, '—' => 0x97,
        '˜' => 0x98, '™' => 0x99, 'š' => 0x9a, '›' => 0x9b, 'œ' => 0x9c, 'ž' => 0x9e, 'Ÿ' => 0x9f,
        '\t' => b' ',
        c if (c as u32) >= 0x20 && (c as u32) < 0x7f => c as u8,
        c if (c as u32) >= 0xa0 && (c as u32) <= 0xff => c as u32 as u8,
        _ => b'?',
    }
}

/// Largeur d'un texte en points.
pub fn text_width(text: &str, size: f32, bold: bool) -> f32 {
    let table = if bold { &HELVETICA_BOLD } else { &HELVETICA };
    text.chars().map(|c| table[win_ansi(c) as usize] as f32).sum::<f32>() * size / 1000.0
}

/// Coupe un texte en lignes d'au plus `max` points (mots entiers ; un mot
/// trop long est coupé). Les retours à la ligne du texte sont conservés.
pub fn wrap(text: &str, max: f32, size: f32, bold: bool) -> Vec<String> {
    let mut lines = vec![];
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split(' ') {
            let candidate = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if text_width(&candidate, size, bold) <= max {
                cur = candidate;
                continue;
            }
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            // Mot plus large que la colonne : coupe au caractère.
            let mut piece = String::new();
            for ch in word.chars() {
                piece.push(ch);
                if text_width(&piece, size, bold) > max && piece.chars().count() > 1 {
                    let last = piece.pop().unwrap();
                    lines.push(std::mem::take(&mut piece));
                    piece.push(last);
                }
            }
            cur = piece;
        }
        lines.push(cur);
    }
    lines
}

fn pdf_string(text: &str) -> String {
    let mut out = String::from("(");
    for b in text.chars().map(win_ansi) {
        match b {
            b'(' | b')' | b'\\' => { out.push('\\'); out.push(b as char); }
            0x20..=0x7e => out.push(b as char),
            _ => out.push_str(&format!("\\{b:03o}")),
        }
    }
    out.push(')');
    out
}

#[derive(Clone, Copy)]
pub struct Rgb(pub f32, pub f32, pub f32);
pub const INK: Rgb = Rgb(0.07, 0.07, 0.07);
pub const MUTED: Rgb = Rgb(0.42, 0.42, 0.42);
pub const RULE: Rgb = Rgb(0.85, 0.85, 0.85);

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Right,
}

/// Document PDF : une liste de pages, chacune un flux d'opérations.
pub struct Pdf {
    pages: Vec<String>,
    title: String,
}

impl Pdf {
    pub fn new(title: &str) -> Self {
        Pdf { pages: vec![String::new()], title: title.into() }
    }

    pub fn new_page(&mut self) {
        self.pages.push(String::new());
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    fn ops(&mut self) -> &mut String {
        self.pages.last_mut().unwrap()
    }

    /// Texte sur une ligne ; `y` est la ligne de base, mesurée depuis le haut.
    pub fn text(&mut self, x: f32, y: f32, size: f32, bold: bool, color: Rgb, align: Align, text: &str) {
        let x = if align == Align::Right { x - text_width(text, size, bold) } else { x };
        let font = if bold { "F2" } else { "F1" };
        let s = pdf_string(text);
        let yy = A4.1 - y;
        let op = format!("BT /{font} {size:.2} Tf {:.3} {:.3} {:.3} rg {x:.2} {yy:.2} Td {s} Tj ET\n", color.0, color.1, color.2);
        self.ops().push_str(&op);
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Rgb) {
        let op = format!(
            "{:.3} {:.3} {:.3} RG {width:.2} w {x1:.2} {:.2} m {x2:.2} {:.2} l S\n",
            color.0, color.1, color.2, A4.1 - y1, A4.1 - y2
        );
        self.ops().push_str(&op);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgb) {
        let op = format!("{:.3} {:.3} {:.3} rg {x:.2} {:.2} {w:.2} {h:.2} re f\n", color.0, color.1, color.2, A4.1 - y - h);
        self.ops().push_str(&op);
    }

    /// Sérialise le document (PDF 1.4, flux non compressés).
    pub fn finish(self) -> Vec<u8> {
        let mut out: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut offsets: Vec<usize> = vec![];
        let n_pages = self.pages.len();
        // Objets : 1 catalogue, 2 pages, 3-4 polices, 5 infos, puis (page, contenu) par page.
        let obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
        obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");
        let kids: Vec<String> = (0..n_pages).map(|i| format!("{} 0 R", 6 + i * 2)).collect();
        obj(&mut out, &mut offsets, format!("<< /Type /Pages /Kids [{}] /Count {n_pages} >>", kids.join(" ")).as_bytes());
        obj(&mut out, &mut offsets, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
        obj(&mut out, &mut offsets, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>");
        obj(&mut out, &mut offsets, format!("<< /Title {} /Producer (studio-os) >>", pdf_string(&self.title)).as_bytes());
        for (i, content) in self.pages.iter().enumerate() {
            obj(&mut out, &mut offsets, format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                A4.0, A4.1, 7 + i * 2
            ).as_bytes());
            let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            stream.extend_from_slice(content.as_bytes());
            stream.extend_from_slice(b"\nendstream");
            obj(&mut out, &mut offsets, &stream);
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
        for o in &offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).as_bytes());
        out
    }
}

/// Mise en page en flux : un curseur vertical, des marges, un saut de page
/// automatique et un pied de page numéroté.
pub struct Flow {
    pub pdf: Pdf,
    pub y: f32,
    pub left: f32,
    pub right: f32,
    top: f32,
    bottom: f32,
    footer: String,
}

impl Flow {
    pub fn new(title: &str, footer: &str) -> Self {
        Flow { pdf: Pdf::new(title), y: 64.0, left: 56.0, right: A4.0 - 56.0, top: 64.0, bottom: A4.1 - 64.0, footer: footer.into() }
    }

    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    /// Garantit `h` points de place, sinon passe à la page suivante.
    pub fn ensure(&mut self, h: f32) {
        if self.y + h > self.bottom {
            self.pdf.new_page();
            self.y = self.top;
        }
    }

    pub fn gap(&mut self, h: f32) {
        self.y += h;
    }

    /// Paragraphe coupé à la largeur donnée (par défaut toute la colonne).
    pub fn para(&mut self, text: &str, size: f32, bold: bool, color: Rgb) {
        let lead = size * 1.45;
        for line in wrap(text, self.width(), size, bold) {
            self.ensure(lead);
            self.y += lead;
            self.pdf.text(self.left, self.y - lead * 0.28, size, bold, color, Align::Left, &line);
        }
    }

    pub fn rule(&mut self) {
        self.ensure(10.0);
        self.y += 6.0;
        let (l, r, y) = (self.left, self.right, self.y);
        self.pdf.line(l, y, r, y, 0.6, RULE);
        self.y += 6.0;
    }

    /// Ajoute « page n / N » et le pied de page sur chaque page.
    pub fn finish(mut self) -> Vec<u8> {
        let n = self.pdf.page_count();
        let pages = std::mem::take(&mut self.pdf.pages);
        for (i, mut p) in pages.into_iter().enumerate() {
            let label = format!("{} · page {} / {}", self.footer, i + 1, n);
            let y = A4.1 - 32.0;
            let x = self.right - text_width(&label, 7.5, false);
            p.push_str(&format!(
                "BT /F1 7.5 Tf {:.3} {:.3} {:.3} rg {x:.2} {:.2} Td {} Tj ET\n",
                MUTED.0, MUTED.1, MUTED.2, A4.1 - y, pdf_string(&label)
            ));
            self.pdf.pages.push(p);
        }
        self.pdf.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_and_wrap() {
        assert!((text_width("a", 10.0, false) - 5.56).abs() < 0.01);
        assert!(text_width("Total", 10.0, true) > text_width("Total", 10.0, false));
        let lines = wrap("Le studio cède au client les droits de reproduction", 120.0, 10.0, false);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| text_width(l, 10.0, false) <= 120.0));
        assert_eq!(wrap("a\nb", 100.0, 10.0, false), vec!["a", "b"]);
        assert!(wrap(&"x".repeat(200), 50.0, 10.0, false).len() > 3);
    }

    #[test]
    fn strings_are_escaped_and_encoded() {
        assert_eq!(pdf_string("a(b)\\"), "(a\\(b\\)\\\\)");
        assert_eq!(pdf_string("é€"), "(\\351\\200)");
        assert_eq!(pdf_string("1\u{202f}200"), "(1\\240200)");
        assert_eq!(pdf_string("日"), "(?)");
    }

    #[test]
    fn document_is_well_formed() {
        let mut f = Flow::new("Essai", "Studio");
        for _ in 0..120 {
            f.para("Une ligne de texte assez longue pour tester les sauts de page.", 10.0, false, INK);
        }
        assert!(f.pdf.page_count() >= 2);
        let bytes = f.finish();
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.trim_end().ends_with("%%EOF"));
        // L'offset annoncé par startxref pointe bien sur la table xref.
        let start: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert_eq!(&bytes[start..start + 4], b"xref");
    }
}
