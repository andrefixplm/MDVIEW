# Prova de arrastar e soltar com um arraste OLE de verdade (move o mouse; rode com a máquina livre).
#   powershell -STA -File tools\prova-arraste.ps1 -Paths "a.md","pasta"
# Usa o monitor secundário quando existe (menos janelas por cima).
# Pressupõe o MDView já aberto. Arrasta os caminhos de uma janelinha própria para o centro dele.
param([Parameter(Mandatory)][string[]]$Paths)

Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Threading;
using System.Windows.Forms; using System.Drawing;
public static class Arraste {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint f, int dx, int dy, uint d, IntPtr e);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint f);
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
    static void Log(string m) { Console.WriteLine(m); Console.Out.Flush(); }
    public static string Run(IntPtr target, string[] paths) {
        SetProcessDPIAware();
        int ox = 0;
        foreach (var sc in Screen.AllScreens) if (!sc.Primary) { ox = sc.Bounds.X; break; }
        SetWindowPos(target, (IntPtr)(-1), ox + 420, 0, 1280, 800, 0x0040);
        RECT r; GetWindowRect(target, out r);
        var result = "sem arraste";
        var form = new Form { StartPosition = FormStartPosition.Manual, Location = new Point(ox + 20, 20),
                              Size = new Size(260, 160), Text = "origem do arraste", TopMost = true };
        // Se algo travar o laço do OLE, solta o botão e encerra.
        var guard = new Thread(() => { Thread.Sleep(15000); Log("tempo esgotado"); mouse_event(0x0004, 0, 0, 0, IntPtr.Zero); Environment.Exit(3); }) { IsBackground = true };
        guard.Start();
        form.MouseDown += (s, e) => {
            Log("botão pressionado na origem");
            var data = new DataObject(DataFormats.FileDrop, paths);
            result = form.DoDragDrop(data, DragDropEffects.Copy | DragDropEffects.Link | DragDropEffects.Move).ToString();
            form.Close();
        };
        form.Shown += (s, e) => new Thread(() => {
            Thread.Sleep(600);
            form.Invoke(new Action(() => { SetWindowPos(target, (IntPtr)(-1), 0, 0, 0, 0, 0x0013); SetWindowPos(form.Handle, (IntPtr)(-1), 0, 0, 0, 0, 0x0043); form.Activate(); SetForegroundWindow(form.Handle); }));
            var from = (Point)form.Invoke(new Func<Point>(() => form.PointToScreen(new Point(100, 60))));
            SetCursorPos(from.X, from.Y); Thread.Sleep(200);
            var under = WindowFromPoint(from);
            var sb = new System.Text.StringBuilder(200); GetWindowText(GetAncestor(under, 2), sb, 200);
            Log("origem " + from.X + "," + from.Y + " sob o cursor: '" + sb + "'");
            mouse_event(0x0002, 0, 0, 0, IntPtr.Zero); Thread.Sleep(300);
            int tx = (r.L + r.R) / 2, ty = (r.T + r.B) / 2;
            for (int i = 1; i <= 30; i++) {
                SetCursorPos(from.X + (tx - from.X) * i / 30, from.Y + (ty - from.Y) * i / 30);
                mouse_event(0x0001, 0, 0, 0, IntPtr.Zero); Thread.Sleep(25);
            }
            SetCursorPos(tx + 3, ty + 3); mouse_event(0x0001, 1, 1, 0, IntPtr.Zero); Thread.Sleep(400);
            Log("soltando em " + tx + "," + ty + " janela " + r.L + "," + r.T + "," + r.R + "," + r.B);
            mouse_event(0x0004, 0, 0, 0, IntPtr.Zero);
        }) { IsBackground = true }.Start();
        Application.Run(form);
        SetWindowPos(target, (IntPtr)(-2), 0, 0, 0, 0, 0x0003);
        return result;
    }
}
'@

$app = Get-Process mdview | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $app) { Write-Error 'MDView não está aberto'; exit 1 }
$full = [string[]]($Paths | ForEach-Object { (Resolve-Path -LiteralPath $_).Path })
[Arraste]::Run($app.MainWindowHandle, $full)
