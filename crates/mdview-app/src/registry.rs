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
