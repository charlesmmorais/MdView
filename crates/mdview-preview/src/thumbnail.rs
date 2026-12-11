//! Provedor de miniaturas do Explorer: a primeira página do documento como imagem.
//!
//! O Explorer (num `dllhost.exe` isolado) entrega o arquivo por stream e pede um
//! `HBITMAP` com o lado maior igual a `cx`. O desenho é feito pelo `mdview-thumb`,
//! em Rust puro: nada de janela, WebView ou laço de mensagens, então pode rodar em
//! qualquer thread.

use mdview_thumb::Fonts;
use std::{
    ffi::c_void,
    sync::{Mutex, OnceLock},
};
use windows::Win32::{
    Foundation::{E_FAIL, E_POINTER, E_UNEXPECTED},
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS, HBITMAP,
    },
    System::Com::IStream,
    UI::Shell::{
        IThumbnailProvider, IThumbnailProvider_Impl, PropertiesSystem::IInitializeWithStream,
        PropertiesSystem::IInitializeWithStream_Impl, WTS_ALPHATYPE, WTSAT_RGB,
    },
};
use windows_core::{Error, Ref, Result, implement};

/// Só o começo do documento importa para a primeira página.
const READ_LIMIT: usize = 512 * 1024;

#[implement(IThumbnailProvider, IInitializeWithStream)]
#[derive(Default)]
pub struct Thumbnail {
    text: Mutex<Option<String>>,
}

/// Fontes do sistema, carregadas uma vez por processo.
fn fonts() -> Option<&'static Fonts> {
    static FONTS: OnceLock<Option<Fonts>> = OnceLock::new();
    FONTS.get_or_init(Fonts::system).as_ref()
}

impl IInitializeWithStream_Impl for Thumbnail_Impl {
    fn Initialize(&self, pstream: Ref<IStream>, _grfmode: u32) -> Result<()> {
        let stream = pstream.ok()?;
        let mut bytes = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        while bytes.len() < READ_LIMIT {
            let mut read = 0u32;
            let hr =
                unsafe { stream.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut read)) };
            if hr.is_err() {
                return Err(hr.into());
            }
            if read == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..read as usize]);
        }
        // Corta num limite de caractere válido.
        let text = String::from_utf8_lossy(&bytes);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned();
        *self.text.lock().map_err(|_| Error::from(E_UNEXPECTED))? = Some(text);
        Ok(())
    }
}

impl IThumbnailProvider_Impl for Thumbnail_Impl {
    fn GetThumbnail(
        &self,
        cx: u32,
        phbmp: *mut HBITMAP,
        pdwalpha: *mut WTS_ALPHATYPE,
    ) -> Result<()> {
        if phbmp.is_null() || pdwalpha.is_null() {
            return Err(E_POINTER.into());
        }
        let text = self
            .text
            .lock()
            .map_err(|_| Error::from(E_UNEXPECTED))?
            .clone()
            .ok_or(Error::from(E_UNEXPECTED))?;
        let fonts = fonts().ok_or(Error::from(E_FAIL))?;
        let image = mdview_thumb::render(&text, cx, fonts).ok_or(Error::from(E_FAIL))?;

        // DIB de 32 bits, de cima para baixo (altura negativa), em BGRA.
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: image.width as i32,
                biHeight: -(image.height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }?;
        if bits.is_null() {
            return Err(E_FAIL.into());
        }
        // SAFETY: o DIB tem exatamente largura × altura × 4 bytes.
        let dst = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), image.rgba.len()) };
        for (d, s) in dst.chunks_exact_mut(4).zip(image.rgba.chunks_exact(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = 255;
        }
        unsafe {
            *phbmp = bitmap;
            *pdwalpha = WTSAT_RGB;
        }
        Ok(())
    }
}
