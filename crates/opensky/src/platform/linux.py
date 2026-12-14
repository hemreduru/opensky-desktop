"""AT-SPI for selected editors, with separately approved X11 window gestures."""
import base64
import json
import os
import sys


def reply(data):
    print(json.dumps(data, ensure_ascii=False), flush=True)


def fail(reason):
    reply({"error": reason})
    raise SystemExit(1)


try:
    import gi
    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi, GLib
except (ImportError, ValueError):
    fail("install_python3_gi_and_gir1.2_atspi_2.0")


def children(node):
    for i in range(min(node.get_child_count(), 128)):
        child = node.get_child_at_index(i)
        if child:
            yield child


def state(node, flag):
    return node.get_state_set().contains(flag)


def editors(node, path="", depth=0):
    if depth > 16:
        return
    if node.get_role() == Atspi.Role.PASSWORD_TEXT:
        return
    if node.get_role() in (Atspi.Role.TEXT, Atspi.Role.DOCUMENT_TEXT, Atspi.Role.PARAGRAPH):
        if all(state(node, flag) for flag in (
                Atspi.StateType.SHOWING, Atspi.StateType.MULTI_LINE,
                Atspi.StateType.EDITABLE, Atspi.StateType.ENABLED)):
            yield node, path
        return
    for i, sub in enumerate(children(node)):
        yield from editors(sub, path + "/" + str(i), depth + 1)


def windows():
    for app in children(Atspi.get_desktop(0)):
        try:
            pid = app.get_process_id()
            binary = os.path.basename(os.readlink(f"/proc/{pid}/exe"))
            if binary not in ("gedit", "mousepad", "pluma", "xed", "gnome-text-editor", "leafpad"):
                continue
            with open(f"/proc/{pid}/stat", encoding="utf-8") as stat:
                birth = stat.read().rsplit(")", 1)[1].split()[19]
            for i, win in enumerate(children(app)):
                if win.get_role() != Atspi.Role.FRAME or not state(win, Atspi.StateType.SHOWING):
                    continue
                fields = list(editors(win))
                if len(fields) == 1:
                    field, path = fields[0]
                    target = dict(id=f"{pid}:{birth}:{i}:{win.get_id()}:{path}",
                                  title=win.get_name(), app=binary)
                    yield target, win, field
        except (OSError, RuntimeError, GLib.Error):
            continue


def panel_is_active(owner):
    for app in children(Atspi.get_desktop(0)):
        if app.get_process_id() == owner:
            return any(state(w, Atspi.StateType.ACTIVE) for w in children(app))
    return False


def inspect(req, win, field):
    if not (state(win, Atspi.StateType.ACTIVE) or panel_is_active(req["owner"])):
        fail("target_inactive")
    if not state(field, Atspi.StateType.SHOWING) or not state(field, Atspi.StateType.EDITABLE):
        fail("target_changed")
    if field.get_character_count() > 65536:
        fail("document_too_large")
    r = field.get_extents(Atspi.CoordType.SCREEN)
    if min(r.x, r.y) < -100000:
        fail("screen_coordinates_unavailable")
    return dict(element=req["target"]["id"], active=True, editable=True,
                bounds=dict(x=r.x, y=r.y, width=r.width, height=r.height),
                text=Atspi.Text.get_text(field, 0, -1))


def xdisplay():
    if os.environ.get("XDG_SESSION_TYPE") == "wayland":
        fail("wayland_capture_unavailable")
    try:
        from Xlib import display
        return display.Display()
    except Exception:
        fail("x11_unavailable")


def prop(d, w, name):
    p = w.get_full_property(d.intern_atom(name), 0)
    return p.value if p else ()


def xwindows(d, owner):
    from Xlib import X, error
    root = d.screen().root
    for xid in reversed(prop(d, root, "_NET_CLIENT_LIST_STACKING")):
        try:
            w = d.create_resource_object("window", xid)
            if w.get_attributes().map_state != X.IsViewable:
                continue
            ids = prop(d, w, "_NET_WM_PID")
            if not ids or ids[0] == owner:
                continue
            pid = ids[0]
            title = bytes(prop(d, w, "_NET_WM_NAME")).decode("utf-8", "replace") or w.get_wm_name()
            if not title or os.stat(f"/proc/{pid}").st_uid != os.getuid():
                continue
            with open(f"/proc/{pid}/stat", encoding="utf-8") as stat:
                birth = stat.read().rsplit(")", 1)[1].split()[19]
            app = os.path.basename(os.readlink(f"/proc/{pid}/exe"))
            if app in ("opensky-desktop", "polkit-gnome-authentication-agent-1"):
                continue
            geo = w.get_geometry()
            pt = root.translate_coords(w, 0, 0)
            bounds = dict(x=pt.x, y=pt.y, width=geo.width, height=geo.height)
            yield dict(id=f"{pid}:{birth}:{xid}", title=title, app=app), w, bounds
        except (OSError, error.XError):
            continue


def frame(w, bounds):
    import io
    import time
    from PIL import Image
    from Xlib import X
    from Xlib.ext import composite
    width, height = bounds["width"], bounds["height"]
    if width*height > 16000000:
        fail("window_too_large")
    # Read a window-specific backing pixmap, never a cropped root image.
    w.composite_redirect_window(composite.RedirectAutomatic)
    w.display.sync() if hasattr(w.display, "sync") else w.get_geometry()
    time.sleep(0.06)
    pixmap = w.composite_name_window_pixmap()
    try:
        data = pixmap.get_image(0, 0, width, height, X.ZPixmap, 0xffffffff)
        if data.depth not in (24, 32) or len(data.data) != width*height*4:
            fail("unsupported_visual")
        rgb = Image.frombytes("RGB", (width, height), data.data, "raw", "BGRX")
        buf = io.BytesIO()
        rgb.save(buf, "PNG", compress_level=1)
        reply(base64.b64encode(buf.getvalue()).decode("ascii"))
    finally:
        pixmap.free()
        w.composite_unredirect_window(composite.RedirectAutomatic)


def capture(win, target):
    d = xdisplay()
    d.composite_query_version()
    candidates = [(w,b) for t,w,b in xwindows(d,0) if t["id"].split(":")[:2] == target["id"].split(":")[:2]
                  and t["title"] == win.get_name()]
    if len(candidates) != 1:
        fail("ambiguous_capture")
    frame(*candidates[0])


def focus_field(pid):
    def descend(node, depth, budget):
        if depth > 14 or budget[0] <= 0:
            return
        budget[0] -= 1
        if state(node, Atspi.StateType.FOCUSED):
            if node.get_role() == Atspi.Role.PASSWORD_TEXT:
                fail("protected")
            if state(node, Atspi.StateType.EDITABLE):
                yield node
        for sub in children(node):
            yield from descend(sub, depth+1, budget)
    for app in children(Atspi.get_desktop(0)):
        if app.get_process_id() == pid:
            yield from descend(app,0,[1000])


def visual(req):
    from Xlib import X, XK, protocol
    from Xlib.ext import xtest
    import time
    d = xdisplay()
    root = d.screen().root
    owner = req["owner"]
    if req["op"] == "windows":
        reply([t for t,w,b in xwindows(d,owner)])
        return
    matches = [(w,b) for t,w,b in xwindows(d,owner) if t == req["target"]]
    if len(matches) != 1:
        fail("target_changed")
    w, b = matches[0]
    def active():
        ids = prop(d,root,"_NET_ACTIVE_WINDOW")
        if not ids or not ids[0]:
            fail("target_inactive")
        return d.create_resource_object("window", ids[0])
    front = active()
    if front.id != w.id and list(prop(d, front, "_NET_WM_PID")) != [owner]:
        fail("target_inactive")
    if req["op"] == "geometry":
        reply(b)
        return
    if req["op"] == "frame":
        d.composite_query_version()
        frame(w,b)
        return
    if req["op"] != "dispatch" or req["bounds"] != b:
        fail("target_changed")
    step = req["step"]
    print("ready", flush=True)
    if sys.stdin.readline().strip() != "commit":
        fail("cancelled")
    if active().id != w.id:
        root.send_event(protocol.event.ClientMessage(window=w, client_type=d.intern_atom("_NET_ACTIVE_WINDOW"),
                        data=(32,[2,X.CurrentTime,0,0,0])), event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
        d.flush()
        time.sleep(0.12)
    if active().id != w.id or not any(t==req["target"] and r==b for t,_,r in xwindows(d,owner)):
        fail("target_inactive")
    print("dispatch", flush=True)
    if sys.stdin.readline().strip() != "commit" or active().id != w.id:
        fail("cancelled")
    if step["action"] in ("click","double_click","scroll"):
        xtest.fake_input(d,X.MotionNotify,x=req["x"],y=req["y"])
        d.sync()
        pointer = root.query_pointer()
        top = w
        for _ in range(10):
            parent = top.query_tree().parent
            if parent.id == root.id:
                break
            top = parent
        if pointer.child != top or pointer.root_x!=req["x"] or pointer.root_y!=req["y"] or active().id!=w.id:
            fail("point_covered")
        button = 1
        n = 2 if step["action"]=="double_click" else 1
        if step["action"]=="scroll":
            button = 4 if step["lines"] < 0 else 5
            n = abs(step["lines"])
        for index in range(n):
            # Some toolkits discard consecutive press events with identical
            # X server timestamps. Give the first click its own event cycle.
            if index and step["action"] == "double_click":
                d.sync()
                time.sleep(0.065)
                pointer = root.query_pointer()
                if active().id != w.id or pointer.child != top or pointer.root_x != req["x"] or pointer.root_y != req["y"]:
                    fail("target_inactive")
            xtest.fake_input(d,X.ButtonPress,button)
            xtest.fake_input(d,X.ButtonRelease,button)
    elif step["action"] == "type":
        fields = list(focus_field(int(req["target"]["id"].split(":")[0])))
        if len(fields)!=1 or active().id!=w.id:
            fail("text_field_required")
        data = step["text"]
        if not fields[0].insert_text(fields[0].get_caret_offset(),data,len(data.encode("utf-8"))):
            fail("editor_rejected")
    elif step["action"] == "key":
        keys = {"enter":"Return","tab":"Tab","escape":"Escape","left":"Left","right":"Right","up":"Up",
                "down":"Down","home":"Home","end":"End","page_up":"Prior","page_down":"Next",
                "location":"Control_L l","find":"Control_L f","select_all":"Control_L a"}
        codes = [d.keysym_to_keycode(XK.string_to_keysym(k)) for k in keys[step["key"]].split()]
        if not all(codes) or active().id!=w.id:
            fail("invalid_action")
        for code in codes:
            xtest.fake_input(d,X.KeyPress,code)
        for code in reversed(codes):
            xtest.fake_input(d,X.KeyRelease,code)
    else:
        fail("unsupported")
    d.sync()
    reply(None)


def main():
    Atspi.init()
    req = json.loads(sys.stdin.readline())
    if req["op"] in ("windows","geometry","frame","dispatch"):
        visual(req)
        return
    if req["op"] == "list":
        reply([item[0] for item in windows()])
        return
    selected = [w for w in windows() if w[0]["id"] == req["target"]["id"]]
    if len(selected) != 1:
        fail("target_unavailable")
    target, win, field = selected[0]
    current = inspect(req, win, field)
    if req["op"] == "read":
        reply(current)
        return
    if req["op"] == "capture":
        capture(win, target)
        return
    if req["op"] != "act" or req["view"] != current:
        fail("target_changed")
    action = req["action"]
    print("ready", flush=True)
    if sys.stdin.readline().strip() != "commit" or current != inspect(req, win, field):
        fail("cancelled")
    if action["tool"] == "type_text":
        text = action["text"]
        ok = field.insert_text(field.get_character_count(), text, len(text.encode("utf-8")))
    elif action["tool"] == "invoke":
        ok = field.grab_focus()
    elif action["tool"] == "scroll":
        position = field.get_caret_offset()
        data = current["text"]
        for _ in range(abs(action["lines"])):
            if action["lines"] > 0:
                pos = data.find("\n", position)
                position = len(data) if pos < 0 else pos + 1
            else:
                position = data.rfind("\n", 0, max(position - 1, 0)) + 1
        ok = field.scroll_substring_to(position, min(len(data), position+1), Atspi.ScrollType.ANYWHERE)
    else:
        fail("unsupported")
    if not ok:
        fail("editor_rejected")
    reply(None)


try:
    main()
except Exception as exc:
    import traceback
    fail("atspi_unavailable_"+type(exc).__name__+"_"+str(traceback.extract_tb(exc.__traceback__)[-1].lineno))
