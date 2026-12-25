// Kradat.exe: serves the app folder to this computer only and opens it in its own Edge window.
// The same job as server.mjs, without Node.js. C# 5, so that the compiler inside Windows can build it.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;

[assembly: AssemblyTitle("กระดาษ")]
[assembly: AssemblyProduct("กระดาษ (Kradat)")]

static class Program
{
    const int Port = 4817;
    const string Url = "http://127.0.0.1:4817/";
    const int Idle = 45; // turns of 20 seconds without a request. The app keeps its own copy, so the server may leave
    static readonly string Root = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "app");
    static int idle;
    static readonly Dictionary<string, string> Types = new Dictionary<string, string>
    {
        { ".html", "text/html; charset=utf-8" }, { ".js", "text/javascript; charset=utf-8" }, { ".css", "text/css; charset=utf-8" },
        { ".svg", "image/svg+xml" }, { ".png", "image/png" }, { ".ttf", "font/ttf" }, { ".wasm", "application/wasm" },
        { ".webmanifest", "application/manifest+json" }
    };

    [STAThread]
    static int Main(string[] args)
    {
        var l = new TcpListener(IPAddress.Loopback, Port) { ExclusiveAddressUse = true };
        try { l.Start(); }
        catch (SocketException)
        {
            l = null;
            if (!IsOurs()) return Fail("เปิดไม่ได้ เพราะพอร์ต " + Port + " ถูกโปรแกรมอื่นใช้อยู่\n\nปิดโปรแกรมนั้น หรือเปิดเครื่องใหม่ แล้วลองอีกครั้ง");
        }
        if (l != null)
        {
            if (!File.Exists(Path.Combine(Root, "index.html"))) return Fail("ไฟล์ของโปรแกรมหายไป กรุณาติดตั้งใหม่อีกครั้ง");
            new Thread(Update.Clean) { IsBackground = true }.Start();
            new Thread(() => { while (true) { var c = l.AcceptTcpClient(); new Thread(() => Serve(c)) { IsBackground = true }.Start(); } }) { IsBackground = true }.Start();
        }
        if (Array.IndexOf(args, "--serve") < 0) Open();
        // Turns, not the clock: after the computer slept, an open window gets time to ask again.
        while (l != null && Interlocked.Increment(ref idle) <= Idle) Thread.Sleep(20000);
        return 0;
    }

    static int Fail(string text)
    {
        MessageBox.Show(text, "กระดาษ", MessageBoxButtons.OK, MessageBoxIcon.Warning);
        return 1;
    }

    static bool IsOurs()
    {
        try
        {
            var q = (HttpWebRequest)WebRequest.Create(Url + "manifest.webmanifest");
            q.Proxy = null; q.Timeout = 3000;
            using (var r = q.GetResponse())
            using (var s = new StreamReader(r.GetResponseStream())) return Regex.IsMatch(s.ReadToEnd(), "\"id\"\\s*:\\s*\"kradat\"");
        }
        catch (Exception) { return false; }
    }

    // Edge counts in units of the display scale. The window must fit, or the save button is out of sight.
    static string Size()
    {
        var a = Screen.PrimaryScreen.WorkingArea;
        float k;
        using (var g = System.Drawing.Graphics.FromHwnd(IntPtr.Zero)) k = g.DpiX / 96;
        return Math.Min(1360, (int)(a.Width / k) - 40) + "," + Math.Min(900, (int)(a.Height / k) - 40);
    }

    static void Open()
    {
        foreach (var v in new[] { "ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA" })
        {
            var dir = Environment.GetEnvironmentVariable(v);
            if (string.IsNullOrEmpty(dir)) continue;
            var edge = Path.Combine(dir, @"Microsoft\Edge\Application\msedge.exe");
            if (!File.Exists(edge)) continue;
            // Through the shell: a direct child would inherit the listening socket and hold the port after this program ends.
            Process.Start(new ProcessStartInfo(edge, "--app=" + Url + " --window-size=" + Size()) { UseShellExecute = true });
            return;
        }
        Process.Start(new ProcessStartInfo(Url) { UseShellExecute = true });
    }

    static void Serve(TcpClient c)
    {
        try
        {
            using (c)
            {
                c.ReceiveTimeout = c.SendTimeout = 15000;
                var s = c.GetStream();
                var head = new StringBuilder();
                var b = new byte[4096];
                while (head.ToString().IndexOf("\r\n\r\n", StringComparison.Ordinal) < 0)
                {
                    int n = s.Read(b, 0, b.Length);
                    if (n == 0 || head.Length > 32768) return;
                    head.Append(Encoding.ASCII.GetString(b, 0, n));
                }
                Interlocked.Exchange(ref idle, 0);
                Answer(s, head.ToString().Split(new[] { "\r\n" }, StringSplitOptions.None));
            }
        }
        catch (IOException) { }
        catch (SocketException) { }
        catch (ObjectDisposedException) { }
    }

    static string Header(string[] lines, string name)
    {
        for (int i = 1; i < lines.Length; i++)
            if (lines[i].StartsWith(name + ":", StringComparison.OrdinalIgnoreCase)) return lines[i].Substring(name.Length + 1).Trim();
        return "";
    }

    static void Answer(Stream s, string[] lines)
    {
        var q = lines[0].Split(' ');
        var host = Header(lines, "Host");
        // A web page elsewhere must not reach this server under another name.
        if (host != "127.0.0.1:" + Port && host != "localhost:" + Port) { Head(s, "403 Forbidden", "Content-Length: 0\r\n"); return; }
        if (q.Length == 3 && (q[1] == "/update" || q[1].StartsWith("/update/"))) { Updates(s, q, lines); return; }
        if (q.Length < 3 || (q[0] != "GET" && q[0] != "HEAD")) { Head(s, "405 Method Not Allowed", "Content-Length: 0\r\n"); return; }
        FileInfo f = null;
        string type = null;
        try
        {
            var p = Uri.UnescapeDataString(q[1].Split('?', '#')[0]).TrimStart('/');
            if (p == "" || p.EndsWith("/")) p += "index.html";
            var full = Path.GetFullPath(Path.Combine(Root, p));
            if (full.StartsWith(Root + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase) && Types.TryGetValue(Path.GetExtension(full), out type)) f = new FileInfo(full);
        }
        catch (ArgumentException) { }
        catch (NotSupportedException) { }
        catch (PathTooLongException) { }
        if (f == null || !f.Exists) { Head(s, "404 Not Found", "Content-Length: 0\r\n"); return; }
        var tag = "\"" + f.Length + "-" + f.LastWriteTimeUtc.Ticks + "\"";
        if (Header(lines, "If-None-Match") == tag) { Head(s, "304 Not Modified", "ETag: " + tag + "\r\n"); return; }
        using (var r = f.Open(FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
        {
            Head(s, "200 OK", "Content-Type: " + type + "\r\nContent-Length: " + r.Length + "\r\nETag: " + tag + "\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\n");
            if (q[0] == "GET") r.CopyTo(s);
        }
    }

    static void Updates(Stream s, string[] q, string[] lines)
    {
        // Only our own page can send this header; a page from elsewhere would have to ask first, and is refused.
        if (Header(lines, "X-Kradat") != "1") { Head(s, "403 Forbidden", "Content-Length: 0\r\n"); return; }
        string what = q[0] + " " + q[1];
        if (what == "POST /update/get") Update.Download();
        else if (what == "POST /update/run") Update.Run();
        else if (what != "GET /update" && what != "GET /update/now") { Head(s, "404 Not Found", "Content-Length: 0\r\n"); return; }
        var b = Encoding.UTF8.GetBytes(Update.Status(what == "GET /update/now"));
        Head(s, "200 OK", "Content-Type: application/json; charset=utf-8\r\nContent-Length: " + b.Length + "\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n");
        s.Write(b, 0, b.Length);
    }

    static void Head(Stream s, string status, string more)
    {
        var b = Encoding.ASCII.GetBytes("HTTP/1.1 " + status + "\r\n" + more + "Connection: close\r\n\r\n");
        s.Write(b, 0, b.Length);
    }
}
