"""Per-interface skins. Only validated colours and enumerated layouts reach the UI."""
import json
import re

from flask import has_request_context, g, request

INTERFACES = {
    "desktop": ("Desktop launcher", "civic"),
    "admin": ("Administration", "civic"),
    "steward": ("Attendance check-in", "civic"),
    "counter": ("Paper counting dashboard and phones", "civic"),
    "voter": ("Voter phones", "paper"),
    "projector": ("Projector", "paper"),
    "print": ("Printed materials and minutes", "paper"),
}
SKINS = {"paper": "Modern ballot paper", "civic": "Contemporary civic"}
PRIMARY = {"paper": "#142941", "civic": "#1949c5"}


def surface():
    if request.endpoint == "display":
        return "projector"
    if request.path.startswith("/admin"):
        return "admin"
    if request.path.startswith("/checkin/"):
        return "steward"
    if request.path.startswith("/count/"):
        return "counter"
    return "voter"


def defaults():
    return {key: {"skin": layout, "layout": layout, "color": PRIMARY[layout]}
            for key, (_, layout) in INTERFACES.items()}


def readable(color):
    # Dark enough for white button labels and for links on warm paper.
    if not isinstance(color, str) or not re.fullmatch(r"#[0-9a-fA-F]{6}", color):
        return False
    rgb = [v / 255 for v in bytes.fromhex(color[1:])]
    linear = [v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055)**2.4 for v in rgb]
    return sum(w * v for w, v in zip((0.2126, 0.7152, 0.0722), linear)) <= .17


def validate(settings):
    for key, (name, _) in INTERFACES.items():
        row = settings[key]
        if row["skin"] not in (*SKINS, "custom") or row["layout"] not in SKINS:
            raise ValueError(f"{name} needs a valid skin and layout.")
        if not readable(row["color"]):
            raise ValueError(f"{name} needs a darker colour for readable text.")
    return settings


def load(raw):
    try:
        return validate(json.loads(raw))
    except (KeyError, TypeError, ValueError):
        return defaults()


def from_form(form, previous):
    if form.get("action") == "reset":
        return defaults()
    return {key: {field: form.get(f"{key}_{field}", previous[key][field])
                           for field in ("skin", "layout", "color")}
                     for key in INTERFACES}


def resolve(settings, key):
    row = settings[key]
    custom = row["skin"] == "custom"
    layout = row["layout"] if custom else row["skin"]
    return {"layout": layout, "color": row["color"] if custom else PRIMARY[layout],
            "highlight": "#e8c96a" if not custom and layout == "paper" else "#ffffff"}


def print_skin():
    # CLI report tools don't have a request. Never change process-wide colours
    # while multiple admins are generating reports.
    if has_request_context() and "print_skin" in g:
        return g.print_skin
    return resolve(defaults(), "print")
