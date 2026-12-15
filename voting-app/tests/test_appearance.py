"""Check what actually reaches the phone, the printer and the tally archive."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
from html.parser import HTMLParser
import io
import json
import re
import zipfile

import pytest
import pymupdf

from tests.test_vote_review import client, voting_client
from app import app, get_db, get_setting
import appearance

PREFIX = "/admin/election/1/"


class PhoneHTML(HTMLParser):
    def handle_starttag(self, tag, attrs):
        assert tag != "script"
        for key, value in attrs:
            assert not key.startswith("on") and key != "srcdoc"
            assert not re.match(r"\s*javascript:", value or "", re.I)


def phone(response, layout, surface="voter"):
    assert response.status_code == 200
    assert "no-store" in response.headers["Cache-Control"]
    assert "script-src 'none'" in response.headers["Content-Security-Policy"]
    html = response.get_data(as_text=True)
    PhoneHTML().feed(html)
    assert f'data-surface="{surface}" data-layout="{layout}"' in html
    return html


def update(sql):
    with app.app_context(), get_db() as db:
        db.execute(sql)


def stored():
    with app.app_context():
        return appearance.load(get_setting("interface_skins"))


def test_settings(client):
    defaults = appearance.defaults()
    assert {k for k, v in defaults.items() if v["skin"] == "paper"} == {"print", "projector", "voter"}
    assert appearance.load('{') == defaults
    assert appearance.load('{"admin":null}') == defaults
    assert not appearance.readable("#fff; background:url(x)")
    assert client.post("/admin/appearance", data={"action": "reset"}).status_code == 302
    client.post("/admin/login", data={"password": "admin"})
    changed = {"desktop_skin": "paper", "admin_skin": "custom", "admin_layout": "paper",
               "admin_color": "#135723", "projector_skin": "civic"}
    response = client.post("/admin/appearance", data=changed, follow_redirects=True)
    assert b"--action: #135723" in response.data
    assert b'data-layout="civic"' in client.get("/display").data
    assert b"--action: #135723" in client.get("/admin/council-proposal").data
    saved = stored()
    assert saved["desktop"]["skin"] == "paper"
    for key in ("steward", "counter", "voter", "print"):
        assert saved[key] == defaults[key]
    for field, value in (("color", "#fafafa"), ("layout", "other"), ("skin", "invalid")):
        fields = {"voter_skin": "custom", "voter_color": "#123456", "counter_" + field: value}
        response = client.post("/admin/appearance", data=fields)
        assert response.status_code == 200 and b'#123456' in response.data
        assert b'flash-error' in response.data
        assert stored() == saved
    client.post("/admin/appearance", data={"action": "reset"})
    assert stored() == defaults


@pytest.mark.parametrize("skin", ["paper", "civic", "custom"])
def test_all_phone_pages(voting_client, skin):
    c = voting_client
    layout = "civic" if skin == "custom" else skin
    c.post("/admin/appearance", data={
        f"{k}_{f}": v for k in appearance.INTERFACES
        for f, v in (("skin", skin), ("layout", layout), ("color", "#263752"))
    })
    assert b'data-surface="admin"' in c.get("/admin/setup").data
    assert f'data-layout="{layout}"'.encode() in c.get("/display").data
    phone(c.get("/reach-test"), layout)
    assert c.get("/confirmation").status_code == 302
    update("UPDATE elections SET voting_open=0, display_phase=1")
    assert "connected" in phone(c.get("/"), layout)
    update("UPDATE elections SET display_phase=2")
    assert "Opening in progress" in phone(c.get("/"), layout)
    update("UPDATE elections SET voting_open=1, display_phase=3")
    entry = phone(c.get("/"), layout)
    assert 'http-equiv="refresh"' not in entry
    if skin == "custom":
        assert "--action: #263752" in entry
    ballot = phone(c.get("/v/RVWTST", follow_redirects=True), layout)
    assert 'http-equiv="refresh"' not in ballot
    review = phone(c.post("/submit", data={"office_1": 1}), layout)
    deadline = re.search(r"automatically at <strong>(.*?)</strong>", review)[1]
    early = phone(c.get("/review-status"), layout)
    assert "Candidate A" in early and "Change selection" in early and deadline in early
    changed = phone(c.post("/submit", data={"change": 1, "office_1": 1}), layout)
    assert "checked" in changed
    assert "entire ballot is blank" in phone(c.post("/submit"), layout)
    phone(c.post("/submit", data={"change": 1}), layout)
    phone(c.post("/submit", data={"office_1": 2}), layout)
    update("UPDATE provisional_ballots SET cast_deadline=datetime('now','localtime','-1 second')")
    receipt = phone(c.get("/review-status", follow_redirects=True), layout)
    assert "Vote recorded" in receipt and "Candidate B" not in receipt
    assert "Voting is open" in phone(c.get("/"), layout)
    c.post(PREFIX + "voting")
    update("UPDATE elections SET paper_count_enabled=1")
    assert "Count Votes" in phone(c.get("/"), layout)
    public = app.test_client().get("/api/display-data").get_json()
    assert set(public["results"][0]["candidates"][0]) == {"name"}
    helper = c.post("/count/join", follow_redirects=True)
    phone(helper, layout, "counter")
    path = helper.request.path
    record = path + "/record"
    tap = {"candidate_id": 1, "delta": 1}
    assert app.test_client().post(record, data=tap).status_code == 403
    assert c.post(record, data=tap).status_code == 303
    for _ in range(2):
        assert "<strong>1</strong>" in phone(c.get(path), layout, "counter")
    assert "Keep counting" in phone(c.post(record, data={"finish": 1}), layout, "counter")
    done = c.post(record, data={"finish": 1, "confirm": 1}, follow_redirects=True)
    assert "Thanks for helping" in phone(done, layout, "counter")
    assert c.post(record, data=tap).status_code == 403
    update("UPDATE elections SET display_phase=4, show_results=1")
    assert "Candidate B" in phone(c.get("/"), layout)
    update("UPDATE elections SET show_results=0")
    assert "Final Results" in phone(c.get("/"), layout)
    phone(c.get("/next-voter", follow_redirects=True), layout)
    assert c.get("/confirmation").status_code == 302
    with c.session_transaction() as session:
        assert not {"used_code", "code_hash", "election_id", "voted_round", "provisional_pending"} & session.keys()


def test_archive(voting_client):
    c = voting_client
    path = PREFIX + "tally.json"
    assert c.get(path).status_code == 409
    c.post("/submit", data={"confirmed": 1, "office_1": 3})
    c.post(PREFIX + "voting")
    assert app.test_client().get(path).status_code == 302
    export = c.get(path)
    assert export.status_code == 200
    checksum = hashlib.sha256(export.data).hexdigest()
    assert checksum.encode() in c.get(PREFIX + "step/minutes").data
    assert b"RVWTST" not in export.data and b"code" not in export.data
    rd = json.loads(export.data)["rounds"][0]
    assert rd["digital_ballot_count"] == 1
    assert sum(v["total"] for v in rd["offices"][0]["candidates"]) == 1
    assert c.get(path + "?checksum=" + checksum).data == export.data
    update("UPDATE candidates SET name='Changed' WHERE id=1")
    assert c.get(path + "?checksum=" + checksum).status_code == 409


@pytest.mark.parametrize("layout,font,office_font", [
    ("paper", "Times-Roman", "Georgia"), ("civic", "Helvetica-Bold", "Calibri")
])
def test_custom_exports(voting_client, layout, font, office_font):
    c = voting_client
    c.post("/admin/appearance", data={
        "print_skin": "custom", "print_layout": layout, "print_color": "#193546"})
    with pymupdf.open(stream=c.get(PREFIX + "results-pdf").data, filetype="pdf") as doc:
        spans = [span for block in doc[0].get_text("dict")["blocks"] for line in block.get("lines", [])
                 for span in line["spans"]]
        assert any(span["font"] == font and span["color"] == 0x193546 for span in spans)
    with zipfile.ZipFile(io.BytesIO(c.get(PREFIX + "minutes-docx").data)) as doc:
        contents = doc.read("word/document.xml")
        assert b'193546' in contents and office_font.encode() in contents
    # The Flask client retains the last request context on this thread.
    assert appearance.print_skin()["color"] == "#193546"
    with ThreadPoolExecutor(1) as pool:
        assert pool.submit(appearance.print_skin).result()["color"] == "#142941"


def test_old_tab_cannot_vote_for_next_voter(voting_client):
    c = voting_client
    with c.session_transaction() as session:
        key = session["ballot_key"]
    c.get("/next-voter")
    with app.app_context():
        next_code = get_db().execute("SELECT plaintext FROM codes WHERE plaintext IS NOT NULL LIMIT 1").fetchone()[0]
    c.post("/vote", data={"code": next_code})
    c.post("/submit", data={"office_1": 1, "confirmed": 1, "ballot_key": key})
    with app.app_context():
        assert get_db().execute("SELECT count(*) FROM codes WHERE used=1").fetchone()[0] == 0


def test_form_csrf_and_legacy_tap(voting_client, monkeypatch):
    c = voting_client
    c.post("/submit", data={"confirmed": 1, "office_1": 1})
    c.post(PREFIX + "voting")
    update("UPDATE elections SET paper_count_enabled=1")
    helper = c.post("/count/join", follow_redirects=True)
    monkeypatch.setitem(app.config, "WTF_CSRF_ENABLED", True)
    tap = {"candidate_id": 1, "delta": 1}
    for url in ("/admin/appearance", "/vote", "/submit", "/count/join", helper.request.path + "/record"):
        assert c.post(url, data=tap).status_code == 400
    assert c.post(helper.request.path + "/tap", json=tap).get_json()["count"] == 1
