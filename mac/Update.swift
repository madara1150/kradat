// New versions: asks GitHub for the latest release, downloads its disk image, checks it, and puts the new program in place of this one.
// The page only asks for this; where the file comes from is fixed here. The answers are those of win/Update.cs.
import AppKit
import CryptoKit

final class Updater: @unchecked Sendable {
  static let shared = Updater()
  #if TESTFEED // only in the build that mac/test.mjs makes
  private let feed = "http://127.0.0.1:4900/latest", place = "http://127.0.0.1:4900/"
  #else
  private let feed = "https://api.github.com/repos/madara1150/kradat/releases/latest", place = "https://github.com/madara1150/kradat/releases/download/"
  #endif
  private let image = "Kradat.dmg", mark = "kradat-update-", fm = FileManager.default
  private let gate = NSRecursiveLock()
  private var asked = Date.distantPast, answered = false
  private var next: String?, hash = "", file: URL?, state = "idle", why: String?
  private var size: Int64 = 0, task: URLSessionDownloadTask?
  private let web: URLSession = {
    let c = URLSessionConfiguration.ephemeral
    c.timeoutIntervalForRequest = 15; c.httpAdditionalHeaders = ["User-Agent": "Kradat"]
    return URLSession(configuration: c)
  }()

  /// What the page shows. GitHub is asked every three hours at most, or once a minute when the user asks.
  func status(now: Bool) -> Data {
    gate.lock(); let busy = !["idle", "failed"].contains(state), age = Date().timeIntervalSince(asked), every: Double = now ? 60 : answered ? 3 * 3600 : 20 * 60; gate.unlock()
    if !busy, age < 0 || age > every { ask() }
    gate.lock(); defer { gate.unlock() }
    let o: [String: Any] = ["now": appVersion, "next": next ?? NSNull(), "known": answered, "size": size, "done": state == "loading" ? task?.countOfBytesReceived ?? 0 : size, "state": state, "error": why ?? NSNull()]
    return (try? JSONSerialization.data(withJSONObject: o)) ?? Data()
  }

  private func ask() {
    gate.lock(); asked = Date(); answered = false; gate.unlock()
    let wait = DispatchSemaphore(value: 0); var got: Data?
    web.dataTask(with: URL(string: feed)!) { d, r, _ in if (r as? HTTPURLResponse)?.statusCode == 200 { got = d }; wait.signal() }.resume()
    wait.wait()
    guard let got, let j = try? JSONSerialization.jsonObject(with: got) as? [String: Any] else { return } // offline, or an answer of another shape: try again later
    gate.lock(); defer { gate.unlock() }
    answered = true; next = nil
    guard let tag = j["tag_name"] as? String, tag.range(of: #"^v\d{1,5}\.\d{1,5}\.\d{1,5}$"#, options: .regularExpression) != nil, String(tag.dropFirst()).compare(appVersion, options: .numeric) == .orderedDescending else { return }
    for a in j["assets"] as? [[String: Any]] ?? [] where a["name"] as? String == image {
      guard let d = a["digest"] as? String, d.range(of: "^sha256:[0-9a-f]{64}$", options: .regularExpression) != nil, let n = a["size"] as? NSNumber else { continue }
      hash = String(d.dropFirst(7)); size = n.int64Value; next = String(tag.dropFirst())
    }
  }

  /// Download in the background; status tells how far it is.
  func download() {
    gate.lock(); let busy = ["loading", "ready"].contains(state), known = next != nil; gate.unlock()
    if busy { return }
    if !known { ask() }
    gate.lock(); defer { gate.unlock() }
    guard let v = next else { return fail("ติดต่อ GitHub ไม่ได้ ตรวจอินเทอร์เน็ตแล้วลองอีกครั้ง") }
    state = "loading"; why = nil
    let want = hash, all = size
    task = web.downloadTask(with: URL(string: place + "v" + v + "/" + image)!) { [self] u, r, _ in
      guard let u, (r as? HTTPURLResponse)?.statusCode == 200 else { return fail("โหลดรุ่นใหม่ไม่สำเร็จ ตรวจอินเทอร์เน็ตแล้วลองอีกครั้ง") }
      do {
        let dir = fm.temporaryDirectory.appendingPathComponent(mark + UUID().uuidString), to = dir.appendingPathComponent(image)
        try fm.createDirectory(at: dir, withIntermediateDirectories: true)
        try fm.moveItem(at: u, to: to)
        guard try fm.attributesOfItem(atPath: to.path)[.size] as? Int64 == all, try Self.sum(to) == want else { try? fm.removeItem(at: dir); return fail("ไฟล์ที่โหลดมาไม่ครบหรือไม่ตรงกับต้นฉบับ จึงไม่ได้ติดตั้ง ลองอีกครั้ง") }
        gate.lock(); file = to; state = "ready"; gate.unlock()
      } catch { fail("โหลดรุ่นใหม่ไม่สำเร็จ: " + error.localizedDescription) }
    }
    task?.resume()
  }

  private func fail(_ s: String) { gate.lock(); state = "failed"; why = s; gate.unlock() }

  private static func sum(_ u: URL) throws -> String {
    let f = try FileHandle(forReadingFrom: u); defer { try? f.close() }
    var h = SHA256()
    while let d = try f.read(upToCount: 1 << 20), !d.isEmpty { h.update(data: d) }
    return h.finalize().map { String(format: "%02x", $0) }.joined()
  }

  @discardableResult
  private func tool(_ path: String, _ args: [String]) -> Bool {
    let p = Process(); p.executableURL = URL(fileURLWithPath: path); p.arguments = args
    p.standardOutput = FileHandle.nullDevice; p.standardError = FileHandle.nullDevice; p.standardInput = FileHandle.nullDevice
    do { try p.run() } catch { return false }
    p.waitUntilExit()
    return p.terminationStatus == 0
  }

  /// Puts the new program in place and starts it. Until the last step the old one stays as it was.
  func run() {
    gate.lock(); let ok = state == "ready", dmg = file, v = next, want = hash; gate.unlock()
    guard ok, let dmg, let v else { return }
    let me = Bundle.main.bundleURL
    do {
      if me.path.contains("/AppTranslocation/") || !fm.isWritableFile(atPath: me.deletingLastPathComponent().path) { throw Trouble(text: "กระดาษเปิดจากที่ที่แก้ไขไม่ได้ ลากกระดาษไปไว้ในโฟลเดอร์แอปพลิเคชัน (Applications) แล้วเปิดจากที่นั่นก่อน") }
      guard try Self.sum(dmg) == want else { throw Trouble(text: "ไฟล์ที่โหลดไว้ถูกแก้ จึงไม่ได้ติดตั้ง ลองอีกครั้ง") }
      let disk = dmg.deletingLastPathComponent().appendingPathComponent("disk")
      try fm.createDirectory(at: disk, withIntermediateDirectories: true)
      guard tool("/usr/bin/hdiutil", ["attach", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint", disk.path, dmg.path]) else { throw Trouble(text: "เปิดไฟล์ติดตั้งไม่ได้ ลองอีกครั้ง") }
      defer { tool("/usr/bin/hdiutil", ["detach", "-force", disk.path]) }
      let near = try fm.url(for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: me, create: true)
      defer { try? fm.removeItem(at: near) }
      let fresh = near.appendingPathComponent(me.lastPathComponent)
      guard tool("/usr/bin/ditto", [disk.appendingPathComponent("Kradat.app").path, fresh.path]), tool("/usr/bin/codesign", ["--verify", "--deep", "--strict", fresh.path]),
        let b = Bundle(url: fresh), b.bundleIdentifier == Bundle.main.bundleIdentifier, b.infoDictionary?["CFBundleShortVersionString"] as? String == v else { throw Trouble(text: "ไฟล์ติดตั้งไม่สมบูรณ์ จึงไม่ได้ติดตั้ง ลองอีกครั้ง") }
      do { _ = try fm.replaceItemAt(me, withItemAt: fresh) } catch {
        throw Trouble(text: "macOS ไม่ยอมให้เปลี่ยนตัวโปรแกรม โหลดรุ่นใหม่จากหน้าดาวน์โหลดแล้วลากไปวางทับในโฟลเดอร์แอปพลิเคชัน (Applications) แทน โปรแกรมรุ่นเดิมยังใช้ได้")
      }
      gate.lock(); state = "running"; gate.unlock()
      // Wait until this program has ended, then open the new one. macOS may still be clearing away the old one and refuse at first.
      let p = Process(); p.executableURL = URL(fileURLWithPath: "/bin/sh")
      p.arguments = ["-c", "while /bin/kill -0 \"$0\" 2>/dev/null; do /bin/sleep 0.1; done; for i in 1 2 3 4 5 6 7 8 9 10; do /bin/sleep 0.5; /usr/bin/pgrep -qxU \"$2\" Kradat && exit; /usr/bin/open \"$1\" --args --updated; /bin/sleep 1; done", String(ProcessInfo.processInfo.processIdentifier), me.path, String(getuid())]
      #if TEST
      fm.createFile(atPath: "/tmp/kradat-test/open.txt", contents: nil)
      p.standardOutput = FileHandle(forWritingAtPath: "/tmp/kradat-test/open.txt"); p.standardError = p.standardOutput
      #endif
      try p.run()
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { MainActor.assumeIsolated { app.sure = true; NSApp.terminate(nil) } }
    } catch { fail(error.localizedDescription) }
  }

  /// Files of earlier updates.
  func clean() {
    for u in (try? fm.contentsOfDirectory(at: fm.temporaryDirectory, includingPropertiesForKeys: nil)) ?? [] where u.lastPathComponent.hasPrefix(mark) {
      let disk = u.appendingPathComponent("disk")
      if fm.fileExists(atPath: disk.appendingPathComponent("Kradat.app").path) { tool("/usr/bin/hdiutil", ["detach", "-force", disk.path]) }
      if !fm.fileExists(atPath: disk.appendingPathComponent("Kradat.app").path) { try? fm.removeItem(at: u) }
    }
  }
}
