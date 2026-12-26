//! Integração com o Windows Explorer, só no escopo do usuário (HKCU, sem administrador):
//! associação `.md`/`.markdown`, verbo "Abrir com MDVIEW" e entrada em "Abrir com".
//!
//! O Windows 10/11 protege a escolha de app padrão (UserChoice); por isso o registro
//! torna o MDVIEW *disponível*, e a troca do padrão continua sendo uma ação do usuário
//! em Configurações > Apps > Apps padrão.

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

const PROGID: &str = "MDView.Markdown";
const APP_EXE: &str = "mdview.exe";
const EXTENSIONS: &[&str] = &[".md", ".markdown"];

/// CLSID do preview handler do MDVIEW (DLL `mdview-preview.dll`).
const PREVIEW_CLSID: &str = "{2C6F8A1D-5B47-4E93-9C28-7A1F3D6E0B58}";
/// AppID do "Preview Handler Surrogate Host" (chave do Windows). O Explorer ativa o
/// handler através dela: o COM hospeda a DLL no `prevhost.exe`, que é quem sabe
/// conversar com o `IPreviewHandler` do painel de pré-visualização.
const PREVIEW_APPID: &str = "{6d2b5079-2f0b-48dd-ab7f-97cec514d30b}";
/// Subchave de shell extension onde o Explorer procura o preview handler.
const PREVIEW_SHELLEX: &str = r"shellex\{8895b1c6-b41f-4c1c-a562-0d564250836f}";
/// Onde fica a lista de preview handlers do shell.
const PREVIEW_HANDLERS: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\PreviewHandlers";
/// Chave onde fica guardado o handler anterior, para desfazer a troca depois.
const PREVIEW_BACKUP: &str = r"HKCU\Software\MDVIEW\PreviewHandlerBackup";

fn classes(sub: &str) -> String {
    format!(r"HKCU\Software\Classes\{sub}")
}

/// `reg add key [/v name] /d data /f`. `name = None` grava o valor padrão.
fn reg_set(key: &str, name: Option<&str>, data: &str) -> io::Result<()> {
    let mut cmd = Command::new("reg");
    cmd.arg("add").arg(key);
    match name {
        Some(n) => cmd.args(["/v", n]),
        None => cmd.arg("/ve"),
    };
    let status = cmd.args(["/d", data, "/f"]).stdout(Stdio::null()).status()?;
    check(status.success(), format!("reg add {key}"))
}

fn reg_delete_key(key: &str) -> io::Result<()> {
    // Ausência da chave não é erro: desregistrar algo nunca registrado é válido.
    let _ = Command::new("reg").args(["delete", key, "/f"]).stdout(Stdio::null()).status()?;
    Ok(())
}

/// `reg add key /v name /t REG_DWORD /d data /f`.
fn reg_set_dword(key: &str, name: &str, data: u32) -> io::Result<()> {
    let status = Command::new("reg")
        .args([
            "add",
            key,
            "/v",
            name,
            "/t",
            "REG_DWORD",
            "/d",
            &data.to_string(),
            "/f",
        ])
        .stdout(Stdio::null())
        .status()?;
    check(status.success(), format!("reg add {key} /v {name}"))
}

/// Lê o valor padrão de uma chave; `None` se não existir.
fn reg_default(key: &str) -> Option<String> {
    let out = Command::new("reg").args(["query", key, "/ve"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .find(|l| l.contains("REG_SZ"))
        .and_then(|l| l.split("REG_SZ").nth(1))
        .map(|v| v.trim().to_string())
}

/// Lê um valor nomeado de uma chave; `None` se não existir.
fn reg_get(key: &str, name: &str) -> Option<String> {
    let out = Command::new("reg")
        .args(["query", key, "/v", name])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .find(|l| l.contains("REG_"))
        .and_then(|l| l.split("REG_").nth(1))
        .and_then(|rest| rest.split_whitespace().last())
        .map(|v| v.trim().to_string())
}

fn check(ok: bool, what: String) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(format!("falhou: {what}")))
    }
}

/// Registra o MDVIEW. `set_default = false` (`--register --no-default`) não mexe no app padrão
/// de `.md`/`.markdown`: o verbo "Abrir com MDVIEW" e a entrada em "Abrir com" continuam disponíveis.
pub fn register(exe: &Path, set_default: bool) -> io::Result<()> {
    let exe = exe.to_string_lossy();
    let command = format!("\"{exe}\" \"%1\"");

    // ProgID próprio do MDVIEW.
    reg_set(&classes(PROGID), None, "Documento Markdown (MDVIEW)")?;
    // Ícone de documento: recurso de ID 2 embutido pelo build.rs (`-2` = por ID, não por índice).
    reg_set(&classes(&format!(r"{PROGID}\DefaultIcon")), None, &format!("{exe},-2"))?;
    reg_set(&classes(&format!(r"{PROGID}\shell\open")), None, "Abrir com MDVIEW")?;
    reg_set(&classes(&format!(r"{PROGID}\shell\open\command")), None, &command)?;

    // Entrada em "Abrir com" (aparece mesmo sem ser o padrão).
    let app = format!(r"Applications\{APP_EXE}");
    reg_set(&classes(&format!(r"{app}\shell\open\command")), None, &command)?;
    for ext in EXTENSIONS {
        reg_set(&classes(&format!(r"{app}\SupportedTypes")), Some(ext), "")?;
        if set_default {
            reg_set(&classes(ext), None, PROGID)?;
        }
    }
    // Atalho de contexto explícito: "Abrir com MDVIEW" também quando outro app é o padrão.
    for ext in EXTENSIONS {
        let verb = classes(&format!(r"SystemFileAssociations\{ext}\shell\MDVIEW"));
        reg_set(&verb, None, "Abrir com MDVIEW")?;
        reg_set(&verb, Some("Icon"), &format!("{exe},0"))?;
        reg_set(&format!(r"{verb}\command"), None, &command)?;
    }
    Ok(())
}

pub fn unregister() -> io::Result<()> {
    reg_delete_key(&classes(PROGID))?;
    reg_delete_key(&classes(&format!(r"Applications\{APP_EXE}")))?;
    for ext in EXTENSIONS {
        reg_delete_key(&classes(&format!(r"SystemFileAssociations\{ext}\shell\MDVIEW")))?;
        // Só remove a associação se ainda apontar para o MDVIEW (não mexe em outro app).
        if reg_default(&classes(ext)).as_deref() == Some(PROGID) {
            let _ = Command::new("reg")
                .args(["delete", &classes(ext), "/ve", "/f"])
                .status()?;
        }
    }
    Ok(())
}

/// Registra o preview handler do MDVIEW: o painel de pré-visualização do Explorer
/// (Alt+P) passa a abrir o `.md` renderizado pelo MDVIEW.
///
/// `dll` é o caminho absoluto da `mdview-preview.dll`. O registro é por usuário
/// (HKCU), sem precisar de administrador.
pub fn register_preview(dll: &Path) -> io::Result<()> {
    let dll = dll.to_string_lossy();

    // O CLSID do objeto COM, com o caminho da DLL.
    let clsid_key = classes(&format!(r"CLSID\{PREVIEW_CLSID}"));
    reg_set(&clsid_key, None, "MDVIEW Preview Handler")?;
    reg_set(&clsid_key, Some("DisplayName"), "MDVIEW Preview Handler")?;
    reg_set(&format!(r"{clsid_key}\InprocServer32"), None, &dll)?;
    reg_set(
        &format!(r"{clsid_key}\InprocServer32"),
        Some("ThreadingModel"),
        "Apartment",
    )?;
    // A DLL é hospedada pelo `prevhost.exe` (e não dentro do `explorer.exe`): é esse
    // surrogate que conversa com o painel de pré-visualização. O AppID do Windows
    // "Preview Handler Surrogate Host" é quem aponta para ele.
    reg_set(&clsid_key, Some("AppID"), PREVIEW_APPID)?;
    ensure_surrogate_appid()?;
    // Opt-in do handler para o painel de pré-visualização e para arquivos sem
    // assinatura confiável (mesmos valores dos preview handlers do Windows).
    reg_set_dword(&clsid_key, "EnablePreviewHandler", 1)?;
    reg_set_dword(&clsid_key, "AutomaticallyPreviewUntrustedFiles", 1)?;

    // O Explorer procura o handler em `ProgID\shellex\{8895b1c6-...}`. Registra no
    // ProgID do MDVIEW e nas extensões, para o preview funcionar mesmo quando outro
    // app é o padrão de `.md`.
    for progid in [PROGID, ".md", ".markdown"] {
        let key = classes(&format!(r"{progid}\{PREVIEW_SHELLEX}"));
        // Guarda o handler anterior para devolver a troca no `--unregister-preview`.
        if let Some(previous) = reg_default(&key) {
            if previous != PREVIEW_CLSID {
                reg_set(&backup_key(&key), None, &previous)?;
            }
        }
        reg_set(&key, None, PREVIEW_CLSID)?;
    }

    // Lista de preview handlers do shell: o nome do valor é o CLSID e o conteúdo é o
    // nome amigável — o mesmo formato dos preview handlers do Windows e do PowerToys.
    reg_set(PREVIEW_HANDLERS, Some(PREVIEW_CLSID), "MDVIEW Preview Handler")?;
    Ok(())
}

/// Garante que o AppID do surrogate exista apontando para o `prevhost.exe`.
/// O Windows já traz essa chave em HKLM; ela é recriada no HKCU só se faltar,
/// para o registro continuar funcionando sem administrador.
fn ensure_surrogate_appid() -> io::Result<()> {
    let machine = format!(r"HKLM\SOFTWARE\Classes\AppID\{PREVIEW_APPID}");
    if reg_get(&machine, "DllSurrogate").is_some() {
        return Ok(());
    }
    let key = classes(&format!(r"AppID\{PREVIEW_APPID}"));
    reg_set(&key, None, "Preview Handler Surrogate Host")?;
    let status = Command::new("reg")
        .args([
            "add",
            &key,
            "/v",
            "DllSurrogate",
            "/t",
            "REG_EXPAND_SZ",
            "/d",
            r"%SystemRoot%\system32\prevhost.exe",
            "/f",
        ])
        .stdout(Stdio::null())
        .status()?;
    check(status.success(), format!("reg add {key} /v DllSurrogate"))
}

/// Remove o preview handler do MDVIEW e devolve o handler anterior, se houver.
pub fn unregister_preview() -> io::Result<()> {
    reg_delete_key(&classes(&format!(r"CLSID\{PREVIEW_CLSID}")))?;

    for progid in [PROGID, ".md", ".markdown"] {
        let key = classes(&format!(r"{progid}\{PREVIEW_SHELLEX}"));
        // Só mexe onde ainda é o MDVIEW (não apaga o handler de outro app).
        if reg_default(&key).as_deref() != Some(PREVIEW_CLSID) {
            continue;
        }
        let _ = Command::new("reg")
            .args(["delete", &key, "/ve", "/f"])
            .status()?;
        let backup = backup_key(&key);
        if let Some(previous) = reg_default(&backup) {
            let _ = reg_set(&key, None, &previous);
            let _ = Command::new("reg")
                .args(["delete", &backup, "/ve", "/f"])
                .status()?;
        }
    }

    let _ = Command::new("reg")
        .args(["delete", PREVIEW_HANDLERS, "/v", PREVIEW_CLSID, "/f"])
        .status()?;
    Ok(())
}

/// Chave onde fica guardado o handler que o MDVIEW substituiu.
fn backup_key(target: &str) -> String {
    // As barras invertidas viram "/" porque o nome do valor é o caminho da chave.
    format!(r"{PREVIEW_BACKUP}\{}", target.replace('\\', "/"))
}
