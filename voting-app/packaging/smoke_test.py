"""Exercise the installed server and bundle on an isolated loopback port."""
from pathlib import Path
import os
import re
import sqlite3
import subprocess
import sys
import tempfile
import time

import requests


def csrf(response):
    response.raise_for_status()
    match = re.search(r'name="csrf_token" value="([^"]+)"', response.text)
    assert match, f"no CSRF token on {response.url}"
    return match.group(1)


def election(base, data):
    admin, voter = requests.Session(), requests.Session()
    admin.trust_env = voter.trust_env = False

    def post(session, path, token, **fields):
        response = session.post(base + path, timeout=20, data=dict(fields, csrf_token=token))
        response.raise_for_status()
        return response

    assert voter.get(base + "/", timeout=10).status_code == 200
    assert voter.get(base + "/static/css/style.css", timeout=10).status_code == 200
    login = admin.get(base + "/admin", timeout=10)
    post(admin, "/admin/login", csrf(login), password="admin")
    assert voter.get(base + "/static/css/appearance.css", timeout=10).status_code == 200
    token = csrf(admin.get(base + "/admin/election/new", timeout=10))
    post(admin, "/admin/appearance", token, action="save", voter_skin="custom",
         voter_layout="civic", voter_color="#254230", desktop_skin="paper")
    post(admin, "/admin/election/new", token, name="Smoke", max_rounds="2")
    prefix = "/admin/election/1/"
    post(admin, prefix + "setup", token, office_name="Elder", vacancies="1",
         max_selections="1", candidate_names="Candidate A\nCandidate B")
    post(admin, prefix + "codes", token, count="5")
    post(admin, prefix + "participants", token, participants="5")
    post(admin, prefix + "voting", token)
    assert (data / ".secret_key").is_file()
    db = sqlite3.connect(data / "frca_election.db")
    try:
        code, second = [r[0] for r in db.execute("SELECT plaintext FROM codes LIMIT 2")]
        ballot = voter.get(base + "/v/" + code, timeout=10)
        assert 'data-layout="civic"' in ballot.text and "#254230" in ballot.text
        assert "<script" not in ballot.text and "script-src 'none'" in ballot.headers["Content-Security-Policy"]
        review = post(voter, "/submit", csrf(ballot), office_1="1")
        assert "Check your selection" in review.text
        done = post(voter, "/submit", csrf(review), office_1="1", confirmed="1")
        assert done.url.endswith("/confirmation")
        assert "Vote recorded" in done.text
        voter.get(base + "/next-voter", timeout=10).raise_for_status()
        second_ballot = voter.get(base + "/v/" + second, timeout=10)
        pending = post(voter, "/submit", csrf(second_ballot), office_1="2")
        assert "Check your selection" in pending.text
        # Simulate the phone sleeping. No HTTP requests until the server
        # has committed this ballot on its own, at the real deadline.
        timeout = time.monotonic() + 20
        while db.execute("SELECT COUNT(*) FROM votes").fetchone()[0] != 2:
            assert time.monotonic() < timeout, "unattended ballot was not recorded"
            time.sleep(.25)
        receipt = voter.get(base + "/review-status", timeout=10)
        assert "Vote recorded" in receipt.text and "<script" not in receipt.text
        post(admin, prefix + "voting", token)
        assert db.execute("SELECT candidate_id FROM votes ORDER BY candidate_id").fetchall() == [(1,), (2,)]
        assert db.execute("SELECT count(*) FROM provisional_ballots").fetchone() == (0,)
    finally:
        db.close()

    assert voter.get(base + "/display", timeout=10).status_code == 200
    for path, signature in (("counter-sheet-pdf", b"%PDF-"), ("results-pdf", b"%PDF-"),
                            ("minutes-docx", b"PK")):
        response = admin.get(base + prefix + path, timeout=20)
        assert response.content.startswith(signature), f"failed export {path}"
    proposal = admin.get(base + "/admin/council-proposal", timeout=10)
    assert proposal.status_code == 200 and "<h1" in proposal.text


def run(exe, gui=False):
    with tempfile.TemporaryDirectory(prefix="frca smoke ") as root:
        data = Path(root) / "data dir"
        marker = data / "ready"
        command = [str(Path(exe).resolve()), "--smoke-test"]
        if not gui:
            command.append("--headless")
        env = dict(os.environ, FRCA_DATA_DIR=str(data))
        with subprocess.Popen(command, cwd=root, env=env) as proc:
            try:
                deadline = time.monotonic() + 60
                while not marker.exists() or not marker.stat().st_size:
                    assert proc.poll() is None, f"early exit {proc.returncode}"
                    assert time.monotonic() < deadline, "server startup timed out"
                    time.sleep(0.2)
                election(f"http://127.0.0.1:{int(marker.read_text())}", data)
                marker.unlink()
                assert proc.wait(timeout=20) == 0
            finally:
                if proc.poll() is None:
                    proc.kill()
    print("PASS")


if __name__ == "__main__":
    run(sys.argv[1], "--gui" in sys.argv)
