// The Mac program: one window that shows the app folder with the WebKit of macOS, the menu bar, and leaving without losing work.
import AppKit
import UniformTypeIdentifiers
import WebKit

let appVersion = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0.0.0"
let kinds = ["docx", "xlsx", "pdf", "csv", "txt"]

struct Trouble: LocalizedError { let text: String; var errorDescription: String? { text } }

/// The page. Documents dropped on it are opened from where they are, so that they can be saved there too.
final class Page: WKWebView {
  var take: (([URL]) -> Void)?
  override func performDragOperation(_ i: NSDraggingInfo) -> Bool {
    let v = i.draggingPasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? []
    guard !v.isEmpty, v.allSatisfy({ kinds.contains($0.pathExtension.lowercased()) }) else { return super.performDragOperation(i) }
    super.draggingExited(i)
    take?(v)
    return true
  }
  /// Boxes to type in keep the menu of the system, without the entries of a web browser.
  override func willOpenMenu(_ m: NSMenu, with e: NSEvent) {
    super.willOpenMenu(m, with: e)
    for i in m.items where ["Reload", "GoBack", "GoForward", "OpenLink", "DownloadLinkedFile", "SearchWeb"].contains(where: { i.identifier?.rawValue == "WKMenuItemIdentifier" + $0 }) { m.removeItem(i) }
  }
}

@MainActor
final class App: NSObject, NSApplicationDelegate, NSWindowDelegate, WKNavigationDelegate, WKUIDelegate {
  var window: NSWindow!, page: Page!
  var dirty = false, sure = false, asking = false, ready = false
  var waiting: [URL] = [] // files from Finder, until the page can take them
  var lastDown: NSEvent?, naming: NSKeyValueObservation?
  let site = Site(), files = Files()

  func applicationDidFinishLaunching(_: Notification) {
    let c = WKWebViewConfiguration()
    c.setURLSchemeHandler(site, forURLScheme: "kradat")
    c.userContentController.addScriptMessageHandler(self, contentWorld: .page, name: "kradat")
    if CommandLine.arguments.contains("--updated") {
      c.userContentController.addUserScript(WKUserScript(source: "if (!sessionStorage.told) { sessionStorage.told = 1; sessionStorage.updated = '\(appVersion)'; }", injectionTime: .atDocumentStart, forMainFrameOnly: true))
    }
    page = Page(frame: .zero, configuration: c)
    page.navigationDelegate = self
    page.uiDelegate = self
    page.take = { [weak self] in self?.open($0) }

    window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1360, height: 860), styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
    window.titlebarAppearsTransparent = true
    window.titleVisibility = .hidden
    window.title = "กระดาษ"
    window.minSize = NSSize(width: 640, height: 420)
    window.isReleasedWhenClosed = false
    window.tabbingMode = .disallowed
    window.contentView = page
    window.delegate = self
    window.center()
    window.setFrameAutosaveName("main")
    window.makeKeyAndOrderFront(nil)
    window.makeFirstResponder(page)
    NSApp.mainMenu = menus()
    NSApp.activate(ignoringOtherApps: true)
    NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] e in self?.lastDown = e; return e }
    placeLights()
    naming = page.observe(\.title) { [weak self] p, _ in MainActor.assumeIsolated { if let t = p.title, !t.isEmpty { self?.window.title = t } } }
    page.load(URLRequest(url: URL(string: "kradat://app/")!))
    Updater.shared.clean()
    #if TEST
    Test.start(self)
    #endif
  }

  func js(_ code: String, _ args: [String: Any] = [:]) { page.callAsyncJavaScript(code, arguments: args, in: nil, in: .page) { _ in } }

  // ---- files from Finder, the Dock and the page ----
  func application(_: NSApplication, open urls: [URL]) { open(urls.filter(\.isFileURL)) }
  func open(_ v: [URL]) {
    guard ready else { waiting += v; return }
    if !v.isEmpty { js("return kradat.openPaths(v)", ["v": v.map(files.allow)]) }
  }

  // ---- the window ----
  /// The three buttons of the window belong in the middle of the page's own top bar, 40 points high.
  func placeLights() {
    guard !window.styleMask.contains(.fullScreen), let close = window.standardWindowButton(.closeButton), let bar = close.superview, let box = bar.superview else { return }
    let high: CGFloat = 40
    box.frame = NSRect(x: box.frame.minX, y: window.frame.height - high, width: box.frame.width, height: high)
    bar.frame = NSRect(x: 0, y: 0, width: bar.frame.width, height: high)
    var x: CGFloat = 13
    for k in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton] {
      guard let b = window.standardWindowButton(k) else { continue }
      b.setFrameOrigin(NSPoint(x: x, y: (high - b.frame.height) / 2))
      x += b.frame.width + 6
    }
    js("document.documentElement.style.setProperty('--lights', w + 'px')", ["w": Double(x + 8)])
  }
  func windowDidResize(_: Notification) { placeLights() }
  func windowDidBecomeKey(_: Notification) { placeLights() }
  func windowDidEnterFullScreen(_: Notification) { js("document.documentElement.dataset.full = ''") }
  func windowWillExitFullScreen(_: Notification) { js("delete document.documentElement.dataset.full") }
  func windowDidExitFullScreen(_: Notification) { placeLights() }

  // ---- leaving ----
  func windowShouldClose(_: NSWindow) -> Bool { NSApp.terminate(nil); return false }
  func applicationShouldTerminate(_: NSApplication) -> NSApplication.TerminateReply {
    if sure || !ready || !dirty { return .terminateNow }
    if !asking {
      asking = true
      page.callAsyncJavaScript("return await kradat.leave()", arguments: [:], in: nil, in: .page) { [weak self] r in
        guard let self else { return }
        self.asking = false
        if case .success(let v) = r, v as? Bool == true { self.sure = true; NSApp.terminate(nil) }
      }
    }
    return .terminateCancel
  }
  func applicationShouldHandleReopen(_: NSApplication, hasVisibleWindows _: Bool) -> Bool { window.makeKeyAndOrderFront(nil); return true }
  func applicationSupportsSecureRestorableState(_: NSApplication) -> Bool { true }

  // ---- the page stays the page ----
  func webView(_: WKWebView, decidePolicyFor a: WKNavigationAction) async -> WKNavigationActionPolicy {
    guard let u = a.request.url else { return .cancel }
    if a.targetFrame == nil { outside(u); return .cancel }
    return u.scheme == "kradat" && u.host == "app" ? .allow : .cancel
  }
  func webView(_: WKWebView, createWebViewWith _: WKWebViewConfiguration, for a: WKNavigationAction, windowFeatures _: WKWindowFeatures) -> WKWebView? {
    if let u = a.request.url { outside(u) }
    return nil
  }
  func outside(_ u: URL) { if ["http", "https", "mailto", "tel", "ftp"].contains(u.scheme?.lowercased() ?? "") { NSWorkspace.shared.open(u) } }
  /// When WebKit stops, unsaved work is on the start page of the new one.
  func webViewWebContentProcessDidTerminate(_: WKWebView) { ready = false; dirty = false; page.reload() }

  // ---- menu bar ----
  @objc func command(_ i: NSMenuItem) { if ready, let n = i.representedObject as? String { js("kradat.command(n)", ["n": n]) } }
  @objc func site(_: Any?) { outside(URL(string: "https://github.com/madara1150/kradat")!) }

  func menus() -> NSMenu {
    let bar = NSMenu()
    func add(_ title: String, _ items: [NSMenuItem]) -> NSMenu {
      let m = NSMenu(title: title), i = NSMenuItem()
      items.forEach(m.addItem); i.submenu = m; bar.addItem(i)
      return m
    }
    func page(_ t: String, _ name: String, _ key: String = "", _ mods: NSEvent.ModifierFlags = .command) -> NSMenuItem {
      let i = NSMenuItem(title: t, action: #selector(command), keyEquivalent: key)
      i.keyEquivalentModifierMask = mods; i.representedObject = name; i.target = self
      return i
    }
    func std(_ t: String, _ s: Selector, _ key: String = "", _ mods: NSEvent.ModifierFlags = .command) -> NSMenuItem {
      let i = NSMenuItem(title: t, action: s, keyEquivalent: key); i.keyEquivalentModifierMask = mods
      return i
    }
    let line = { NSMenuItem.separator() }, services = NSMenuItem(title: "บริการ", action: nil, keyEquivalent: "")
    services.submenu = NSMenu(title: "บริการ"); NSApp.servicesMenu = services.submenu
    _ = add("กระดาษ", [std("เกี่ยวกับกระดาษ", #selector(NSApplication.orderFrontStandardAboutPanel(_:))), page("เช็กรุ่นใหม่…", "update"), line(), services, line(),
      std("ซ่อนกระดาษ", #selector(NSApplication.hide(_:)), "h"), std("ซ่อนแอปอื่น", #selector(NSApplication.hideOtherApplications(_:)), "h", [.command, .option]), std("แสดงทั้งหมด", #selector(NSApplication.unhideAllApplications(_:))), line(),
      std("ออกจากกระดาษ", #selector(NSApplication.terminate(_:)), "q")])
    _ = add("ไฟล์", [page("เอกสารใหม่", "doc", "n"), page("ตารางใหม่", "sheet", "n", [.command, .option]), page("เปิด…", "open", "o"), line(), page("ปิดไฟล์", "close", "w"), page("บันทึก", "save", "s"), page("บันทึกเป็น…", "saveas", "s", [.command, .shift]), line(), page("พิมพ์…", "print", "p")])
    _ = add("แก้ไข", [page("เลิกทำ", "undo", "z"), page("ทำซ้ำ", "redo", "z", [.command, .shift]), line(), std("ตัด", #selector(NSText.cut(_:)), "x"), std("คัดลอก", #selector(NSText.copy(_:)), "c"), std("วาง", #selector(NSText.paste(_:)), "v"), page("เลือกทั้งหมด", "all", "a"), line(), page("ค้นหา…", "find", "f"), page("ค้นหาคำสั่ง…", "palette", "k")])
    _ = add("มุมมอง", [page("หน้าแรก", "home"), line(), page("ขยาย", "in"), page("ย่อ", "out"), page("ขนาดจริง", "full"), line(), std("เต็มหน้าจอ", #selector(NSWindow.toggleFullScreen(_:)), "f", [.command, .control])])
    NSApp.windowsMenu = add("หน้าต่าง", [std("ย่อหน้าต่าง", #selector(NSWindow.performMiniaturize(_:)), "m"), std("ซูม", #selector(NSWindow.performZoom(_:)))])
    let web = std("กระดาษบน GitHub", #selector(site(_:))); web.target = self
    NSApp.helpMenu = add("วิธีใช้", [web])
    return bar
  }
}

// Text is typed into the page as it is: no curly quotes in formulas, no corrections, and a held key repeats.
UserDefaults.standard.register(defaults: ["ApplePressAndHoldEnabled": false, "NSFullScreenMenuItemEverywhere": false])
for k in ["WebAutomaticQuoteSubstitutionEnabled", "WebAutomaticDashSubstitutionEnabled", "WebAutomaticTextReplacementEnabled", "WebAutomaticSpellingCorrectionEnabled", "WebContinuousSpellCheckingEnabled", "NSAutomaticPeriodSubstitutionEnabled", "NSAutomaticCapitalizationEnabled"] { UserDefaults.standard.set(false, forKey: k) }

let app = MainActor.assumeIsolated { App() }
NSApplication.shared.setActivationPolicy(.regular)
NSApplication.shared.delegate = app
NSApplication.shared.run()
