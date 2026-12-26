# Preview Handler (painel de pré-visualização do Explorer)

O MDVIEW registra um *preview handler* para `.md` e `.markdown`: ao selecionar um
arquivo Markdown no Explorer, o painel de pré-visualização (Alt+P) mostra o documento
renderizado com o mesmo motor do app, em vez de um texto bruto.

## Como funciona

O painel de pré-visualização do Explorer não renderiza nada por conta própria: ele
carrega um objeto COM que implementa `IPreviewHandler` e entrega a ele o arquivo a
pré-visualizar. O MDVIEW implementa isso na DLL `mdview-preview.dll`
(crate `crates/mdview-preview`), que cria um WebView2 dentro da janela do painel e
carrega o HTML gerado por `mdview-core`.

Pontos que não são óbvios:

- **A DLL roda dentro do `explorer.exe`/`prevhost.exe`.** Um `panic` derrubaria o
  Explorer, então nada na DLL pode entrar em pânico: erros viram `HRESULT` e não há
  `unwrap`. O `panic = "abort"` do workspace é por isso mesmo.
- **A janela do WebView2 só é criada em `DoPreview`**, como manda a documentação da
  Microsoft; em `SetWindow`/`SetRect` nada é criado.
- **O handler é hospedado pelo `prevhost.exe`,** e não dentro do `explorer.exe`.
  Isso vem do `AppID` do Windows "Preview Handler Surrogate Host"
  (`{6d2b5079-2f0b-48dd-ab7f-97cec514d30b}`), cujo `DllSurrogate` aponta para
  `%SystemRoot%\system32\prevhost.exe`. É o `prevhost.exe` que sabe conversar com o
  painel; sem esse `AppID` a ativação falha.
- **A inicialização usa `IInitializeWithFile`** (caminho do arquivo). O
  `IShellItem` não faz parte do `IPreviewHandler` de verdade.

## Registrando

```powershell
mdview --register-preview      # registra a DLL e as extensões
mdview --unregister-preview    # remove e devolve o handler anterior
```

O registro é **por usuário (HKCU)**, sem administrador:

| Chave | Conteúdo |
|---|---|
| `HKCU\Software\Classes\CLSID\{2C6F8A1D-5B47-4E93-9C28-7A1F3D6E0B58}` | nome, `DisplayName`, `AppID`, `EnablePreviewHandler`, `AutomaticallyPreviewUntrustedFiles` |
| `…\CLSID\{2C6F8A1D-…}\InprocServer32` | caminho da `mdview-preview.dll` + `ThreadingModel=Apartment` |
| `HKCU\Software\Classes\.md\shellex\{8895b1c6-b41f-4c1c-a562-0d564250836f}` | o CLSID acima |
| `HKCU\Software\Classes\.markdown\shellex\{8895b1c6-…}` | o CLSID acima |
| `HKCU\Software\Microsoft\Windows\CurrentVersion\PreviewHandlers` | nome do valor = CLSID, conteúdo = nome amigável |

O handler que existia antes (por exemplo, o do PowerToys) fica guardado em
`HKCU\Software\MDVIEW\PreviewHandlerBackup` e é devolvido no `--unregister-preview`.

A DLL precisa estar **ao lado do executável** (`mdview-preview.dll` na mesma pasta do
`mdview.exe`); o `--register-preview` resolve o caminho a partir do próprio `.exe`.

Depois de registrar, reinicie o Explorer (o shell carrega as extensões uma vez só):

```powershell
Stop-Process -Name explorer -Force; Start-Process explorer.exe
```

E habilite o painel de pré-visualização, se ainda não estiver:

```
HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced
    ShowPreviewHandlers = 1   (REG_DWORD)
```

## Smart App Control: a DLL precisa estar assinada

**Este é o detalhe que mais trava a instalação.** O Windows 11 com Smart App Control
ligado (política `VerifiedAndReputableDesktop`) só deixa o `prevhost.exe` carregar
uma DLL de preview handler cuja assinatura seja validada no nível *Enterprise* —
isto é, uma cadeia que termina numa autoridade certificadora raiz confiável **da
máquina**.

Sem isso, o Explorer chama o handler, o `prevhost.exe` tenta carregar a DLL e o
Windows bloqueia com:

> Parte deste aplicativo foi bloqueada — alguns recursos do Windows PowerShell podem
> não funcionar porque não é possível confirmar quem publicou `mdview-preview.dll`.

O registro do handler continua correto; o que falha é só a carga da DLL. Dá para
confirmar no log do Code Integrity:

```powershell
Get-WinEvent -LogName 'Microsoft-Windows-CodeIntegrity/Operational' -MaxEvents 20 |
    Where-Object { $_.Message -match 'mdview-preview' } |
    Select-Object TimeCreated, Id, Message
```

### Como resolver

1. **Desligar o Smart App Control** (Windows Security → Controle de Aplicativos e
   do navegador → Smart App Control → Off) e reiniciar. É o caminho mais simples,
   mas a máquina passa a permitir qualquer código não assinado.
2. **Assinar a DLL** com uma cadeia confiável da máquina. O script
   `tools/sign-preview-dll.ps1` cria uma CA local de uso restrito (só assinatura de
   código), instala a raiz no store confiável da máquina e assina a DLL:

   ```powershell
   # como administrador
   powershell -ExecutionPolicy Bypass -File .\tools\sign-preview-dll.ps1
   ```

   A assinatura é por máquina: a DLL precisa ser re-assinada depois de cada build.

O executável `mdview.exe` não é afetado: EXE não assinado é permitido pelo Smart App
Control (o que dispara é o aviso do SmartScreen na primeira execução).

## Diagnóstico

Definindo a variável de ambiente `MDVIEW_PREVIEW_LOG=1`, a DLL grava um log com
cada chamada COM (`DllGetClassObject`, `CreateInstance`, `Initialize`, `SetWindow`,
`SetRect`, `DoPreview`, `Unload`):

```
C:\local\bin\mdview-preview.log
%TEMP%\mdview-preview.log
```

Sem a variável, nada é escrito e nenhum arquivo é criado.

O crate tem um teste de ponta a ponta que reproduz a sequência do shell
(`DllGetClassObject` → `CreateInstance` → `Initialize` → `SetWindow` → `SetRect` →
`DoPreview`) numa janela real e confere o WebView2 filho:

```powershell
cargo test -p mdview-preview --release
```
