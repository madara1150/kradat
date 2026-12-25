// What the page may ask of the Mac: files the user has chosen, installed fonts, the clipboard, printing.
import AppKit
import CoreText
import PDFKit
import UniformTypeIdentifiers
import WebKit

/// The page reaches only files that the user opened, dropped or saved with this program. The list is kept for the recent files.
@MainActor
final class Files {
  private var known: [String] = UserDefaults.standard.stringArray(forKey: "files") ?? []
  private var once = Set<String>() // pictures and the like that are read a single time

  func allow(_ u: URL) -> [String: String] {
    let p = u.resolvingSymlinksInPath().path
    known.removeAll { $0 == p }; known.append(p); known = known.suffix(200)
    UserDefaults.standard.set(known, forKey: "files")
    return ["path": p, "name": u.lastPathComponent.precomposedStringWithCanonicalMapping]
  }
  func allowOnce(_ u: URL) -> [String: String] { let p = u.resolvingSymlinksInPath().path; once.insert(p); return ["path": p, "name": u.lastPathComponent.precomposedStringWithCanonicalMapping] }
  func toRead(_ p: String) -> URL? { once.remove(p) != nil || known.contains(p) ? URL(fileURLWithPath: p) : nil }
  func toWrite(_ p: String) -> URL? { known.contains(p) ? URL(fileURLWithPath: p) : nil }

  /// The new file is complete before it takes the place of the old one.
  nonisolated static func write(_ d: Data, to u: URL) throws {
    var bad: NSError?, inner: Error?
    NSFileCoordinator().coordinate(writingItemAt: u, options: .forReplacing, error: &bad) { u in
      do {
        let fm = FileManager.default
        if !fm.fileExists(atPath: u.path) { try d.write(to: u, options: .atomic); return }
        if !fm.isWritableFile(atPath: u.path) { throw Trouble(text: "ไฟล์นี้ตั้งไว้ให้อ่านอย่างเดียว ใช้ “บันทึกเป็น” แทน") }
        let dir = try fm.url(for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: u, create: true)
        defer { try? fm.removeItem(at: dir) }
        let t = dir.appendingPathComponent(u.lastPathComponent)
        try d.write(to: t)
        _ = try fm.replaceItemAt(u, withItemAt: t)
      } catch { inner = error }
    }
    if let e = inner ?? bad { throw e }
  }
  nonisolated static func read(_ u: URL) throws -> Data {
    var bad: NSError?, r: Result<Data, Error>?
    NSFileCoordinator().coordinate(readingItemAt: u, error: &bad) { u in r = Result { try Data(contentsOf: u) } } // also fetches it from iCloud
    if let bad { throw bad }
    return try r!.get()
  }
}

/// Fonts by PostScript name.
enum Fonts {
  static let all: [String: (family: String, style: String, full: String, file: URL)] = {
    var v: [String: (family: String, style: String, full: String, file: URL)] = [:], count: [URL: Int] = [:]
    for d in CTFontCollectionCreateMatchingFontDescriptors(CTFontCollectionCreateFromAvailableFonts(nil)) as? [CTFontDescriptor] ?? [] {
      func s(_ k: CFString) -> String? { CTFontDescriptorCopyAttribute(d, k) as? String }
      guard let name = s(kCTFontNameAttribute), let family = s(kCTFontFamilyNameAttribute), !family.hasPrefix("."), !name.hasPrefix("."), let u = CTFontDescriptorCopyAttribute(d, kCTFontURLAttribute) as? URL, ["ttf", "otf", "ttc", "otc"].contains(u.pathExtension.lowercased()) else { continue }
      v[name] = (family, s(kCTFontStyleNameAttribute) ?? "Regular", s(kCTFontDisplayNameAttribute) ?? name, u); count[u, default: 0] += 1
    }
    // A plain file with several styles is a variable font; its file draws only the regular one.
    return v.filter { count[$0.value.file] == 1 || $0.value.file.pathExtension.lowercased().hasSuffix("c") || $0.value.style == "Regular" }
  }()
}

/// Serves kradat://app/: the app folder, and what belongs to the native side under /native and /update.
final class Site: NSObject, WKURLSchemeHandler {
  struct Answer { var code = 200, type = "text/plain; charset=utf-8", data = Data() }
  private static let types = ["html": "text/html; charset=utf-8", "js": "text/javascript; charset=utf-8", "css": "text/css; charset=utf-8", "svg": "image/svg+xml", "png": "image/png", "ttf": "font/ttf", "wasm": "application/wasm", "webmanifest": "application/manifest+json"]
  private let root = Bundle.main.resourceURL!.appendingPathComponent("app").standardizedFileURL
  private let line = DispatchQueue(label: "files", qos: .userInitiated), news = DispatchQueue(label: "update")
  private var live = Set<ObjectIdentifier>()

  func webView(_: WKWebView, stop t: WKURLSchemeTask) { live.remove(ObjectIdentifier(t)) }
  func webView(_: WKWebView, start t: WKURLSchemeTask) {
    let id = ObjectIdentifier(t), q = t.request
    live.insert(id)
    func end(_ a: Answer) {
      DispatchQueue.main.async {
        guard self.live.remove(id) != nil else { return }
        t.didReceive(HTTPURLResponse(url: q.url!, statusCode: a.code, httpVersion: "HTTP/1.1", headerFields: ["Content-Type": a.type, "Content-Length": String(a.data.count), "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff"])!)
        t.didReceive(a.data)
        t.didFinish()
      }
    }
    func say(_ code: Int, _ s: String = "") { end(Answer(code: code, data: Data(s.utf8))) }
    /// Work away from the window; an error becomes the text the page shows.
    func work(_ on: DispatchQueue, _ f: @escaping () throws -> Answer) { on.async { do { end(try f()) } catch { end(Answer(code: 500, data: Data(error.localizedDescription.utf8))) } } }

    guard let u = q.url, u.host == "app", let c = URLComponents(url: u, resolvingAgainstBaseURL: false) else { return say(400) }
    let post = q.httpMethod == "POST", arg = { (n: String) in c.queryItems?.first { $0.name == n }?.value ?? "" }

    if u.path.hasPrefix("/update") {
      guard q.value(forHTTPHeaderField: "X-Kradat") == "1" else { return say(403) }
      let up = Updater.shared, json = "application/json"
      switch (u.path, post) {
      case ("/update", false): work(news) { Answer(type: json, data: up.status(now: false)) }
      case ("/update/now", false): work(news) { Answer(type: json, data: up.status(now: true)) }
      case ("/update/get", true): work(news) { up.download(); return Answer(type: json, data: up.status(now: false)) }
      case ("/update/run", true): work(news) { up.run(); return Answer(type: json, data: up.status(now: false)) }
      default: say(404)
      }
      return
    }
    if u.path == "/native/font" {
      guard let f = Fonts.all[arg("name")] else { return say(404) }
      return work(line) { Answer(type: "application/octet-stream", data: try Data(contentsOf: f.file)) }
    }
    if u.path.hasPrefix("/native/"), post {
      guard let d = body(q), String(d.count) == q.value(forHTTPHeaderField: "X-Size") else { return say(500, "ส่งข้อมูลไม่ครบ ไฟล์เดิมไม่เปลี่ยน") }
      if u.path == "/native/print" { return printing(d, arg("name")) { $0 == nil ? say(200) : say(500, $0!) } }
      guard u.path == "/native/file", let f = app.files.toWrite(arg("path")) else { return say(403, "ไม่ได้รับอนุญาตให้บันทึกไฟล์นี้") }
      return work(line) { try Files.write(d, to: f); return Answer() }
    }
    if u.path == "/native/file" {
      guard let f = app.files.toRead(arg("path")) else { return say(403, "ไม่ได้รับอนุญาตให้อ่านไฟล์นี้ เปิดจากปุ่มเปิดไฟล์อีกครั้ง") }
      guard FileManager.default.fileExists(atPath: f.path) else { return say(404) }
      return work(line) { Answer(type: "application/octet-stream", data: try Files.read(f)) }
    }
    let f = root.appendingPathComponent(u.path == "/" ? "index.html" : u.path).standardizedFileURL
    guard !post, f.path.hasPrefix(root.path + "/"), let type = Self.types[f.pathExtension], FileManager.default.fileExists(atPath: f.path) else { return say(404) }
    work(DispatchQueue.global(qos: .userInitiated)) { Answer(type: type, data: try Data(contentsOf: f)) }
  }

  private func body(_ q: URLRequest) -> Data? {
    if let d = q.httpBody { return d }
    guard let s = q.httpBodyStream else { return nil }
    var d = Data(), b = [UInt8](repeating: 0, count: 1 << 16)
    s.open(); defer { s.close() }
    while true { let n = s.read(&b, maxLength: b.count); if n < 0 { return nil }; if n == 0 { return d }; d.append(b, count: n) }
  }

  private func printing(_ d: Data, _ name: String, _ done: (String?) -> Void) {
    let info = NSPrintInfo.shared.copy() as! NSPrintInfo
    info.topMargin = 0; info.bottomMargin = 0; info.leftMargin = 0; info.rightMargin = 0
    guard let doc = PDFDocument(data: d), let first = doc.page(at: 0) else { return done("สร้างหน้าสำหรับพิมพ์ไม่ได้") }
    let s = first.bounds(for: .mediaBox).size, wide = (s.width > s.height) != (first.rotation % 180 != 0)
    info.paperSize = NSSize(width: min(s.width, s.height), height: max(s.width, s.height)); info.orientation = wide ? .landscape : .portrait
    #if TEST
    info.jobDisposition = .save; info.dictionary()[NSPrintInfo.AttributeKey.jobSavingURL] = Test.dir.appendingPathComponent("printed.pdf")
    #endif
    guard let op = doc.printOperation(for: info, scalingMode: .pageScaleDownToFit, autoRotate: true) else { return done("เปิดหน้าต่างพิมพ์ไม่ได้") }
    op.jobTitle = name
    #if TEST
    op.showsPrintPanel = false; op.showsProgressPanel = false
    #endif
    done(nil)
    op.runModal(for: app.window, delegate: nil, didRun: nil, contextInfo: nil)
  }
}

extension App: WKScriptMessageHandlerWithReply {
  func userContentController(_: WKUserContentController, didReceive m: WKScriptMessage) async -> (Any?, String?) {
    guard m.frameInfo.isMainFrame, m.frameInfo.securityOrigin.protocol == "kradat", let o = m.body as? [String: Any], let what = o["what"] as? String else { return (nil, "no") }
    let text = { (k: String) in o[k] as? String ?? "" }, ext = (o["ext"] as? [String] ?? []).compactMap { UTType(filenameExtension: $0) }
    switch what {
    case "ready":
      ready = true
      placeLights()
      let v = waiting; waiting = []; open(v)
    case "state":
      dirty = o["dirty"] as? Bool ?? false
      window.isDocumentEdited = dirty
      if let t = o["theme"] as? String { window.appearance = t == "auto" ? nil : NSAppearance(named: t == "dark" ? .darkAqua : .aqua) }
      if let n = UInt32(text("color").dropFirst(), radix: 16), !text("color").isEmpty {
        let c = NSColor(srgbRed: CGFloat(n >> 16 & 255) / 255, green: CGFloat(n >> 8 & 255) / 255, blue: CGFloat(n & 255) / 255, alpha: 1)
        window.backgroundColor = c; page.underPageBackgroundColor = c
      }
      window.title = page.title.flatMap { $0.isEmpty ? nil : $0 } ?? "กระดาษ"
      placeLights()
    case "drag":
      guard let e = lastDown, NSEvent.pressedMouseButtons & 1 == 1 || e.clickCount == 2 else { break }
      if e.clickCount == 2 {
        switch UserDefaults.standard.string(forKey: "AppleActionOnDoubleClick") { case "Minimize": window.performMiniaturize(nil); case "None": break; default: window.performZoom(nil) }
      } else { window.performDrag(with: e) }
    case "close": NSApp.terminate(nil)
    case "open":
      #if TEST
      if let v = Test.picked() { return (v.map(files.allow), nil) }
      #endif
      let p = NSOpenPanel()
      p.allowedContentTypes = ext; p.allowsMultipleSelection = o["multiple"] as? Bool ?? false; p.canChooseDirectories = false
      guard await p.beginSheetModal(for: window) == .OK else { return ([], nil) }
      return (p.urls.map(o["once"] as? Bool == true ? files.allowOnce : files.allow), nil)
    case "save":
      #if TEST
      if let v = Test.picked() { return (files.allow(v[0]), nil) }
      #endif
      let p = NSSavePanel()
      p.allowedContentTypes = ext; p.nameFieldStringValue = text("name"); p.canCreateDirectories = true; p.isExtensionHidden = false
      guard await p.beginSheetModal(for: window) == .OK, let u = p.url else { return (nil, nil) }
      return (files.allow(u), nil)
    case "stat":
      guard let u = files.toWrite(text("path")), let a = try? FileManager.default.attributesOfItem(atPath: u.path) else { return (nil, nil) }
      return (["size": a[.size] as? Int ?? 0, "time": (((a[.modificationDate] as? Date)?.timeIntervalSince1970 ?? 0) * 1000).rounded()] as [String: Any], nil)
    case "fonts": return (Fonts.all.map { ["postscriptName": $0.key, "family": $0.value.family, "style": $0.value.style, "fullName": $0.value.full] }, nil)
    case "copy":
      let b = NSPasteboard.general
      b.clearContents(); b.setString(text("text"), forType: .string)
      if !text("html").isEmpty { b.setString(text("html"), forType: .html) }
    case "paste":
      let b = NSPasteboard.general
      var r: [String: String] = ["text": b.string(forType: .string) ?? "", "html": b.string(forType: .html) ?? ""]
      if let d = b.data(forType: .png) ?? b.data(forType: .tiff).flatMap({ NSBitmapImageRep(data: $0)?.representation(using: .png, properties: [:]) }) { r["png"] = d.base64EncodedString() }
      return (r, nil)
    default:
      #if TEST
      if what.hasPrefix("test.") { return (await Test.answer(what, o, self), nil) }
      #endif
      return (nil, "no")
    }
    return (nil, nil)
  }
}
