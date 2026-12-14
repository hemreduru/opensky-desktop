"""AT-SPI adapter for a user-selected text document. Never synthesize global input."""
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


def capture(win, target):
    # X11 can capture the specific XID. Never fall back to the entire display.
    if os.environ.get("XDG_SESSION_TYPE") == "wayland":
        fail("wayland_capture_unavailable")
    gi.require_version("Gdk", "3.0")
    gi.require_version("GdkX11", "3.0")
    from gi.repository import Gdk, GdkX11
    screen = Gdk.Screen.get_default()
    pid = int(target["id"].split(":")[0])
    def matches(w):
        p = w.property_get(Gdk.Atom.intern("_NET_WM_PID", False), None, 0, 4, False)
        n = w.property_get(Gdk.Atom.intern("_NET_WM_NAME", False), None, 0, 4096, False)
        return p and n and p[2][0] == pid and bytes(n[2]).decode("utf-8") == win.get_name()
    choices = [w for w in screen.get_window_stack() if matches(w)]
    if len(choices) != 1:
        fail("ambiguous_capture")
    w = choices[0]
    if w.get_width() * w.get_height() > 16000000:
        fail("window_too_large")
    pix = Gdk.pixbuf_get_from_window(w, 0, 0, w.get_width(), w.get_height())
    ok, raw = pix.save_to_bufferv("png", [], [])
    if not ok:
        fail("capture_failed")
    reply(base64.b64encode(raw).decode("ascii"))


def main():
    Atspi.init()
    req = json.loads(sys.stdin.readline())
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
except Exception:
    fail("atspi_unavailable")
