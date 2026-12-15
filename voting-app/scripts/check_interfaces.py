"""Exercise real forms, CSRF and responsive layouts in headless Chromium."""
from pathlib import Path
import logging
import os
import sys
import tempfile
import threading

from playwright.sync_api import sync_playwright, expect
from werkzeug.serving import make_server

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
OUT = ROOT / "display_fit_output"
PREFIX = "/admin/election/1/"


def run(data):
    os.environ.update(FRCA_DATA_DIR=data, FRCA_DB_PATH=str(Path(data) / "ui.db"))
    import app as module
    from app import app, get_db, set_setting

    def update(sql):
        with app.app_context(), get_db() as db:
            db.execute(sql)

    with app.app_context():
        set_setting("setup_complete", "1")
        set_setting("vote_confirm_seconds", "45")
        token = module._get_or_create_steward_token()
    update("INSERT INTO members(last_name, first_name) VALUES ('De Jong','Thomas')")
    logging.getLogger("werkzeug").setLevel(logging.ERROR)
    OUT.mkdir(exist_ok=True)
    server = make_server("127.0.0.1", 0, app, threaded=True)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    errors = []

    def goto(page, path):
        result = page.goto(base + path)
        assert result.ok, (path, result.status)
        assert page.locator("html").get_attribute("data-layout")

    def check(page, name):
        page.wait_for_load_state("load")
        assert page.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--page').trim()")
        overlap = page.evaluate("document.documentElement.scrollWidth - innerWidth")
        page.screenshot(path=str(OUT / (layout + "_" + name + ".png")), full_page=True)
        assert overlap <= 1, (name, overlap, page.url)
        assert page.locator("html").get_attribute("data-layout") == layout
        if page.locator('html[data-surface=voter],html[data-surface=counter]').count():
            assert not page.locator("script").count()

    try:
        with sync_playwright() as pw:
            browser = pw.chromium.launch()
            admin = browser.new_page(viewport=dict(width=1280, height=820))
            admin.on("pageerror", lambda error: errors.append(str(error)))
            goto(admin, "/admin")
            admin.fill("#password", "admin")
            admin.click('button[type=submit]')
            goto(admin, "/admin/election/new")
            csrf = admin.locator('[name=csrf_token]').first.input_value()

            def post(path, **fields):
                response = admin.request.post(base + path, form=dict(csrf_token=csrf, **fields))
                assert response.ok, (path, response.status)

            post("/admin/election/new", name="Office Bearer Election", max_rounds="2")
            post(PREFIX + "setup", office_name="Elder", vacancies=1, max_selections=1,
                 candidate_names="Jacob de Vries\nSebastiaan van Nieuwenhuizen")
            post(PREFIX + "codes", count=8)
            post(PREFIX + "participants", participants=8)
            update("UPDATE elections SET paper_count_enabled=1")
            with app.app_context():
                codes = [r[0] for r in get_db().execute("SELECT plaintext FROM codes")]
            for layout in ("paper", "civic"):
                goto(admin, "/admin/appearance")
                for key in module.appearance.INTERFACES:
                    admin.select_option(f"[name={key}_skin]", layout)
                admin.click('[value=save]')
                check(admin, "appearance")
                goto(admin, "/admin")
                check(admin, "dashboard")
                for name in ("setup", "members", "network-check", "council-proposal"):
                    goto(admin, "/admin/" + name)
                    check(admin, name)
                steward = browser.new_page(viewport=dict(width=360, height=720))
                goto(steward, "/checkin/" + token)
                with steward.expect_response("**/toggle") as response:
                    steward.click(".member")
                assert response.value.ok
                steward.reload()
                assert steward.is_visible(".tick") == (layout == "paper")
                assert steward.is_visible(".check-in") == (layout == "civic")
                check(steward, "steward")
                steward.close()
                for width in (320, 430):
                    def shot(name):
                        check(voter, f"{name}_{width}")
                    voter = browser.new_page(java_script_enabled=False, viewport=dict(width=width, height=680))
                    voter.set_default_timeout(5000)
                    goto(voter, "/")
                    shot("waiting")
                    post(PREFIX + "voting")
                    goto(voter, "/")
                    shot("code")
                    voter.fill("#code", codes.pop())
                    voter.click("button")
                    voter.check("#cand_1")
                    shot("ballot")
                    voter.click("button")
                    shot("review")
                    voter.click("#change-btn")
                    expect(voter.locator("#cand_1")).to_be_checked()
                    voter.click("button")
                    voter.click("#confirm-btn")
                    expect(voter.locator("h1")).to_have_text("Vote recorded")
                    shot("receipt")
                    voter.get_by_text("Next voter").click()
                    expect(voter.locator("#code")).to_have_value("")
                    goto(voter, "/v/" + codes.pop())
                    voter.check("#cand_2")
                    voter.click("button")
                    voter.click("#confirm-btn")
                    voter.get_by_text("View results").click()
                    shot("turnout")
                    if width == 320:
                        for name in "details members sms offices settings codes attendance welcome voting count decide final minutes".split():
                            goto(admin, PREFIX + "step/" + name)
                            check(admin, "step_" + name)
                    post(PREFIX + "voting")
                    goto(voter, "/")
                    voter.get_by_text("Count Votes").click()
                    voter.locator('button[value="1"]').first.click()
                    voter.reload()
                    expect(voter.locator(".tally-row strong").first).to_have_text("1")
                    shot("counter")
                    goto(admin, PREFIX + "count/1")
                    admin.wait_for_selector(".count-table")
                    check(admin, "count_dashboard")
                    for name in ("voter-log", "paper-votes", "postal-votes", "step/minutes"):
                        goto(admin, PREFIX + name)
                        check(admin, name.replace("/", "_"))
                    voter.get_by_role("button", name="Finish counting").click()
                    voter.get_by_role("button", name="Finish counting").click()
                    expect(voter.locator("h1")).to_contain_text("Thanks")
                    update("UPDATE elections SET display_phase=4, show_results=1")
                    goto(voter, "/")
                    shot("results")
                    update("UPDATE elections SET show_results=0")
                    goto(voter, "/")
                    shot("final_phone")
                    voter.close()
                    update("UPDATE elections SET display_phase=1")
                    print("OK", layout, width)
            browser.close()
            assert not errors, errors
    finally:
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as data:
        run(data)
