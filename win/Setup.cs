// KradatSetup.exe (with the program packed inside) and Uninstall.exe (UNINSTALL) share this window.
// Installs for the current user only, so no administrator rights are asked for. C# 5.
//   /S  without a window     /D=folder  install there (last argument)     /update  started by the app: begin at once, then give the server back
using Microsoft.Win32;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Shapes;
using Path = System.IO.Path;
using Shape = System.Windows.Shapes.Path;

#if UNINSTALL
[assembly: AssemblyTitle("ถอนการติดตั้งกระดาษ")]
#else
[assembly: AssemblyTitle("ติดตั้งกระดาษ")]
#endif
[assembly: AssemblyProduct("กระดาษ (Kradat)")]

/// What goes on the disk and into the registry.
static class Job
{
    public const string Version = Build.Version, Key = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\Kradat", ListName = "installed.txt", Lnk = "กระดาษ.lnk";
    public static readonly string Default = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), @"Programs\Kradat");
    static string StartLnk { get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), Lnk); } }
    public static bool OnDesk { get { return File.Exists(DeskLnk); } }
    static string DeskLnk { get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), Lnk); } }

    public static string Installed()
    {
        using (var k = Registry.CurrentUser.OpenSubKey(Key))
        {
            var d = k == null ? null : k.GetValue("InstallLocation") as string;
            return !string.IsNullOrEmpty(d) && File.Exists(Path.Combine(d, ListName)) ? d : null;
        }
    }

    public static ZipArchive Pack() { return new ZipArchive(Assembly.GetExecutingAssembly().GetManifestResourceStream("payload.zip"), ZipArchiveMode.Read); }
    public static long Size() { using (var z = Pack()) return z.Entries.Sum(e => e.Length); }

    static string Inside(string dir, string name)
    {
        var f = Path.GetFullPath(Path.Combine(dir, name));
        if (!f.StartsWith(Path.GetFullPath(dir).TrimEnd('\\') + "\\", StringComparison.OrdinalIgnoreCase)) throw new IOException("ชื่อไฟล์ไม่ถูกต้อง: " + name);
        return f;
    }

    public static void Install(string dir, bool desk, Action<double> at)
    {
        var next = Path.Combine(dir, "~new");
        bool fresh = !Directory.Exists(dir);
        try
        {
            var names = new List<string>();
            long done = 0, all = 0;
            // Unpack everything first: when the disk is full or a file is damaged, the old version still works.
            Directory.CreateDirectory(next);
            using (var z = Pack())
            {
                all = z.Entries.Sum(e => e.Length);
                var buf = new byte[1 << 16];
                foreach (var e in z.Entries)
                {
                    var name = e.FullName.Replace('/', '\\');
                    if (name.EndsWith("\\")) continue;
                    var f = Inside(next, name);
                    Directory.CreateDirectory(Path.GetDirectoryName(f));
                    using (var i = e.Open())
                    using (var o = File.Create(f))
                        for (int n; (n = i.Read(buf, 0, buf.Length)) > 0; ) { o.Write(buf, 0, n); done += n; at(.94 * done / all); }
                    File.SetLastWriteTime(f, e.LastWriteTime.DateTime);
                    names.Add(name);
                }
            }
            Stop(dir);
            foreach (var old in List(dir).Except(names, StringComparer.OrdinalIgnoreCase)) Retry(() => File.Delete(Inside(dir, old)));
            File.WriteAllLines(Path.Combine(dir, ListName), names, Encoding.UTF8);
            foreach (var n in names)
            {
                var to = Inside(dir, n);
                Directory.CreateDirectory(Path.GetDirectoryName(to));
                Retry(() => { File.Delete(to); File.Move(Path.Combine(next, n), to); });
            }
            Directory.Delete(next, true);
            at(.97);

            var exe = Path.Combine(dir, "Kradat.exe");
            Link(StartLnk, exe, dir);
            if (desk) Link(DeskLnk, exe, dir); else File.Delete(DeskLnk);
            using (var k = Registry.CurrentUser.CreateSubKey(Key))
            {
                var un = "\"" + Path.Combine(dir, "Uninstall.exe") + "\"";
                k.SetValue("DisplayName", "กระดาษ (Kradat)"); k.SetValue("DisplayVersion", Version); k.SetValue("Publisher", "Kradat");
                k.SetValue("DisplayIcon", exe); k.SetValue("InstallLocation", dir);
                k.SetValue("UninstallString", un); k.SetValue("QuietUninstallString", un + " /S");
                k.SetValue("EstimatedSize", (int)(all / 1024), RegistryValueKind.DWord);
                k.SetValue("NoModify", 1, RegistryValueKind.DWord); k.SetValue("NoRepair", 1, RegistryValueKind.DWord);
            }
            at(1);
        }
        catch (Exception)
        {
            try { if (Directory.Exists(next)) Directory.Delete(next, true); if (fresh && Directory.Exists(dir) && !Directory.EnumerateFileSystemEntries(dir).Any()) Directory.Delete(dir); } catch (Exception) { }
            throw;
        }
    }

    public static void Uninstall(string dir, Action<double> at)
    {
        var list = List(dir);
        if (list.Count == 0) throw new IOException("ไม่พบรายการไฟล์ที่ติดตั้งไว้ใน " + dir);
        Stop(dir);
        // This program cannot delete itself while it runs, but it can move out of the way.
        var me = Assembly.GetExecutingAssembly().Location;
        if (me.StartsWith(dir.TrimEnd('\\') + "\\", StringComparison.OrdinalIgnoreCase))
            File.Move(me, Path.Combine(Path.GetTempPath(), "kradat-uninstall-" + Guid.NewGuid().ToString("N") + ".exe"));
        // Only what was installed is deleted; anything else in the folder stays.
        int n = 0;
        var dirs = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var x in list)
        {
            var f = Inside(dir, x);
            if (File.Exists(f)) Retry(() => File.Delete(f));
            for (var d = Path.GetDirectoryName(f); d.Length > dir.TrimEnd('\\').Length; d = Path.GetDirectoryName(d)) dirs.Add(d);
            at(.95 * ++n / list.Count);
        }
        File.Delete(Path.Combine(dir, ListName));
        foreach (var d in dirs.OrderByDescending(d => d.Length).Concat(new[] { dir }))
            if (Directory.Exists(d) && !Directory.EnumerateFileSystemEntries(d).Any()) Directory.Delete(d);
        File.Delete(StartLnk);
        File.Delete(DeskLnk);
        Registry.CurrentUser.DeleteSubKey(Key, false);
        at(1);
    }

    static List<string> List(string dir)
    {
        var f = Path.Combine(dir, ListName);
        return File.Exists(f) ? File.ReadAllLines(f, Encoding.UTF8).Where(l => l.Trim() != "").ToList() : new List<string>();
    }

    static void Retry(Action a)
    {
        for (int i = 0; ; i++)
            try { a(); return; }
            catch (Exception e) { if (i >= 20 || !(e is IOException || e is UnauthorizedAccessException)) throw; Thread.Sleep(100); }
    }

    static void Stop(string dir)
    {
        var exe = Path.Combine(dir, "Kradat.exe");
        foreach (var p in Process.GetProcessesByName("Kradat"))
            using (p)
                try { if (string.Equals(p.MainModule.FileName, exe, StringComparison.OrdinalIgnoreCase)) { p.Kill(); p.WaitForExit(5000); } }
                catch (System.ComponentModel.Win32Exception) { }
                catch (InvalidOperationException) { }
    }

    [ComImport, Guid("00021401-0000-0000-C000-000000000046")] class ShellLink { }
    [ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("000214F9-0000-0000-C000-000000000046")]
    interface IShellLinkW
    {
        void GetPath(IntPtr a, int b, IntPtr c, int d); void GetIDList(out IntPtr a); void SetIDList(IntPtr a);
        void GetDescription(IntPtr a, int b); void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string s);
        void GetWorkingDirectory(IntPtr a, int b); void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string s);
        void GetArguments(IntPtr a, int b); void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string s);
        void GetHotkey(out short a); void SetHotkey(short a); void GetShowCmd(out int a); void SetShowCmd(int a);
        void GetIconLocation(IntPtr a, int b, out int c); void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string s, int i);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string s, int a); void Resolve(IntPtr a, int b);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string s);
    }
    static void Link(string file, string exe, string dir)
    {
        var l = (IShellLinkW)new ShellLink();
        l.SetPath(exe); l.SetWorkingDirectory(dir); l.SetDescription("Kradat: เอกสาร ตาราง และ PDF"); l.SetIconLocation(exe, 0);
        ((IPersistFile)l).Save(file, true);
    }
}

/// A handwriting sheet with a dotted ก. The ink follows the real progress; at the end the corner folds and it is the icon.
class Art
{
    readonly Shape page = new Shape(), flap = new Shape(), lines = new Shape(), guide = new Shape();
    readonly Shape[] ink = new Shape[3];
    readonly double[] len = new double[3];
    static readonly string[] Strokes = { "M19 50V39", "M19 39c4 0 6-2 6-5", "M19 39V34c0-5 4-8 10-8s11 3 11 9v15" };
    static readonly Color Blue = C("#2c4a9a"), Paper = C("#ffffff");
    const double W = 4.6;

    public static Color C(string s) { return (Color)ColorConverter.ConvertFromString(s); }
    static Color Mix(Color a, Color b, double t) { return Color.FromRgb((byte)(a.R + (b.R - a.R) * t), (byte)(a.G + (b.G - a.G) * t), (byte)(a.B + (b.B - a.B) * t)); }
    static string F(double v) { return v.ToString("0.###", System.Globalization.CultureInfo.InvariantCulture); }

    public Art(Canvas c)
    {
        c.LayoutTransform = new ScaleTransform(4.7, 4.7);
        page.Effect = new DropShadowEffect { BlurRadius = 5, ShadowDepth = 1.4, Direction = 270, Opacity = .22, Color = C("#1c222b") };
        lines.Data = Geometry.Parse("M8 26H52M8 38H52M8 50H52M8 14H52"); lines.Stroke = new SolidColorBrush(C("#c3d0ee")); lines.StrokeThickness = .3;
        guide.Data = Geometry.Parse(string.Join(" ", Strokes)); guide.Stroke = new SolidColorBrush(C("#8a9cc8")); guide.StrokeThickness = .75;
        guide.StrokeDashArray = new DoubleCollection { .01, 2.6 }; guide.StrokeDashCap = guide.StrokeStartLineCap = guide.StrokeEndLineCap = PenLineCap.Round;
        foreach (var s in new[] { page, lines, guide }) c.Children.Add(s);
        for (int i = 0; i < 3; i++)
        {
            var g = Geometry.Parse(Strokes[i]);
            foreach (var f in g.GetFlattenedPathGeometry(.01, ToleranceType.Absolute).Figures)
            {
                var p = f.StartPoint;
                foreach (var sg in f.Segments)
                {
                    var ps = sg is PolyLineSegment ? (IEnumerable<Point>)((PolyLineSegment)sg).Points : new[] { ((LineSegment)sg).Point };
                    foreach (var q in ps) { len[i] += (q - p).Length; p = q; }
                }
            }
            ink[i] = new Shape { Data = g, StrokeThickness = W, StrokeLineJoin = PenLineJoin.Round, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeDashCap = PenLineCap.Round };
            c.Children.Add(ink[i]);
        }
        c.Children.Add(flap);
        Set(0, 0);
    }

    /// p: how much of the letter is written. t: from sheet to icon.
    public void Set(double p, double t)
    {
        double left = p * len.Sum(), k = 3 + 10 * t;
        for (int i = 0; i < 3; i++)
        {
            var on = Math.Max(0, Math.Min(len[i], left)); left -= len[i];
            ink[i].Visibility = on > 0 ? Visibility.Visible : Visibility.Hidden;
            ink[i].StrokeDashArray = on >= len[i] ? null : new DoubleCollection { Math.Max(.001, on / W), 1000 };
            ink[i].Stroke = new SolidColorBrush(Mix(Blue, Paper, t));
        }
        page.Data = Geometry.Parse("M13 5" + (t > 0 ? "H" + F(52 - k) + "L52 " + F(5 + k) : "H47a5 5 0 0 1 5 5") + "V54a5 5 0 0 1-5 5H13a5 5 0 0 1-5-5V10a5 5 0 0 1 5-5z");
        page.Fill = new SolidColorBrush(Mix(Paper, Blue, t));
        flap.Visibility = t > 0 ? Visibility.Visible : Visibility.Hidden;
        double r = 4 * t;
        if (t > 0) flap.Data = Geometry.Parse("M" + F(52 - k) + " 5L52 " + F(5 + k) + "H" + F(52 - k + r) + "a" + F(r) + " " + F(r) + " 0 0 1-" + F(r) + "-" + F(r) + "z");
        flap.Fill = new SolidColorBrush(Mix(C("#dfe6f8"), C("#a9bdf0"), t));
        lines.Opacity = guide.Opacity = 1 - t;
    }
}

static class Program
{
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int n);

    static Window w;
    static Art art;
    static double target, shown, fold;
    static bool uninstall = false, auto, busy, dark;
    static string dir;
    static Action afterInk, onGo;

    static T El<T>(string n) where T : class { return (T)w.FindName(n); }
    static TextBlock Tb(string n) { return El<TextBlock>(n); }

    [STAThread]
    static int Main(string[] args)
    {
#if UNINSTALL
        uninstall = true;
        dir = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');
#else
        dir = Job.Installed() ?? Job.Default;
        var d = args.FirstOrDefault(a => a.StartsWith("/D=", StringComparison.OrdinalIgnoreCase));
        if (d != null) dir = Path.GetFullPath(d.Substring(3));
#endif
        if (args.Any(a => a.Equals("/S", StringComparison.OrdinalIgnoreCase)))
        {
            try { if (uninstall) Job.Uninstall(dir, _ => { }); else Job.Install(dir, true, _ => { }); return 0; }
            catch (Exception) { return 1; }
        }
        auto = !uninstall && args.Contains("/update") && Job.Installed() != null;
        bool first;
        using (new Mutex(true, @"Local\KradatSetup", out first))
        {
            if (!first) { MessageBox.Show("หน้าต่างติดตั้งเปิดอยู่แล้ว", "กระดาษ"); return 1; }
            new Application { ShutdownMode = ShutdownMode.OnMainWindowClose }.Run(Build());
        }
        return 0;
    }

    static string Fonts()
    {
        if (uninstall && Directory.Exists(Path.Combine(dir, @"app\fonts")) == false) return null;
        var t = Path.Combine(Path.GetTempPath(), "kradat-setup-fonts");
        try
        {
            Directory.CreateDirectory(t);
            foreach (var n in new[] { "Laksaman-Bold.ttf", "NotoSansThai-Regular.ttf", "NotoSansThai-Bold.ttf" })
            {
                var f = Path.Combine(t, n);
                if (File.Exists(f)) continue;
                if (uninstall) File.Copy(Path.Combine(dir, @"app\fonts", n), f);
                else using (var z = Job.Pack()) z.GetEntry("app/fonts/" + n).ExtractToFile(f);
            }
            return t;
        }
        catch (Exception) { return null; } // Windows has a Thai font of its own
    }

    static Window Build()
    {
        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("Setup.xaml")) w = (Window)XamlReader.Load(s);
        dark = Equals(Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme", 1), 0);
        var names = "Panel Desk Ink Mute Line Hover Acc AccHover Bad".Split(' ');
        var tones = (dark ? "#23272d #101318 #e5e8ed #a3a8b1 #393d45 #30363f #4571c6 #3a63b4 #f47c70" : "#f9fafc #dadee5 #1c222b #555b66 #cdd1d9 #d8dee9 #2855ad #17439a #b7191c").Split(' ');
        for (int i = 0; i < names.Length; i++) w.Resources[names[i]] = new SolidColorBrush(Art.C(tones[i]));
        var fonts = Fonts();
        var at = fonts == null ? null : new Uri(fonts + "\\");
        w.Resources["Body"] = at == null ? new FontFamily("Segoe UI, Leelawadee UI") : new FontFamily(at, "Segoe UI, ./#Noto Sans Thai, Leelawadee UI");
        w.Resources["Display"] = at == null ? new FontFamily("Leelawadee UI") : new FontFamily(at, "./#Laksaman, Leelawadee UI");
        w.SourceInitialized += (o, e) =>
        {
            var h = new WindowInteropHelper(w).Handle;
            int round = 2, night = dark ? 1 : 0;
            try { DwmSetWindowAttribute(h, 33, ref round, 4); DwmSetWindowAttribute(h, 20, ref night, 4); } catch (Exception) { }
        };
        art = new Art(El<Canvas>("Art"));
        El<Button>("Min").Click += (o, e) => w.WindowState = WindowState.Minimized;
        El<Button>("X").Click += (o, e) => w.Close();
        El<Button>("No").Click += (o, e) => w.Close();
        El<Button>("Go").Click += (o, e) => onGo();
        El<Button>("Pick").Click += (o, e) => Pick();
        w.Closing += (o, e) => e.Cancel = busy; // half a program must not be left behind
        w.KeyDown += (o, e) => { if (e.Key == Key.Escape) w.Close(); };
        var clock = Stopwatch.StartNew();
        double was = 0;
        CompositionTarget.Rendering += (o, e) => { var now = clock.Elapsed.TotalSeconds; Frame(Math.Min(.05, now - was)); was = now; };
        if (uninstall) AskRemove(); else Welcome();
        w.Loaded += (o, e) => { El<Button>("Go").Focus(); if (auto) { w.Topmost = true; w.Activate(); El<CheckBox>("Desk").IsChecked = Job.OnDesk; Start(); } };
        return w;
    }

    static void Frame(double dt)
    {
        bool still = !SystemParameters.ClientAreaAnimation;
        if (shown != target || afterInk != null)
        {
            // The pen never runs ahead of the work; it only takes at least about 1.6 seconds for the whole letter.
            double step = still ? 1 : dt / 1.6;
            shown = shown < target ? Math.Min(target, shown + step) : Math.Max(target, shown - step);
            if (busy) Tb("Pct").Text = Math.Round((uninstall ? 1 - shown : shown) * 100) + "%";
            if (shown == target && !busy && afterInk != null) { var a = afterInk; afterInk = null; a(); }
        }
        double to = uninstall ? (Tb("Head").Tag == null ? 1 : 0) : (Tb("Head").Tag == null ? 0 : 1);
        if (fold != to) fold = still ? to : to > fold ? Math.Min(to, fold + dt / .7) : Math.Max(to, fold - dt / .45);
        art.Set(shown, 1 - Math.Pow(1 - fold, 3));
    }

    static void Page(string head, string text, string no, string go, Action act, bool opts, bool pct)
    {
        Tb("Head").Text = head; Tb("Text").Text = text; Tb("Text").SetResourceReference(TextBlock.ForegroundProperty, "Mute");
        El<Button>("No").Content = no; El<Button>("No").Visibility = no == null ? Visibility.Collapsed : Visibility.Visible;
        El<Button>("Go").Content = go; El<Button>("Go").Visibility = go == null ? Visibility.Collapsed : Visibility.Visible;
        El<StackPanel>("Opts").Visibility = opts ? Visibility.Visible : Visibility.Collapsed;
        Tb("Pct").Visibility = pct ? Visibility.Visible : Visibility.Collapsed;
        El<Button>("X").IsEnabled = !busy;
        onGo = act;
        if (go != null && w.IsLoaded) El<Button>("Go").Focus();
    }

    static void Work(Action<Action<double>> job, Action done, Action again)
    {
        busy = true;
        Tb("Pct").Text = "0%";
        El<Button>("X").IsEnabled = false;
        Task.Factory.StartNew(() =>
        {
            Exception bad = null;
            try { job(p => target = uninstall ? 1 - p : p); } catch (Exception e) { bad = e; }
            w.Dispatcher.BeginInvoke((Action)(() =>
            {
                if (auto) Serve(); // the open app window waits for it, whichever version it is now
                if (bad == null) { target = uninstall ? 0 : 1; afterInk = done; Wait(); return; }
                busy = false; target = uninstall ? 1 : 0;
                Page(uninstall ? "ถอนไม่สำเร็จ" : "ติดตั้งไม่สำเร็จ", Why(bad), "ปิด", "ลองอีกครั้ง", again, !uninstall, false);
                Tb("Text").SetResourceReference(TextBlock.ForegroundProperty, "Bad");
            }));
        });
    }

    // Keep the percentage counting until the ink has caught up.
    static void Wait()
    {
        EventHandler f = null;
        f = (o, e) => { if (shown != target) return; CompositionTarget.Rendering -= f; busy = false; };
        CompositionTarget.Rendering += f;
    }

    static string Why(Exception e)
    {
        int code = e.HResult & 0xFFFF;
        if (code == 112 || code == 39) return "พื้นที่ว่างในไดรฟ์ไม่พอ ลบไฟล์ที่ไม่ใช้หรือเลือกไดรฟ์อื่น แล้วลองอีกครั้ง";
        if (e is UnauthorizedAccessException) return "ไม่มีสิทธิ์เขียนในโฟลเดอร์นี้ เลือกโฟลเดอร์อื่น หรือปิดกระดาษที่เปิดอยู่ แล้วลองอีกครั้ง";
        if (code == 32 || code == 33) return "มีไฟล์ของกระดาษถูกใช้อยู่ ปิดโปรแกรมแล้วลองอีกครั้ง";
        if (e is DirectoryNotFoundException || e is DriveNotFoundException) return "ไม่พบโฟลเดอร์หรือไดรฟ์นี้ เลือกที่อื่น แล้วลองอีกครั้ง";
        return "Windows แจ้งว่า: " + e.Message;
    }

    // ---- install ----
    static void Welcome()
    {
        bool old = Job.Installed() != null;
        w.Title = old ? "อัปเดตกระดาษ" : "ติดตั้งกระดาษ";
        Page(old ? "อัปเดตกระดาษ" : "ติดตั้งกระดาษ", "เปิดและแก้ไฟล์ Word, Excel และ PDF ในหน้าต่างเดียว ไฟล์ทั้งหมดอยู่ในเครื่องของคุณ", "ยกเลิก", old ? "อัปเดต" : "ติดตั้ง", Start, true, false);
        Place();
    }

    static void Place() { Tb("Where").Text = dir; Tb("Where").ToolTip = dir; }

    static void Pick()
    {
        using (var f = new System.Windows.Forms.FolderBrowserDialog { Description = "เลือกโฟลเดอร์ที่จะติดตั้งกระดาษ" })
        {
            if (f.ShowDialog() != System.Windows.Forms.DialogResult.OK) return;
            var p = f.SelectedPath;
            // Never mix with other files: use a folder of our own.
            if (!File.Exists(Path.Combine(p, Job.ListName)) && !Path.GetFileName(p).Equals("Kradat", StringComparison.OrdinalIgnoreCase)) p = Path.Combine(p, "Kradat");
            dir = p; Place();
        }
    }

    static void Start()
    {
        bool desk = El<CheckBox>("Desk").IsChecked == true;
        var old = Job.Installed();
        busy = true;
        Page("กำลังติดตั้ง", "กำลังคัดลอกไฟล์และสร้างทางลัด", null, null, null, false, true);
        Work(at => Job.Install(dir, desk, at), () =>
        {
            if (auto) { w.Close(); return; }
            Tb("Head").Tag = "done";
            Page("พร้อมใช้แล้ว", "เปิดกระดาษจากเมนู Start " + (desk ? "หรือเดสก์ท็อป" : "") + "ได้ทุกเมื่อ", "ปิด", "เปิดกระดาษ", () => { Process.Start(new ProcessStartInfo(Path.Combine(dir, "Kradat.exe")) { WorkingDirectory = dir, UseShellExecute = true }); w.Close(); }, false, false);
        }, Start);
    }

    static void Serve()
    {
        try { Process.Start(new ProcessStartInfo(Path.Combine(dir, "Kradat.exe"), "--serve") { WorkingDirectory = dir, UseShellExecute = true }); }
        catch (Exception) { }
    }

    // ---- uninstall ----
    static void AskRemove()
    {
        w.Title = "ถอนการติดตั้งกระดาษ";
        shown = target = fold = 1;
        Page("ถอนกระดาษออก", "ลบโปรแกรมและทางลัดออกจากเครื่องนี้ เอกสารที่คุณบันทึกไว้ยังอยู่ครบทุกไฟล์", "ยกเลิก", "ถอนออก", Remove, false, false);
    }

    static void Remove()
    {
        busy = true;
        Tb("Head").Tag = "sheet";
        Page("กำลังถอนออก", "กำลังลบโปรแกรมและทางลัด", null, null, null, false, true);
        Work(at => Job.Uninstall(dir, at), () => Page("ถอนออกแล้ว", "เอกสารที่คุณบันทึกไว้ไม่ถูกลบ ติดตั้งใหม่ได้ทุกเมื่อจากไฟล์เดิม", null, "ปิด", () => w.Close(), false, false), Remove);
    }
}
