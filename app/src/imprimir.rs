//! Boletas por la impresora predeterminada de Windows, con las medidas de la app anterior del salón:
//! Lucida Console de 9 puntos y 67 mm de ancho, que cabe entero en el rollo de 80.

use crate::{Res, wide};
use std::path::Path;
use std::ptr::null;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Graphics::Printing::GetDefaultPrinterW;
use windows_sys::Win32::Storage::Xps::{DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};

/// De un bit por punto: en papel térmico los grises y los rellenos salen como una mancha.
pub const LOGO: &[u8] = include_bytes!("../logo.bmp");
/// Instagram, Facebook y el nombre del salón. Mide 352 puntos: cabe justo en el rollo de 58 mm.
pub const SOCIAL: &[u8] = include_bytes!("../redes.bmp");

pub struct Paper {
    pub width: i32,
    pub height: i32,
    pub dpi: i32,
}

fn default_printer() -> Res<Vec<u16>> {
    let (mut name, mut len) = ([0u16; 512], 512u32);
    // SAFETY: `len` es el tamaño real de `name`.
    if unsafe { GetDefaultPrinterW(name.as_mut_ptr(), &mut len) } == 0 {
        return Err("Windows no tiene una impresora predeterminada".into());
    }
    Ok(name.to_vec())
}

/// Con `file`, imprime a un PDF: así la prueba nunca gasta papel.
pub fn ticket(lines: &[&str], social: bool, file: Option<&Path>) -> Res<()> {
    let printer = if file.is_some() { wide("Microsoft Print to PDF") } else { default_printer()? };
    let (title, file) = (wide("Boleta 7 Oriente"), file.map(|f| wide(&f.to_string_lossy())));
    // SAFETY: los textos terminan en cero y viven hasta EndDoc; `dc` se libera una sola vez, al final.
    unsafe {
        let dc = CreateDCW(null(), printer.as_ptr(), null(), null());
        if dc.is_null() {
            return Err("La impresora predeterminada no responde".into());
        }
        let doc = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: title.as_ptr(),
            lpszOutput: file.as_ref().map_or(null(), |f| f.as_ptr()),
            lpszDatatype: null(),
            fwType: 0,
        };
        let sent = StartDocW(dc, &doc) > 0 && {
            let paper = Paper {
                width: GetDeviceCaps(dc, HORZRES as _),
                height: GetDeviceCaps(dc, VERTRES as _),
                dpi: GetDeviceCaps(dc, LOGPIXELSX as _),
            };
            let started = StartPage(dc) > 0;
            if started {
                draw(dc, &paper, lines, social);
            }
            started && EndPage(dc) > 0 && EndDoc(dc) > 0
        };
        DeleteDC(dc);
        if sent { Ok(()) } else { Err("La impresora no aceptó la boleta".into()) }
    }
}

/// Dibuja la boleta. Cada letra va en su columna, así ninguna fuente puede salirse del papel.
///
/// # Safety
/// `dc` debe ser válido.
pub unsafe fn draw(dc: HDC, paper: &Paper, lines: &[&str], social: bool) {
    let mm = |n: i32| n * paper.dpi * 10 / 254;
    let cols = lines.iter().map(|l| l.encode_utf16().count()).max().unwrap_or(1).max(1) as i32;
    // La térmica imprime menos de lo que declara Windows: 67 mm sin margen cortaba el último dígito.
    let step = (mm(if cols > 32 { 62 } else { 45 }).min(paper.width - 2 * mm(2)) / cols).max(1);
    let x = mm(2).min((paper.width - step * cols) / 2).max(0);
    let mut y = mm(3);

    // Centra la imagen en `y` y devuelve su alto.
    let image = |bmp: &[u8], y: i32| {
        let int = |at: usize| i32::from_le_bytes([bmp[at], bmp[at + 1], bmp[at + 2], bmp[at + 3]]);
        let (bits, w, h) = (int(10) as usize, int(18), int(22));
        let info: Vec<i32> = (14..bits).step_by(4).map(int).collect(); // copia alineada de la cabecera y la paleta
        let (dw, dh) = (w * paper.dpi / 203, h * paper.dpi / 203); // punto por punto en una térmica de 203 ppp
        // SAFETY: `info` y `bmp` son un BMP completo de w x h.
        unsafe { StretchDIBits(dc, x + (step * cols - dw) / 2, y, dw, dh, 0, 0, w, h, bmp[bits..].as_ptr().cast(), info.as_ptr().cast(), DIB_RGB_COLORS, SRCCOPY) };
        dh
    };
    let face = wide("Lucida Console");
    // SAFETY: `face` termina en cero; `gaps` tiene un ancho por letra.
    unsafe {
        let font = CreateFontW(
            -(step * 1000 / 602), step, 0, 0, FW_NORMAL as _, 0, 0, 0, DEFAULT_CHARSET as _, OUT_TT_PRECIS as _, CLIP_DEFAULT_PRECIS as _,
            NONANTIALIASED_QUALITY as _, (FIXED_PITCH | FF_MODERN) as _, face.as_ptr(),
        );
        let old = SelectObject(dc, font as _);
        let mut m: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(dc, &mut m);
        let row = m.tmHeight + m.tmExternalLeading;
        for (i, line) in lines.iter().enumerate() {
            // La primera línea es la fecha: va sobre el logo.
            if i == 1 {
                y += image(LOGO, y + mm(2)) + mm(5);
            }
            if y + row > paper.height {
                EndPage(dc);
                StartPage(dc);
                y = mm(3);
            }
            let text: Vec<u16> = line.encode_utf16().collect();
            let gaps = vec![step; text.len()];
            ExtTextOutW(dc, x, y, 0, null(), text.as_ptr(), text.len() as u32, gaps.as_ptr());
            y += row;
        }
        if social {
            if y + mm(8) > paper.height {
                EndPage(dc);
                StartPage(dc);
                y = mm(1);
            }
            image(SOCIAL, y + mm(2));
        }
        SelectObject(dc, old);
        DeleteObject(font as _);
    }
}
