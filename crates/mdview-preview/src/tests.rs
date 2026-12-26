//! Testes do preview handler: reproduzem a sequência exata do shell
//! (`DllGetClassObject` → `CreateInstance` → `Initialize` → `SetWindow` →
//! `SetRect` → `DoPreview`) e conferem que o preview é renderizado.

use super::*;
use windows::core::{w, Interface};
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, HGDIOBJ,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowExW, GetWindowRect,
    PeekMessageW, RegisterClassW, SetForegroundWindow, ShowWindow, TranslateMessage, MSG,
    PM_REMOVE, PW_RENDERFULLCONTENT, SW_SHOW, WINDOW_EX_STYLE, WM_QUIT, WNDCLASSW,
    WS_EX_TOPMOST, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW,
};

unsafe extern "system" fn host_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Janela que hospeda o preview, como o painel do Explorer.
fn host_window(width: i32, height: i32) -> HWND {
    unsafe {
        let hinstance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class = w!("MDViewPreviewHost");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(host_proc),
            hInstance: hinstance,
            lpszClassName: class,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        CreateWindowExW(
            WINDOW_EX_STYLE(WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0),
            class,
            w!("preview"),
            WS_OVERLAPPEDWINDOW,
            80,
            80,
            width,
            height,
            None,
            None,
            Some(hinstance),
            None,
        )
        .expect("não foi possível criar a janela de teste")
    }
}

/// Bomba as mensagens da thread, como o Explorer faz com o painel.
fn pump(seconds: u32) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds as u64);
    while std::time::Instant::now() < deadline {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Captura a área da janela e grava um BMP, para conferir o resultado na tela.
/// `use_print` usa `PrintWindow` (funciona com a janela encoberta); senão copia a
/// tela, o que exige a janela visível por cima.
fn save_capture(hwnd: HWND, out: &Path, use_print: bool) -> bool {
    unsafe {
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc).is_err() {
            return false;
        }
        let width = rc.right - rc.left;
        let height = rc.bottom - rc.top;
        if width <= 0 || height <= 0 {
            return false;
        }
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // de cima para baixo
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(Some(mem), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            return false;
        };
        if bits.is_null() {
            return false;
        }
        let old = SelectObject(mem, HGDIOBJ(hbmp.0));
        if use_print {
            let _ = PrintWindow(hwnd, mem, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT));
        } else {
            let _ = BitBlt(
                mem,
                0,
                0,
                width,
                height,
                Some(screen),
                rc.left,
                rc.top,
                SRCCOPY,
            );
        }
        SelectObject(mem, old);
        // Copia os pixels antes de liberar o bitmap: o DIB é destruído no
        // `DeleteObject` e o buffer ficaria apontando para memória liberada.
        let pixels = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize)
            .to_vec();
        ReleaseDC(None, screen);
        let _ = DeleteDC(mem);
        let _ = DeleteObject(HGDIOBJ(hbmp.0));

        let mut file = Vec::with_capacity(54 + pixels.len());
        // BITMAPFILEHEADER: bfType, bfSize, bfReserved1, bfReserved2, bfOffBits (14 bytes)
        file.extend_from_slice(b"BM");
        file.extend_from_slice(&((54 + pixels.len()) as u32).to_le_bytes());
        file.extend_from_slice(&0u16.to_le_bytes()); // reservado
        file.extend_from_slice(&0u16.to_le_bytes()); // reservado
        file.extend_from_slice(&54u32.to_le_bytes()); // início dos pixels
        // BITMAPINFOHEADER
        file.extend_from_slice(&40u32.to_le_bytes());
        file.extend_from_slice(&width.to_le_bytes());
        file.extend_from_slice(&(-height).to_le_bytes());
        file.extend_from_slice(&1u16.to_le_bytes()); // planos
        file.extend_from_slice(&32u16.to_le_bytes()); // bits por pixel
        file.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        file.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
        file.extend_from_slice(&[0u8; 16]); // resolução e cores
        file.extend_from_slice(&pixels);
        std::fs::write(out, file).is_ok()
    }
}

/// Reproduz a sequência exata do shell: DllGetClassObject → CreateInstance →
/// Initialize → SetWindow → SetRect → DoPreview, e confere que o preview
/// realmente apareceu na janela.
#[test]
fn preview_handler_renders_markdown() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let hwnd = host_window(900, 700);

        let mut ppv: *mut c_void = ptr::null_mut();
        let hr = DllGetClassObject(
            &CLSID_MDVIEW_PREVIEW,
            &<IClassFactory as Interface>::IID,
            &mut ppv,
        );
        assert!(hr.is_ok(), "DllGetClassObject falhou: {hr:?}");
        let factory: IClassFactory = IUnknown::from_raw(ppv)
            .cast()
            .expect("QueryInterface de IClassFactory falhou");

        let handler: IPreviewHandler = factory
            .CreateInstance(None::<&IUnknown>)
            .expect("CreateInstance falhou");
        let init: IInitializeWithFile = handler
            .cast()
            .expect("QueryInterface de IInitializeWithFile falhou");

        let md =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/amostra.md");
        let wide: Vec<u16> = md
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        init.Initialize(PCWSTR(wide.as_ptr()), 0)
            .expect("Initialize falhou");

        let rect = RECT {
            left: 0,
            top: 0,
            right: 900,
            bottom: 700,
        };
        handler.SetWindow(hwnd, &rect).expect("SetWindow falhou");
        handler.SetRect(&rect).expect("SetRect falhou");
        handler.DoPreview().expect("DoPreview falhou");

        // O WebView2 precisa de alguns instantes para renderizar.
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        pump(8);

        let child = FindWindowExW(Some(hwnd), None, PCWSTR::null(), PCWSTR::null());
        assert!(child.is_ok(), "o WebView2 não criou janela filha");

        let out =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/preview-test.bmp");
        assert!(save_capture(hwnd, &out, true), "falha ao capturar com PrintWindow");
        let out2 = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/preview-test-screen.bmp");
        let _ = save_capture(hwnd, &out2, false);

        handler.Unload().expect("Unload falhou");
    }
}
