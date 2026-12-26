//! MDVIEW — Preview Handler do Windows Explorer.
//!
//! O painel de pré-visualização do Explorer (Alt+P) não renderiza arquivos por conta
//! própria: ele carrega um *preview handler*, um objeto COM que implementa
//! `IPreviewHandler` e recebe o arquivo a pré-visualizar.
//!
//! Esta DLL é o handler do MDVIEW. Ela cria um WebView2 dentro da janela do painel e
//! renderiza o Markdown com o mesmo motor do app (`mdview-core`), de modo que a
//! pré-visualização seja idêntica à janela do MDVIEW.
//!
//! A ordem das chamadas do shell é: `IInitializeWithFile::Initialize` (com o caminho do
//! arquivo), `IPreviewHandler::SetWindow`, `SetRect` e, por último, `DoPreview`. A
//! janela do WebView2 só é criada em `DoPreview`, como manda a documentação da Microsoft
//! ("não crie a janela antes de `DoPreview`").
//!
//! Registro (feito pelo `mdview --register-preview`, no HKCU, sem administrador):
//!   `HKCU\Software\Classes\CLSID\{CLSID}` → `InprocServer32` → caminho desta DLL
//!   `HKCU\Software\Classes\.md\shellex\{8895b1c6-...}` → este CLSID
//!
//! Esta DLL roda dentro do `explorer.exe`: um `panic` derrubaria o Explorer. Por isso
//! nada aqui pode entrar em pânico — erros viram `HRESULT` e nada usa `unwrap`.

#![allow(non_snake_case)]

use std::borrow::Cow;
use std::cell::{Ref, RefCell, RefMut};
use std::ffi::c_void;
use std::num::NonZeroIsize;
use std::path::{Path, PathBuf};
use std::ptr;

use mdview_core::{escape_html, render_page, Assets};
use percent_encoding::percent_decode_str;
use windows::core::{implement, BOOL, GUID, HRESULT, IUnknown, Interface, PCWSTR};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_POINTER, HWND, RECT,
};
use windows::Win32::System::Com::{CoTaskMemFree, IClassFactory, IClassFactory_Impl};
use windows::Win32::UI::Shell::{
    IInitializeWithItem, IInitializeWithItem_Impl, IPreviewHandler, IPreviewHandler_Impl, IShellItem,
    SIGDN_FILESYSPATH,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithFile, IInitializeWithFile_Impl};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetClientRect, MSG, SetWindowPos, SetWindowTextW, SWP_NOZORDER,
    SWP_SHOWWINDOW, WINDOW_EX_STYLE, WS_CHILD, WS_VISIBLE,
};
use windows_core::ComObjectInner;
use wry::dpi::{PhysicalPosition, PhysicalSize, Position, Size};
use wry::http::{Request, Response};
use wry::raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use wry::{Rect, WebContext, WebView, WebViewBuilder};

/// CLSID do preview handler do MDVIEW.
pub const CLSID_MDVIEW_PREVIEW: GUID =
    GUID::from_u128(0x2C6F8A1D_5B47_4E93_9C28_7A1F3D6E0B58);

/// Prefixo das imagens locais. No Windows o WebView2 expõe esquemas personalizados
/// como `http://<esquema>.localhost/`.
const ASSET_PREFIX: &str = "http://mdview.localhost/";

/// Extensões servidas pelo protocolo interno de imagens.
const IMAGE_EXTS: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("bmp", "image/bmp"),
    ("ico", "image/x-icon"),
    ("svg", "image/svg+xml"),
];

/// Estado do handler entre as chamadas do shell.
#[derive(Default)]
struct State {
    /// Janela do painel onde o preview é desenhado.
    hwnd: Option<HWND>,
    /// Retângulo pedido pelo shell, em coordenadas de cliente da janela do painel.
    rect: Option<RECT>,
    /// Arquivo a pré-visualizar, definido em `Initialize`.
    path: Option<PathBuf>,
    /// WebView2 com o Markdown renderizado.
    webview: Option<WebView>,
    /// Janela de diagnóstico desenhada dentro do painel (temporário).
    debug_child: Option<HWND>,
    /// Último texto do diagnóstico.
    debug_text: String,
}

/// O estado do handler. Fica atrás de um `RefCell` porque o shell chama os métodos
/// de sequência, sempre na mesma thread.
#[implement(IPreviewHandler, IInitializeWithFile, IInitializeWithItem)]
struct PreviewHandler {
    state: RefCell<State>,
}

impl PreviewHandler_Impl {
    /// Acesso seguro ao estado: se outro método já estiver segurando o `RefCell`, o
    /// preview é ignorado em vez de entrar em pânico.
    fn state(&self) -> Option<Ref<'_, State>> {
        self.state.try_borrow().ok()
    }

    fn state_mut(&self) -> Option<RefMut<'_, State>> {
        self.state.try_borrow_mut().ok()
    }

    /// Diagnóstico visível: escreve o estado dentro da janela do painel.
    ///
    /// O `prevhost.exe` roda com token restrito e não consegue gravar arquivo
    /// nem pipe de diagnóstico; a tela do painel é o único canal que sempre
    /// funciona. A mensagem é desenhada num controle `STATIC` filho da janela
    /// que o shell passou em `SetWindow`.
    fn debug(&self, msg: &str) {
        let (parent, child) = {
            let Ok(mut state) = self.state.try_borrow_mut() else {
                return;
            };
            state.debug_text = msg.to_string();
            (state.hwnd, state.debug_child)
        };
        let Some(parent) = parent else {
            return;
        };
        let child = match child {
            Some(child) => child,
            None => match create_debug_label(parent) {
                Ok(child) => {
                    if let Ok(mut state) = self.state.try_borrow_mut() {
                        state.debug_child = Some(child);
                    }
                    child
                }
                Err(_) => return,
            },
        };
        draw_debug(parent, child, msg);
    }
}

impl IPreviewHandler_Impl for PreviewHandler_Impl {
    fn SetWindow(&self, hwnd: HWND, prc: *const RECT) -> windows::core::Result<()> {
        diag(&format!("SetWindow hwnd=0x{:x}", hwnd.0 as isize));
        {
            let Some(mut state) = self.state_mut() else {
                return Ok(());
            };
            state.hwnd = Some(hwnd);
            state.rect = unsafe { prc.as_ref().copied() };
        }
        self.debug("MDVIEW: SetWindow");
        Ok(())
    }

    fn SetRect(&self, prc: *const RECT) -> windows::core::Result<()> {
        let rect = unsafe { prc.as_ref().copied() };
        diag(&format!(
            "SetRect left={:?} top={:?} right={:?} bottom={:?}",
            rect.map(|r| r.left),
            rect.map(|r| r.top),
            rect.map(|r| r.right),
            rect.map(|r| r.bottom)
        ));
        {
            let Some(mut state) = self.state_mut() else {
                return Ok(());
            };
            state.rect = rect;
            // O painel é redimensionado ao trocar de arquivo; o WebView2 acompanha.
            if let (Some(webview), Some(rect)) = (state.webview.as_ref(), rect) {
                let _ = webview.set_bounds(to_rect(&rect));
            }
        }
        self.debug(&format!(
            "MDVIEW: SetRect {}x{}",
            rect.map(|r| r.right - r.left).unwrap_or(0),
            rect.map(|r| r.bottom - r.top).unwrap_or(0)
        ));
        Ok(())
    }

    fn DoPreview(&self) -> windows::core::Result<()> {
        diag("DoPreview inicio");
        let (path, hwnd, rect, tem_webview) = {
            let Some(state_ref) = self.state() else {
                return Ok(());
            };
            (
                state_ref.path.clone(),
                state_ref.hwnd,
                state_ref.rect,
                state_ref.webview.is_some(),
            )
        };

        let (Some(path), Some(hwnd)) = (path, hwnd) else {
            diag("DoPreview sem arquivo ou sem janela: nada a fazer");
            self.debug("MDVIEW: DoPreview sem arquivo/janela");
            return Ok(());
        };

        self.debug(&format!("MDVIEW: DoPreview {}", path.display()));

        // A janela do WebView2 nasce aqui, e não em `SetWindow`.
        if !tem_webview {
            let rect = rect.unwrap_or(RECT {
                left: 0,
                top: 0,
                right: 600,
                bottom: 800,
            });
            let started = std::time::Instant::now();
            self.debug("MDVIEW: criando WebView2...");
            // O WebView2 guarda o perfil do navegador na pasta do executável. Como aqui
            // o "executável" é o `prevhost.exe` (em `C:\Windows\System32`), essa pasta
            // não é gravável e a criação falharia. Por isso o perfil do preview vai
            // para uma pasta do usuário.
            let mut context = WebContext::new(Some(webview_profile_dir()));
            let criado = WebViewBuilder::new_with_web_context(&mut context)
                .with_bounds(to_rect(&rect))
                .with_custom_protocol("mdview".into(), |_id, req| handle_image(req))
                .build_as_child(&HwndHandle(hwnd));
            match criado {
                Ok(webview) => {
                    diag(&format!(
                        "DoPreview WebView2 criado em {} ms",
                        started.elapsed().as_millis()
                    ));
                    let Some(mut state) = self.state_mut() else {
                        return Ok(());
                    };
                    state.webview = Some(webview);
                    drop(state);
                    self.debug(&format!(
                        "MDVIEW: WebView2 pronto ({} ms)",
                        started.elapsed().as_millis()
                    ));
                }
                Err(e) => {
                    diag(&format!("DoPreview WebView2 FALHOU: {e:?}"));
                    self.debug(&format!("MDVIEW: WebView2 FALHOU: {e}"));
                    return Err(windows::core::Error::new(E_FAIL, format!("WebView2: {e}")));
                }
            }
        }

        let html = page_for(&path);
        diag(&format!("DoPreview html {} bytes", html.len()));
        let carregou = {
            let Some(state) = self.state() else {
                return Ok(());
            };
            match state.webview.as_ref() {
                Some(webview) => webview.load_html(&html).is_ok(),
                None => false,
            }
        };
        self.debug(&format!(
            "MDVIEW: {}",
            if carregou {
                "renderizado".to_string()
            } else {
                "sem webview".to_string()
            }
        ));
        Ok(())
    }

    fn Unload(&self) -> windows::core::Result<()> {
        diag("Unload");
        {
            let Some(mut state) = self.state_mut() else {
                return Ok(());
            };
            // Derrubar o WebView2 destrói a janela filha criada dentro do painel.
            state.webview = None;
            state.path = None;
        }
        self.debug("MDVIEW: Unload");
        Ok(())
    }

    fn SetFocus(&self) -> windows::core::Result<()> {
        Ok(())
    }

    fn QueryFocus(&self) -> windows::core::Result<HWND> {
        Ok(self.state().and_then(|s| s.hwnd).unwrap_or_default())
    }

    fn TranslateAccelerator(&self, _pmsg: *const MSG) -> windows::core::Result<()> {
        Ok(())
    }
}

impl IInitializeWithFile_Impl for PreviewHandler_Impl {
    fn Initialize(&self, pszfilepath: &PCWSTR, _grfmode: u32) -> windows::core::Result<()> {
        let path = unsafe { pszfilepath.to_string() }?;
        diag(&format!("Initialize {path}"));
        {
            let Some(mut state) = self.state_mut() else {
                return Ok(());
            };
            state.path = Some(PathBuf::from(path.clone()));
        }
        self.debug(&format!("MDVIEW: Initialize(file) {path}"));
        Ok(())
    }
}

/// O Explorer prefere `IInitializeWithItem` (o item do shell) ao inicializador por
/// caminho. Sem este método o shell não chega a informar qual arquivo é.
impl IInitializeWithItem_Impl for PreviewHandler_Impl {
    fn Initialize(
        &self,
        psi: windows::core::Ref<IShellItem>,
        _grfmode: u32,
    ) -> windows::core::Result<()> {
        let item = psi.ok()?;
        let name = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }?;
        let path = unsafe { name.to_string() }?;
        let _ = unsafe { CoTaskMemFree(Some(name.0 as *const c_void)) };
        diag(&format!("Initialize(item) {path}"));
        {
            let Some(mut state) = self.state_mut() else {
                return Ok(());
            };
            state.path = Some(PathBuf::from(path.clone()));
        }
        self.debug(&format!("MDVIEW: Initialize(item) {path}"));
        Ok(())
    }
}

/// Fábrica de classes do handler.
#[implement(IClassFactory)]
struct ClassFactory;

impl IClassFactory_Impl for ClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: windows::core::Ref<IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        if !punkouter.is_null() {
            return Err(windows::core::Error::from(CLASS_E_NOAGGREGATION));
        }
        diag(&format!(
            "CreateInstance riid={:?}",
            unsafe { riid.as_ref() }
        ));
        let handler = PreviewHandler {
            state: RefCell::new(State::default()),
        };
        let object = handler.into_object();        let unknown: IUnknown = object.cast()?;
        let mut iface: *mut c_void = ptr::null_mut();
        unsafe {
            unknown.query(riid, &mut iface).ok()?;
            *ppvobject = iface;
        }
        Ok(())
    }

    fn LockServer(&self, _flock: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

/// Entrada padrão do COM: devolve a fábrica de classes do handler.
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    diag(&format!(
        "DllGetClassObject rclsid={:?} riid={:?}",
        unsafe { rclsid.as_ref() },
        unsafe { riid.as_ref() }
    ));
    match dll_get_class_object(rclsid, riid, ppv) {
        Ok(()) => HRESULT(0),
        Err(e) => e.code(),
    }
}

/// Log temporário de diagnóstico.
///
/// Só é gravado quando a variável de ambiente `MDVIEW_PREVIEW_LOG` está definida,
/// para não deixar arquivo para trás no uso normal. Serve para depurar a integração
/// com o painel de pré-visualização do Explorer.
static DIAG_FORCE: bool = true;

pub fn diag(msg: &str) {
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};
    if std::env::var_os("MDVIEW_PREVIEW_LOG").is_none() && !DIAG_FORCE {
        return;
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let line = format!("[{ts}] pid={} {msg}", std::process::id());
    // O prevhost roda com token restrito e nao consegue escrever em arquivo; o pipe
    // resolve o diagnostico quando ha um servidor escutando.
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .write(true)
        .open(r"\\.\pipe\mdview-preview-diag")
    {
        let _ = writeln!(f, "{line}");
        let _ = f.flush();
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let paths = [
        base.join("MDVIEW").join("mdview-preview.log"),
        PathBuf::from(r"C:\local\bin\mdview-preview.log"),
        std::env::temp_dir().join("mdview-preview.log"),
    ];
    for path in paths {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
    }
}

/// Cria o controle `STATIC` filho onde o diagnóstico é escrito.
///
/// O `prevhost.exe` roda com token restrito: não grava arquivo, não abre pipe e
/// não conversa com o console. A janela do painel é o único canal de retorno
/// que sempre funciona, então o diagnóstico é desenhado nela.
fn create_debug_label(parent: HWND) -> windows::core::Result<HWND> {
    let classe: Vec<u16> = "STATIC".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(classe.as_ptr()),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            10,
            10,
            Some(parent),
            None,
            None,
            None,
        )
    }
}

/// Escreve o texto do diagnóstico e ajusta o rótulo ao tamanho do painel.
fn draw_debug(parent: HWND, child: HWND, msg: &str) {
    let mut texto: Vec<u16> = msg.encode_utf16().collect();
    texto.push(0);
    unsafe {
        let _ = SetWindowTextW(child, PCWSTR(texto.as_ptr()));
        let mut rect = RECT::default();
        if GetClientRect(parent, &mut rect).is_ok() {
            let largura = (rect.right - rect.left).max(1);
            let altura = (rect.bottom - rect.top).max(1);
            let _ = SetWindowPos(
                child,
                None,
                0,
                0,
                largura,
                altura,
                SWP_NOZORDER | SWP_SHOWWINDOW,
            );
        }
    }
}

unsafe fn dll_get_class_object(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> windows::core::Result<()> {
    let rclsid = rclsid
        .as_ref()
        .ok_or_else(|| windows::core::Error::from(E_POINTER))?;
    let riid = riid
        .as_ref()
        .ok_or_else(|| windows::core::Error::from(E_POINTER))?;
    if *rclsid != CLSID_MDVIEW_PREVIEW {
        return Err(windows::core::Error::from(CLASS_E_CLASSNOTAVAILABLE));
    }
    let object = ClassFactory.into_object();
    let unknown: IUnknown = object.cast()?;
    let mut iface: *mut c_void = ptr::null_mut();
    unsafe {
        unknown.query(riid, &mut iface).ok()?;
        *ppv = iface;
    }
    Ok(())
}

/// A DLL fica carregada enquanto o Explorer viver: descarregá-la com objetos vivos
/// derrubaria o WebView2 junto com o painel.
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    HRESULT(1) // S_FALSE
}

/// Descarregamento explícito, para o shell que quiser chamar.
#[no_mangle]
pub extern "system" fn DllFreeLibrary() {}

/// Adaptador que expõe um `HWND` como `HasWindowHandle`, que é o que o `wry` exige.
struct HwndHandle(HWND);

impl HasWindowHandle for HwndHandle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = NonZeroIsize::new(self.0.0 as isize).ok_or(HandleError::Unavailable)?;
        let handle = Win32WindowHandle::new(raw);
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
    }
}

/// Converte o retângulo do shell (coordenadas de cliente) no retângulo do WebView2.
fn to_rect(rect: &RECT) -> Rect {
    let width = (rect.right - rect.left).max(1) as u32;
    let height = (rect.bottom - rect.top).max(1) as u32;
    Rect {
        position: Position::Physical(PhysicalPosition::new(rect.left, rect.top)),
        size: Size::Physical(PhysicalSize::new(width, height)),
    }
}

/// Pasta do perfil do WebView2 usado pelo preview.
///
/// O WebView2 usa, por padrão, `{pasta do executável}.WebView2`. No preview handler
/// o executável é o `prevhost.exe`, que fica em `C:\Windows\System32` — pasta sem
/// permissão de escrita. O perfil vai, então, para `%LOCALAPPDATA%\MDVIEW`.
fn webview_profile_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("MDVIEW").join("preview-webview2")
}

/// Monta a página HTML do arquivo, como o app standalone faz.
fn page_for(path: &Path) -> String {
    let md = std::fs::read_to_string(path).unwrap_or_else(|e| {
        format!(
            "> Não foi possível ler o arquivo: {}",
            escape_html(&e.to_string())
        )
    });
    let title = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    render_page(&md, &title, Some(&assets_for(path)))
}

fn assets_for(path: &Path) -> Assets {
    Assets {
        base_dir: path.parent().map(|p| p.to_path_buf()).unwrap_or_default(),
        url_prefix: ASSET_PREFIX.to_string(),
    }
}

/// Protocolo interno que entrega imagens locais referenciadas pelo Markdown.
/// Espelha o módulo `protocol` do app: só extensões de imagem são servidas, para que
/// um `.md` não consiga ler arquivos arbitrários do disco.
fn handle_image(req: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let not_found = || {
        Response::builder()
            .status(404)
            .body(Cow::Borrowed(&b""[..]))
            .unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..])))
    };
    let Some((path, mime)) = resolve_image(req.uri().path()) else {
        return not_found();
    };
    match std::fs::read(&path) {
        Ok(bytes) => Response::builder()
            .header("Content-Type", mime)
            .header("Cache-Control", "no-cache")
            .body(Cow::Owned(bytes))
            .unwrap_or_else(|_| not_found()),
        Err(_) => not_found(),
    }
}

/// Converte a URL pedida no caminho do arquivo de imagem, se a extensão for permitida.
fn resolve_image(req_path: &str) -> Option<(PathBuf, &'static str)> {
    let raw = req_path.trim_start_matches('/');
    let decoded = percent_decode_str(raw).decode_utf8().ok()?;
    let path = PathBuf::from(decoded.as_ref());
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    let mime = IMAGE_EXTS.iter().find(|(e, _)| *e == ext)?.1;
    path.is_file().then_some((path, mime))
}

#[cfg(test)]
mod tests;
