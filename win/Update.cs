// New versions: asks GitHub for the latest release, downloads its installer, checks it and starts it.
// The page only asks for this; where the file comes from is fixed here.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;

static class Update
{
#if TESTFEED // only in the build that test/update.mjs makes
    const string Feed = "http://127.0.0.1:4900/latest", Files = "http://127.0.0.1:4900/";
#else
    const string Feed = "https://api.github.com/repos/madara1150/kradat/releases/latest", Files = "https://github.com/madara1150/kradat/releases/download/";
#endif
    const string Setup = "KradatSetup.exe", Temp = "kradat-update-";
    static readonly object Gate = new object();
    static DateTime asked = DateTime.MinValue;
    static bool answered;
    static string next, hash, file, state = "idle", error;
    static long size, done;

    static Update() { ServicePointManager.SecurityProtocol |= (SecurityProtocolType)3072; } // TLS 1.2

    /// What the page shows. GitHub is asked every three hours at most, or once a minute when the user asks.
    public static string Status(bool now)
    {
        lock (Gate)
        {
            var age = DateTime.UtcNow - asked;
            if ((state == "idle" || state == "failed") && (age < TimeSpan.Zero || age > (now ? TimeSpan.FromMinutes(1) : answered ? TimeSpan.FromHours(3) : TimeSpan.FromMinutes(20)))) Ask();
            return new JavaScriptSerializer().Serialize(new Dictionary<string, object> { { "now", Build.Version }, { "next", next }, { "known", answered }, { "size", size }, { "done", Interlocked.Read(ref done) }, { "state", state }, { "error", error } });
        }
    }

    static HttpWebRequest Get(string url)
    {
        var q = (HttpWebRequest)WebRequest.Create(url);
        q.UserAgent = "Kradat"; q.Timeout = 15000; q.ReadWriteTimeout = 30000;
        return q;
    }

    static void Ask()
    {
        asked = DateTime.UtcNow; answered = false;
        try
        {
            string text;
            using (var r = Get(Feed).GetResponse())
            using (var s = new StreamReader(r.GetResponseStream())) text = s.ReadToEnd();
            var j = (Dictionary<string, object>)new JavaScriptSerializer { MaxJsonLength = 4 << 20 }.DeserializeObject(text);
            var tag = j["tag_name"] as string ?? "";
            answered = true; next = null;
            if (!Regex.IsMatch(tag, @"^v\d{1,5}\.\d{1,5}\.\d{1,5}$") || new Version(tag.Substring(1)) <= new Version(Build.Version)) return;
            foreach (Dictionary<string, object> a in (object[])j["assets"])
            {
                object d;
                if (a["name"] as string != Setup || !a.TryGetValue("digest", out d) || !Regex.IsMatch(d as string ?? "", "^sha256:[0-9a-f]{64}$")) continue;
                hash = ((string)d).Substring(7); size = Convert.ToInt64(a["size"]); next = tag.Substring(1);
            }
        }
        catch (Exception) { } // offline, or an answer of another shape: try again later
    }

    /// Download in the background; Status tells how far it is.
    public static void Download()
    {
        lock (Gate)
        {
            if (state == "loading" || state == "ready") return;
            if (next == null) Ask(); // this program may have started again since the page asked
            if (next == null) { state = "failed"; error = "ติดต่อ GitHub ไม่ได้ ตรวจอินเทอร์เน็ตแล้วลองอีกครั้ง"; return; }
            state = "loading"; error = null; Interlocked.Exchange(ref done, 0);
            string url = Files + "v" + next + "/" + Setup, want = hash;
            long all = size;
            new Thread(() => Load(url, want, all)) { IsBackground = true }.Start();
        }
    }

    static void Load(string url, string want, long all)
    {
        var dir = Path.Combine(Path.GetTempPath(), Temp + Guid.NewGuid().ToString("N"));
        try
        {
            Directory.CreateDirectory(dir);
            var to = Path.Combine(dir, Setup);
            using (var r = Get(url).GetResponse())
            using (var i = r.GetResponseStream())
            using (var o = File.Create(to))
            {
                var b = new byte[1 << 16];
                long sum = 0;
                for (int n; (n = i.Read(b, 0, b.Length)) > 0; )
                {
                    if ((sum += n) > all) throw new InvalidDataException();
                    o.Write(b, 0, n); Interlocked.Exchange(ref done, sum);
                }
            }
            if (Sum(to) != want) throw new InvalidDataException();
            lock (Gate) { file = to; state = "ready"; }
            return;
        }
        catch (InvalidDataException) { Fail("ไฟล์ที่โหลดมาไม่ครบหรือไม่ตรงกับต้นฉบับ จึงไม่ได้ติดตั้ง ลองอีกครั้ง"); }
        catch (WebException) { Fail("โหลดตัวติดตั้งไม่สำเร็จ ตรวจอินเทอร์เน็ตแล้วลองอีกครั้ง"); }
        catch (Exception e) { Fail("โหลดตัวติดตั้งไม่สำเร็จ: " + e.Message); }
        try { Directory.Delete(dir, true); } catch (Exception) { }
    }

    static void Fail(string why) { lock (Gate) { state = "failed"; error = why; } }

    static string Sum(string f)
    {
        using (var h = SHA256.Create())
        using (var s = File.OpenRead(f)) return BitConverter.ToString(h.ComputeHash(s)).Replace("-", "").ToLowerInvariant();
    }

    /// The installer replaces this program while its window is open, then starts the new one.
    public static void Run()
    {
        lock (Gate)
        {
            if (state != "ready") return;
            try
            {
                if (Sum(file) != hash) throw new InvalidDataException();
                // Through the shell, for the same reason as Edge: a child would hold the port.
                Process.Start(new ProcessStartInfo(file, "/update") { UseShellExecute = true });
                state = "running";
            }
            catch (Win32Exception e)
            {
                state = "failed";
                error = e.NativeErrorCode == 1223 ? "ยกเลิกการติดตั้งแล้ว" : "Windows ไม่ยอมเปิดตัวติดตั้ง เพราะยังไม่มีลายเซ็นดิจิทัล (มักเกิดเมื่อเปิด Smart App Control) โปรแกรมรุ่นเดิมยังใช้ได้ตามปกติ";
            }
            catch (Exception) { state = "failed"; error = "ตัวติดตั้งที่โหลดไว้หายหรือถูกแก้ ลองอีกครั้ง"; }
        }
    }

    /// Installers of earlier updates.
    public static void Clean()
    {
        try
        {
            foreach (var d in Directory.GetDirectories(Path.GetTempPath(), Temp + "*"))
                try { File.Delete(Path.Combine(d, Setup)); Directory.Delete(d); } catch (Exception) { } // still running
        }
        catch (Exception) { }
    }
}
