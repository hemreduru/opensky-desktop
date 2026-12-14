// Narrow adapter for AppKit accessibility. One selected editor per process.
import Foundation
import AppKit
import ApplicationServices
import ScreenCaptureKit
import ImageIO

typealias Object = [String: Any]
func reply(_ obj: Any) {
    guard let bytes = try? JSONSerialization.data(withJSONObject: obj, options: [.fragmentsAllowed]) else { exit(2) }
    FileHandle.standardOutput.write(bytes + Data([10]))
}
func fail(_ error: String) -> Never { reply(["error":error]); exit(1) }

// JSONSerialization boxes integers in NSNumber while the Accessibility
// adapter builds Swift values. Compare typed fields, including every bound.
func sameBounds(_ a:Object, _ b:Object)->Bool {
    ["x","y","width","height"].allSatisfy {key in
        guard let left=a[key] as? Int, let right=b[key] as? Int else {return false}
        return left == right
    }
}
func sameView(_ a:Object, _ b:Object)->Bool {
    guard let first=a["bounds"] as? Object, let second=b["bounds"] as? Object,
          sameBounds(first,second) else {return false}
    for key in ["active","editable"] {
        guard let x=a[key] as? Bool, let y=b[key] as? Bool, x==y else {return false}
    }
    for key in ["element","text"] {
        guard let x=a[key] as? String,let y=b[key] as? String,x.utf8.elementsEqual(y.utf8) else {return false}
    }
    return true
}
func value(_ node: AXUIElement, _ key: String) -> CFTypeRef? {
    var field: CFTypeRef?
    guard AXUIElementCopyAttributeValue(node,key as CFString,&field) == .success else { return nil }
    return field
}
func string(_ node: AXUIElement, _ key: String) -> String {
    (value(node,key) as? String) ?? ""
}
func rect(_ node: AXUIElement) -> CGRect? {
    var p = CGPoint.zero
    var s = CGSize.zero
    guard let position = value(node,kAXPositionAttribute), let size = value(node,kAXSizeAttribute),
          CFGetTypeID(position) == AXValueGetTypeID(), CFGetTypeID(size) == AXValueGetTypeID(),
          AXValueGetValue(position as! AXValue,.cgPoint,&p),
          AXValueGetValue(size as! AXValue,.cgSize,&s) else {return nil}
    return CGRect(origin:p, size:s)
}
// Accessibility objects live only as long as their helper process. Rebind
// to one WindowServer ID, never a hash of a transient AX handle.
func visibleSurfaces()->[Object] {
    (CGWindowListCopyWindowInfo([.optionOnScreenOnly,.excludeDesktopElements],kCGNullWindowID) as? [Object]) ?? []
}
func stableID(_ app:NSRunningApplication, _ window:AXUIElement, _ surfaces:[Object])->String? {
    guard let r=rect(window) else {return nil}
    // An app without a Launch Services record can have no launchDate.
    let birth=Int(app.launchDate?.timeIntervalSince1970 ?? 0)
    let pid=app.processIdentifier
    let ids=surfaces.compactMap { entry -> Int? in
        guard let owner=entry[kCGWindowOwnerPID as String] as? NSNumber, owner.int32Value==pid,
              let level=entry[kCGWindowLayer as String] as? NSNumber,level.intValue==0,
              let box=entry[kCGWindowBounds as String] as? Object,
              let frame=CGRect(dictionaryRepresentation:box as CFDictionary),
              abs(frame.minX-r.minX)<2,abs(frame.minY-r.minY)<2,
              abs(frame.width-r.width)<2,abs(frame.height-r.height)<2 else {return nil}
        return (entry[kCGWindowNumber as String] as? NSNumber)?.intValue
    }
    guard ids.count==1 else {
        if ProcessInfo.processInfo.environment["GITHUB_ACTIONS"]=="true",app.localizedName=="WebKitFixture" {
            FileHandle.standardError.write(Data("Fixture window matches: \(ids.count)\n".utf8))
        }
        return nil
    }
    return "\(pid):\(birth):\(ids[0])"
}
func editors(_ node: AXUIElement, _ depth:Int = 0) -> [AXUIElement] {
    if depth > 12 || string(node,kAXSubroleAttribute) == "AXSecureTextField" {return []}
    if string(node,kAXRoleAttribute) == "AXTextArea" {return [node]}
    let children = (value(node,kAXChildrenAttribute) as? [AXUIElement]) ?? []
    return children.prefix(100).flatMap {editors($0,depth+1)}
}
struct Editor {
    let target: Object
    let app: NSRunningApplication
    let window: AXUIElement
    let field: AXUIElement

    func inspect(_ owner:Int32) -> Object {
        guard let front = NSWorkspace.shared.frontmostApplication?.processIdentifier,
              front == owner || front == app.processIdentifier,
              !app.isTerminated, !app.isHidden,
              (value(window,kAXMinimizedAttribute) as? Bool) != true,
              let area = rect(field),
              let text = value(field,kAXValueAttribute) as? String else {fail("target_inactive")}
        guard text.utf8.count <= 65536 else {fail("document_too_large")}
        var canEdit = DarwinBoolean(false)
        AXUIElementIsAttributeSettable(field,kAXSelectedTextAttribute as CFString,&canEdit)
        return ["element":target["id"]!, "active":true, "editable":canEdit.boolValue, "text":text,
                "bounds":["x":Int(area.minX),"y":Int(area.minY),"width":Int(area.width),"height":Int(area.height)]]
    }

    @MainActor func capture() async {
        guard let r = rect(window), let windows = try? await SCShareableContent.excludingDesktopWindows(true,onScreenWindowsOnly:true) else {fail("screen_permission_required")}
        let matches = windows.windows.filter { $0.owningApplication?.processID == app.processIdentifier &&
            abs($0.frame.origin.x-r.origin.x)<2 && abs($0.frame.origin.y-r.origin.y)<2 &&
            abs($0.frame.width-r.width)<2 && abs($0.frame.height-r.height)<2 }
        guard matches.count == 1, r.width*r.height <= 16000000 else {fail("ambiguous_capture")}
        let config = SCStreamConfiguration()
        config.width=Int(r.width)
        config.height=Int(r.height)
        config.showsCursor=false
        config.ignoreShadowsSingleWindow=true
        let filter=SCContentFilter(desktopIndependentWindow:matches[0])
        let data=NSMutableData()
        guard let image = try? await SCScreenshotManager.captureImage(contentFilter:filter,configuration:config),
              let destination=CGImageDestinationCreateWithData(data, "public.png" as CFString, 1, nil)
              else {fail("capture_failed")}
        CGImageDestinationAddImage(destination,image,nil)
        guard CGImageDestinationFinalize(destination) else {fail("capture_failed")}
        reply((data as Data).base64EncodedString())
    }

    func act(_ action:Object,_ view:Object) {
        let result: AXError
        switch action["tool"] as? String {
        case "invoke":
            result=AXUIElementSetAttributeValue(field,kAXFocusedAttribute as CFString,kCFBooleanTrue)
        case "type_text":
            guard let text=action["text"] as? String, let previous=view["text"] as? String else {fail("invalid_text")}
            var end=CFRange(location:previous.utf16.count,length:0)
            guard let range=AXValueCreate(.cfRange,&end),
                  AXUIElementSetAttributeValue(field,kAXSelectedTextRangeAttribute as CFString,range) == .success else {fail("selection_failed")}
            result=AXUIElementSetAttributeValue(field,kAXSelectedTextAttribute as CFString,text as CFString)
        case "scroll":
            guard let lines=action["lines"] as? Int, let parent=value(field,kAXParentAttribute),
                  CFGetTypeID(parent)==AXUIElementGetTypeID(),
                  let bar=value(parent as! AXUIElement,kAXVerticalScrollBarAttribute),
                  CFGetTypeID(bar)==AXUIElementGetTypeID() else {fail("scroll_unavailable")}
            let scrollbar=bar as! AXUIElement
            let direction=lines>0 ? kAXIncrementAction : kAXDecrementAction
            for _ in 0..<min(abs(lines),20) {
                guard AXUIElementPerformAction(scrollbar,direction as CFString) == .success else {fail("scroll_failed")}
            }
            result = .success
        default: fail("unsupported")
        }
        guard result == .success else {fail("editor_rejected")}
        reply(NSNull())
    }
}
func candidates() -> [Editor] {
    let surfaces=visibleSurfaces()
    var result:[Editor]=[]
    for app in NSWorkspace.shared.runningApplications where ["com.apple.TextEdit","com.coteditor.CotEditor"].contains(app.bundleIdentifier ?? "") && !app.isHidden {
        let pid = app.processIdentifier
        let application = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(application,0.6)
        let windows = (value(application,kAXWindowsAttribute) as? [AXUIElement]) ?? []
        for window in windows {
            guard (value(window,kAXMinimizedAttribute) as? Bool) != true else {continue}
            let fields=editors(window)
            guard fields.count == 1 else {continue}
            guard let root=stableID(app,window,surfaces) else {continue}
            let id=root+":editor"
            result.append(Editor(target:["id":id,"app":app.localizedName ?? "Editor","title":string(window,kAXTitleAttribute)],app:app,window:window,field:fields[0]))
        }
    }
    return result
}
struct ApplicationWindow {
    let target: Object
    let app: NSRunningApplication
    let window: AXUIElement

    var geometry: Object {
        guard let r = rect(window), r.width > 1, r.height > 1 else {fail("bounds_unavailable")}
        return ["x":Int(r.minX), "y":Int(r.minY), "width":Int(r.width), "height":Int(r.height)]
    }

    static func visible(_ owner:Int32) -> [ApplicationWindow] {
        let surfaces=visibleSurfaces()
        var list:[ApplicationWindow]=[]
        for app in NSWorkspace.shared.runningApplications where app.activationPolicy == .regular && !app.isHidden && app.processIdentifier != owner {
            if ["com.apple.SecurityAgent","com.apple.loginwindow","io.github.hemreduru.opensky"].contains(app.bundleIdentifier ?? "") {continue}
            let pid=app.processIdentifier
            let application=AXUIElementCreateApplication(pid)
            AXUIElementSetMessagingTimeout(application,0.3)
            let windows=(value(application,kAXWindowsAttribute) as? [AXUIElement]) ?? []
            for win in windows {
                guard (value(win,kAXMinimizedAttribute) as? Bool) != true,
                    string(win,kAXSubroleAttribute) == "AXStandardWindow", rect(win) != nil else {continue}
                guard let id=stableID(app,win,surfaces) else {continue}
                let target:Object=["id":id,"app":app.localizedName ?? "App","title":string(win,kAXTitleAttribute)]
                list.append(ApplicationWindow(target:target,app:app,window:win))
            }
        }
        return list
    }

    // Web content may only expose the containing AXWindow through an
    // ancestor. Require the exact selected window and reject secure ancestors.
    func ownsPoint(_ element:AXUIElement)->Bool {
        var node=element
        for _ in 0..<32 {
            if string(node,kAXSubroleAttribute)=="AXSecureTextField" {return false}
            if CFEqual(node,window) {return true}
            if let owner=value(node,kAXWindowAttribute) {return CFEqual(owner,window)}
            if let top=value(node,kAXTopLevelUIElementAttribute), CFEqual(top,window) {return true}
            guard let parent=value(node,kAXParentAttribute),CFGetTypeID(parent)==AXUIElementGetTypeID() else {return false}
            node=parent as! AXUIElement
        }
        return false
    }

    // AppKit applies mouse-down hit testing, including transparent windows
    // that intentionally pass input through to the application below.
    @MainActor func foregroundNumber(_ point:CGPoint)->Int64 {
        guard CGPreflightScreenCaptureAccess(), AXIsProcessTrusted(), let expected=rect(window),
              let first=NSScreen.screens.first else {fail("screen_permission_required")}
        let screenPoint = NSPoint(x:point.x,y:first.frame.maxY-point.y)
        let id=NSWindow.windowNumber(at:screenPoint,belowWindowWithWindowNumber:0)
        guard id>0,let entries=CGWindowListCopyWindowInfo(.optionIncludingWindow,CGWindowID(id)) as? [Object],
              let entry=entries.first, let pid=entry[kCGWindowOwnerPID as String] as? NSNumber,
              pid.int32Value==app.processIdentifier else {fail("point_covered")}
        guard let box=entry[kCGWindowBounds as String] as? Object,
              let frame=CGRect(dictionaryRepresentation:box as CFDictionary),frame.contains(point),
              abs(frame.minX-expected.minX)<2,abs(frame.minY-expected.minY)<2,
              abs(frame.width-expected.width)<2,abs(frame.height-expected.height)<2 else {fail("window_moved")}
        guard let key=target["id"] as? String,key.hasSuffix(":\(id)") else {fail("target_replaced")}
        return Int64(id)
    }
    @MainActor func dispatch(_ request:Object) {
        guard let bounds=request["bounds"] as? Object,
              let step=request["step"] as? Object, let action=step["action"] as? String,
              let x=request["x"] as? Int, let y=request["y"] as? Int else {fail("invalid_dispatch")}
        guard sameBounds(bounds,geometry) else {fail("window_moved")}
        FileHandle.standardOutput.write(Data("ready\n".utf8))
        guard readLine()=="commit" else {fail("cancelled")}
        let pid=app.processIdentifier
        let axApp=AXUIElementCreateApplication(pid)
        if !app.isActive { _=app.activate(options:[]) }
        _=AXUIElementPerformAction(window,kAXRaiseAction as CFString)
        Thread.sleep(forTimeInterval:0.12)
        guard app.isActive, let front=value(axApp,kAXFocusedWindowAttribute), CFEqual(front,window),
              sameBounds(bounds,geometry) else {fail("target_inactive")}
        FileHandle.standardOutput.write(Data("dispatch\n".utf8))
        guard readLine()=="commit", app.isActive, let current=value(axApp,kAXFocusedWindowAttribute), CFEqual(current,window) else {fail("cancelled")}
        let pt=CGPoint(x:x,y:y)
        if action=="click" || action=="double_click" || action=="scroll" {
            let number=foregroundNumber(pt)
            var hit:AXUIElement?
            let status=AXUIElementCopyElementAtPosition(axApp,Float(x),Float(y),&hit)
            if status == .success, let element=hit {
                if string(element,kAXSubroleAttribute)=="AXSecureTextField" {fail("protected")}
                if let owner=value(element,kAXWindowAttribute), !CFEqual(owner,window), !ownsPoint(element) {fail("point_covered")}
            } else if status != .noValue && status != .attributeUnsupported && status != .notImplemented {
                fail("hit_test_unavailable_\(status.rawValue)")
            }
            guard app.isActive, foregroundNumber(pt)==number else {fail("target_inactive")}
            // WebKit needs normal pointer tracking before accepting a click.
            // Verify the exact receiving window again after hover effects.
            guard let motion=CGEvent(mouseEventSource:nil,mouseType:.mouseMoved,mouseCursorPosition:pt,mouseButton:.left) else {fail("cursor_failed")}
            motion.post(tap:.cghidEventTap)
            Thread.sleep(forTimeInterval:0.06)
            func checkPointer(){
                guard app.isActive,let active=value(axApp,kAXFocusedWindowAttribute),CFEqual(active,window),
                      sameBounds(bounds,geometry),foregroundNumber(pt)==number,
                      let cursor=CGEvent(source:nil)?.location,
                      abs(cursor.x-pt.x)<=1,abs(cursor.y-pt.y)<=1 else {fail("target_inactive")}
            }
            checkPointer()
            func send(_ event:CGEvent){
                event.setIntegerValueField(.mouseEventWindowUnderMousePointer,value:number)
                event.setIntegerValueField(.mouseEventWindowUnderMousePointerThatCanHandleThisEvent,value:number)
                event.post(tap:.cghidEventTap)
            }
            if action=="scroll" {
                guard let lines=step["lines"] as? Int32, let ev=CGEvent(scrollWheelEvent2Source:nil,units:.line,wheelCount:1,wheel1:-lines,wheel2:0,wheel3:0) else {fail("invalid_scroll")}
                ev.location=pt
                send(ev)
            } else {
                for n in 1...(action=="double_click" ? 2 : 1) {
                    if n>1 {Thread.sleep(forTimeInterval:0.055);checkPointer()}
                    for kind in [CGEventType.leftMouseDown,CGEventType.leftMouseUp] {
                        guard let ev=CGEvent(mouseEventSource:nil,mouseType:kind,mouseCursorPosition:pt,mouseButton:.left) else {fail("input_uncertain")}
                        ev.setIntegerValueField(.mouseEventClickState,value:Int64(n))
                        ev.setIntegerValueField(.mouseEventNumber,value:Int64(n))
                        send(ev)
                        if kind == .leftMouseDown {Thread.sleep(forTimeInterval:0.025)}
                    }
                }
            }
        } else {
            guard let obj=value(axApp,kAXFocusedUIElementAttribute),CFGetTypeID(obj)==AXUIElementGetTypeID() else {fail("missing_focus")}
            let focused=obj as! AXUIElement
            if string(focused,kAXSubroleAttribute)=="AXSecureTextField"{fail("protected")}
            if action=="type" {
                guard ["AXTextField","AXTextArea","AXComboBox"].contains(string(focused,kAXRoleAttribute)),
                  let content=step["text"] as? String,
                  AXUIElementSetAttributeValue(focused,kAXSelectedTextAttribute as CFString,content as CFString) == .success else {fail("text_field_required")}
            } else if action=="key" {
                let keys:[String:CGKeyCode]=["enter":36,"tab":48,"escape":53,"left":123,"right":124,"up":126,"down":125,"home":115,"end":119,"page_up":116,"page_down":121,"find":3,"location":37,"select_all":0]
                guard let name=step["key"] as? String,let key=keys[name] else {fail("invalid_action")}
                for down in [true,false] {
                    guard let ev=CGEvent(keyboardEventSource:nil,virtualKey:key,keyDown:down) else {fail("input_uncertain")}
                    if ["location","find","select_all"].contains(name) {ev.flags = .maskCommand}
                    ev.postToPid(pid)
                }
            } else {fail("unsupported")}
        }
        reply(NSNull())
    }
}
@main struct Access {
    @MainActor static func main() async {
        // Initialize the per-process WindowServer connection before the
        // first ScreenCaptureKit request. Do not steal the target's focus.
        let application = NSApplication.shared
        _ = application.setActivationPolicy(.prohibited)
        _ = NSScreen.screens
        _ = CGMainDisplayID()
        if CommandLine.arguments.dropFirst().first == "--check-permissions" {
            reply(["accessibility":AXIsProcessTrusted(),"screen":CGPreflightScreenCaptureAccess()])
            return
        }
        guard AXIsProcessTrusted() else {fail("accessibility_permission_required")}
        guard let line=readLine(),let request=(try? JSONSerialization.jsonObject(with:Data(line.utf8))) as? Object else {fail("invalid_request")}
        let op=request["op"] as? String
        if let name=op, ["windows","frame","geometry","dispatch"].contains(name) {
            guard let owner=request["owner"] as? Int32 else {fail("invalid_owner")}
            let options=ApplicationWindow.visible(owner)
            if name=="windows" {reply(options.map{$0.target});return}
            guard let target=request["target"] as? Object else {fail("invalid_target")}
            let matching=options.filter{ entry in
                ["id","app","title"].allSatisfy {key in
                    guard let left=entry.target[key] as? String,let right=target[key] as? String else {return false}
                    return left.utf8.elementsEqual(right.utf8)
                }
            }
            guard matching.count==1 else {fail("target_changed")}
            let selected=matching[0]
            guard selected.app.isActive || NSWorkspace.shared.frontmostApplication?.processIdentifier==owner else {fail("target_inactive")}
            if name=="frame" {
                await Editor(target:target,app:selected.app,window:selected.window,field:selected.window).capture()
            } else if name=="geometry" {reply(selected.geometry)}
            else {selected.dispatch(request)}
            return
        }
        let all=candidates()
        if op == "list" {reply(all.map{$0.target});return}
        guard let target=request["target"] as? Object, let id=target["id"] as? String,
              let owner=request["owner"] as? Int32 else {fail("invalid_target")}
        let matches=all.filter{$0.target["id"] as? String == id}
        guard matches.count==1 else {fail("target_unavailable")}
        let editor=matches[0]
        let current=editor.inspect(owner)
        if op == "read" {reply(current);return}
        if op == "capture" {await editor.capture();return}
        guard op=="act",let view=request["view"] as? Object, let action=request["action"] as? Object,
              sameView(view,current) else {fail("target_changed")}
        FileHandle.standardOutput.write(Data("ready\n".utf8))
        guard readLine()=="commit", sameView(view,editor.inspect(owner)) else {fail("cancelled")}
        editor.act(action,view)
    }
}
