// Isolated macOS browser surface. Only the local browser.html fixture is loaded.
import AppKit
import WebKit

guard CommandLine.arguments.count == 2, let id=UUID(uuidString: CommandLine.arguments[1]) else { exit(2) }
let source=try String(contentsOfFile:"scripts/browser.html",encoding:.utf8)
let html=source.replacingOccurrences(of:"location.hash.slice(1)",with:"\"\(id.uuidString.lowercased())\"")
let app=NSApplication.shared
app.setActivationPolicy(.regular)
let bounds=NSRect(x:0,y:0,width:720,height:480)
let window=NSWindow(contentRect:bounds,styleMask:[.titled,.closable,.resizable],backing:.buffered,defer:false)
window.title="OpenSky WebKit"
let config=WKWebViewConfiguration()
config.websiteDataStore=WKWebsiteDataStore.nonPersistent()
let view=WKWebView(frame:bounds,configuration:config)
let observation=view.observe(\.title,options:[.new]) { browser, _ in
    if let title=browser.title, title.hasPrefix(id.uuidString.lowercased()) {
        window.title=title
        print("WebKit fixture state \(title.suffix(1))")
        fflush(stdout)
    }
}
window.contentView=view
window.center()
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(view)
app.activate(ignoringOtherApps:true)
view.loadHTMLString(html,baseURL:nil)
withExtendedLifetime(observation) { app.run() }
