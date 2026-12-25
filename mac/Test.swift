#if TEST // only in the builds that mac/test.mjs makes: runs its steps, presses real keys and buttons, and answers file panels
import AppKit
import WebKit

@MainActor
enum Test {
  nonisolated static let dir = URL(fileURLWithPath: "/tmp/kradat-test")

  static func start(_ a: App) { Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { _ in MainActor.assumeIsolated { tick(a) } } }
  private static func tick(_ a: App) {
    let f = dir.appendingPathComponent("in.js")
    guard a.ready, let s = try? String(contentsOf: f, encoding: .utf8) else { return }
    try? FileManager.default.removeItem(at: f)
    a.page.callAsyncJavaScript(s, arguments: [:], in: nil, in: .page) { r in
      var o: [String: Any] = [:]
      switch r {
      case .success(let v): o["value"] = v
      case .failure(let e): o["error"] = "\((e as NSError).userInfo["WKJavaScriptExceptionMessage"] ?? e.localizedDescription)"
      }
      try? JSONSerialization.data(withJSONObject: o).write(to: dir.appendingPathComponent("out.json"), options: .atomic)
    }
  }
  /// The files a panel would have given.
  static func picked() -> [URL]? {
    let f = dir.appendingPathComponent("pick.json")
    guard let d = try? Data(contentsOf: f), let v = try? JSONDecoder().decode([String].self, from: d) else { return nil }
    try? FileManager.default.removeItem(at: f)
    return v.map { URL(fileURLWithPath: $0) }
  }

  static func answer(_ what: String, _ o: [String: Any], _ a: App) async -> Any? {
    let w = a.window!, n = { (k: String) in (o[k] as? NSNumber)?.doubleValue ?? 0 }
    var f: NSEvent.ModifierFlags = []
    for m in o["mods"] as? [String] ?? [] { f.insert(["cmd": .command, "shift": .shift, "alt": .option, "ctrl": .control, "fn": [.function, .numericPad]][m]!) }
    switch what {
    case "test.key":
      let c = o["chars"] as? String ?? "", plain = o["plain"] as? String ?? c
      for t in [NSEvent.EventType.keyDown, .keyUp] {
        if let e = NSEvent.keyEvent(with: t, location: .zero, modifierFlags: f, timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: w.windowNumber, context: nil, characters: c, charactersIgnoringModifiers: plain, isARepeat: false, keyCode: UInt16(n("code"))) { NSApp.sendEvent(e) }
      }
    case "test.click":
      let p = NSPoint(x: n("x"), y: w.contentView!.frame.height - n("y")), right = o["right"] as? Bool ?? false
      func send(_ t: NSEvent.EventType, _ c: Int) { if let e = NSEvent.mouseEvent(with: t, location: p, modifierFlags: f, timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: w.windowNumber, context: nil, eventNumber: 0, clickCount: c, pressure: 1) { NSApp.sendEvent(e) } }
      send(.mouseMoved, 0)
      for c in 1...max(1, Int(n("count"))) { send(right ? .rightMouseDown : .leftMouseDown, c); send(right ? .rightMouseUp : .leftMouseUp, c) }
    case "test.menu":
      for m in NSApp.mainMenu!.items { if let s = m.submenu, let i = s.items.firstIndex(where: { $0.title == o["title"] as? String }) { s.performActionForItem(at: i); return true } }
      return false
    case "test.menus": return NSApp.mainMenu!.items.map { ($0.submenu?.title ?? "") + ": " + ($0.submenu?.items.map(\.title).joined(separator: ", ") ?? "") }
    case "test.full": w.toggleFullScreen(nil)
    case "test.drop": return a.page.performDragOperation(Drop((o["paths"] as? [String] ?? []).map { URL(fileURLWithPath: $0) }, w))
    case "test.panel": return w.attachedSheet.map { "\(type(of: $0))" } ?? ""
    case "test.cancel": if let s = w.attachedSheet { w.endSheet(s, returnCode: .cancel) }
    case "test.window": return ["title": w.title, "edited": w.isDocumentEdited, "full": w.styleMask.contains(.fullScreen), "dark": w.effectiveAppearance.name.rawValue, "lights": "\(w.standardWindowButton(.closeButton)!.superview!.convert(w.standardWindowButton(.closeButton)!.frame, to: nil))"] as [String: Any]
    case "test.crash": Task { try? await Task.sleep(nanoseconds: 100_000_000); a.page.perform(NSSelectorFromString("_killWebContentProcessAndResetState")) }
    default: break
    }
    return nil
  }
}

final class Drop: NSObject, NSDraggingInfo {
  let draggingPasteboard = NSPasteboard(name: .init("kradat-test")), draggingDestinationWindow: NSWindow?
  init(_ v: [URL], _ w: NSWindow) { draggingDestinationWindow = w; super.init(); draggingPasteboard.clearContents(); draggingPasteboard.writeObjects(v as [NSURL]) }
  var draggingSourceOperationMask: NSDragOperation { .copy }
  var draggingLocation: NSPoint { NSPoint(x: 300, y: 300) }
  var draggedImageLocation: NSPoint { draggingLocation }
  var draggedImage: NSImage? { nil }
  var draggingSource: Any? { nil }
  var draggingSequenceNumber: Int { 1 }
  func slideDraggedImage(to _: NSPoint) {}
  var draggingFormation: NSDraggingFormation = .default
  var animatesToDestination = false
  var numberOfValidItemsForDrop = 1
  func enumerateDraggingItems(options _: NSDraggingItemEnumerationOptions, for _: NSView?, classes _: [AnyClass], searchOptions _: [NSPasteboard.ReadingOptionKey: Any], using _: @escaping (NSDraggingItem, Int, UnsafeMutablePointer<ObjCBool>) -> Void) {}
  var springLoadingHighlight: NSSpringLoadingHighlight { .none }
  func resetSpringLoading() {}
}
#endif
