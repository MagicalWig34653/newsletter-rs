#!/usr/bin/env python3
"""Update probe published release -> this working tree (release 1.0.0) and back again (card 43D0909A).

A Compose or Swarm installation of a published image (0.28.0, or the one named with `--from=vX.Y.Z`) gets test data through the administration API and the
public pages, is updated to the given image, rolled back with `deploy/<way>/update.sh --rollback` and updated again.
Own project `newsletter-rs-update028` (Swarm: a throwaway Swarm in the container `newsletter-rs-update028-swarm`),
Mailpit only, `example.test` only.

    docker build -t newsletter-rs-update:neu . && python3 -I scripts/update-probe-1.0.py [--swarm] [--from=vX.Y.Z] [NEW-IMAGE]
"""

import base64
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SWARM = "--swarm" in sys.argv
NEW_IMAGE = next((a for a in sys.argv[1:] if not a.startswith("-")), "newsletter-rs-update:neu")
OLD_REF = next((a.split("=", 1)[1] for a in sys.argv[1:] if a.startswith("--from=")), "v0.28.0")
OLD = OLD_REF.removeprefix("v")
REPO = "ghcr.io/magicalwig34653/newsletter-rs"
NEW_TAG = "sha-0000neu"  # local name only, never pushed
PROJECT = "newsletter-rs-update028"
DB_PASSWORD = "nur-update-probe"
APP = "http://127.0.0.1:38961"
MAILPIT = "http://127.0.0.1:38962"
PUBLIC = "http://newsletter.example.test"
SMTP_HOST = "mailpit"  # Swarm: the node address
DB_CONTAINER = f"{PROJECT}-db-1"
SWARM_NAME = f"{PROJECT}-swarm"
SESSION, CSRF = "probe-sitzung", "0123456789012345678901234567890123456789012"


def log(text):
    print(f"[{time.strftime('%H:%M:%S')}] {text}", flush=True)


def check(condition, text):
    if not condition:
        raise AssertionError(text)
    log(f"  ok: {text}")


def run(*cmd, **kw):
    r = subprocess.run(cmd, capture_output=True, text=True, **kw)
    if r.returncode:
        raise RuntimeError(f"{' '.join(map(str, cmd))}\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
    return r.stdout.strip()


def http(method, url, body=None, headers=None):
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(url, data=data, method=method, headers=headers or {})
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def admin(path, body=None):
    headers = {"cookie": f"nl_admin={SESSION}; nl_verwaltung={SESSION}"}
    if body is not None:
        headers |= {"content-type": "application/json", "origin": PUBLIC, "x-csrf-token": CSRF,
                    "x-mail-bestaetigt": "ja", "x-mail-confirmed": "yes"}
    status, raw = http("GET" if body is None else "POST", f"{APP}/admin/api/{path}", body, headers)
    if status >= 300:
        raise RuntimeError(f"{path}: {status} {raw[:400]}")
    return json.loads(raw) if raw else {}


def public(path, body=None):
    headers = {} if body is None else {"content-type": "application/json", "origin": PUBLIC}
    status, raw = http("GET" if body is None else "POST", f"{APP}{path}", body, headers)
    return status, raw


def mails(to, subject=""):
    query = f'to:"{to}"' + (f' subject:"{subject}"' if subject else "")
    _, raw = http("GET", f"{MAILPIT}/api/v1/search?" + urllib.parse.urlencode({"query": query}))
    return json.loads(raw)["messages"]


def wait_for(text, probe, seconds=90):
    for _ in range(seconds * 2):
        value = probe()
        if value:
            return value
        time.sleep(0.5)
    raise AssertionError(f"timed out: {text}")


def message(to, subject):
    found = wait_for(f"mail '{subject}' to {to}", lambda: mails(to, subject))
    _, raw = http("GET", f"{MAILPIT}/api/v1/message/{found[0]['ID']}")
    return json.loads(raw)


def png(width, height, rgb):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    rows = b"".join(b"\x00" + bytes(rgb) * width for _ in range(height))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


class Install:
    def __init__(self, folder):
        self.dir = Path(folder) / "srv" / "newsletter"

    def checkout(self, ref):
        shutil.rmtree(self.dir / "deploy", ignore_errors=True)
        shutil.rmtree(self.dir / "scripts", ignore_errors=True)
        self.dir.mkdir(parents=True, exist_ok=True)
        if ref is None:  # this working tree
            shutil.copytree(ROOT / "deploy", self.dir / "deploy")
            shutil.copy(ROOT / ".env.example", self.dir)
            (self.dir / "scripts").mkdir(exist_ok=True)
            for helper in (ROOT / "scripts").glob("*.sh"):
                shutil.copy(helper, self.dir / "scripts")
        else:
            archive = subprocess.run(["git", "-C", ROOT, "archive", ref, ".env.example", "deploy", "scripts"],
                                     check=True, capture_output=True).stdout
            subprocess.run(["tar", "-x", "-C", self.dir], input=archive, check=True)

    def env(self, **values):
        path = self.dir / ".env"
        lines = path.read_text().splitlines() if path.exists() else []
        for key, value in values.items():
            lines = [x for x in lines if not x.startswith(f"{key}=")] + [f"{key}={value}"]
        path.write_text("\n".join(lines) + "\n")
        path.chmod(0o600)

    def compose(self, *args):
        return run("docker", "compose", "-p", PROJECT, "--env-file", ".env", "-f", "deploy/compose/compose.yaml",
                   *args, cwd=self.dir)

    def ready(self, step):
        wait_for(f"/ready ({step})", lambda: self._ready(), 120)
        status, raw = public("/health")
        check(status == 200, f"{step}: /health {raw.decode()}")
        return json.loads(raw)["version"]

    def _ready(self):
        try:
            return public("/ready")[0] == 200
        except OSError:
            return False

    def app(self):
        return service_container("newsletter_app") if SWARM else self.compose("ps", "-q", "app")

    def script(self, name, *args):
        return run(str(self.dir / "deploy" / ("swarm" if SWARM else "compose") / name), *args, cwd=self.dir)

    def switch(self, tag, **env):
        if SWARM:
            self.script("update.sh", "--tag", tag, "--yes")
        else:
            self.env(NEWSLETTER_IMAGE_TAG=tag, **env)
            self.compose("up", "-d")

    def image(self):
        return run("docker", "inspect", "-f", "{{.Config.Image}}", self.app())


def service_container(service):
    return run("docker", "ps", "-q", "-f", f"label=com.docker.swarm.service.name={service}", "-f", "status=running")


def sql(query):
    return run("docker", "exec", DB_CONTAINER, "mariadb", "--default-character-set=utf8mb4", "-N",
               "-unewsletter", f"-p{DB_PASSWORD}", "newsletter", "-e", query)


def session():
    digest = hashlib.sha256(SESSION.encode()).hexdigest()
    sql(f"""INSERT INTO users (email, name, superadmin) VALUES ('pruefer@example.test', 'Pia Prüfer', 1);
      INSERT INTO mandant_mitglieder (mandant_id, user_id) SELECT 1, id FROM users WHERE email='pruefer@example.test';
      INSERT INTO user_group_members (user_id, group_id) SELECT u.id, g.id FROM users u, user_groups g
        WHERE u.email='pruefer@example.test' AND g.name='Verwaltung';
      INSERT INTO sessions (user_id, token_hash, csrf, created_at, last_seen, expires_at, confirmed_at)
        SELECT id, '{digest}', '{CSRF}', UTC_TIMESTAMP(3), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3) + INTERVAL 3 HOUR,
        UTC_TIMESTAMP(3) FROM users WHERE email='pruefer@example.test';
      INSERT INTO einstellungen (name, wert) VALUES ('interne_mailserver', 'an')
        ON DUPLICATE KEY UPDATE wert = 'an'""")
    time.sleep(3)  # the program reads settings again after at most 2 seconds


def release(campaign, subject, send_at=None):
    admin(f"campaigns/{campaign}/test", {})
    code = re.search(r"Freigabe-Code: (\S+)", message("pruefer@example.test", subject)["Text"]).group(1)
    admin(f"campaigns/{campaign}/release", {"code": code} | ({"send_at": send_at} if send_at else {}))


def status_of(campaign):
    return sql(f"SELECT status FROM campaigns WHERE id={campaign}")


def signup(email):
    status, raw = public("/api/subscribe", {"email": email, "einwilligung": True})
    check(status == 200, f"signup {email} accepted ({status} {raw.decode()[:80]})")
    wait_for(f"confirmation mail to {email}", lambda: mails(email))


def token(column, email):
    return sql(f"SELECT a.{column} FROM abos a JOIN contacts c ON c.id=a.contact_id WHERE c.email='{email}'")


def publish_signup_page():
    """Since 0.29.0 the words of the signup page are a page under "Mails an Leser", not settings."""
    path = f"signup-mails/newsletter-{sql('SELECT MIN(id) FROM newsletters')}-page_signup"
    blocks = admin(path)["current"]["blocks"]
    for block in blocks:
        if block["type"] == "text":
            block["text"] = "Einmal im Monat: Sprechzeiten, Impftermine und was sonst wichtig ist."
        elif block["type"] == "form":
            block["button_label"] = "Jetzt eintragen"
    admin(path, {"subject": "Neues aus der Beispielpraxis", "text": "", "blocks": blocks})
    admin(f"{path}/test", {})  # for a page this only notes that the preview was seen
    admin(f"{path}/publish", {})


def seed(state):
    log(f"Test data on {OLD}: mail server, settings, logo, forms, tags, people, three campaigns")
    admin("mail-servers", {"bezeichnung": "Praxis-Postfach", "host": SMTP_HOST, "port": 1025, "tls": "none",
                           "benutzer": "", "absender_name": "Beispielpraxis",
                           "absender_adresse": "newsletter@example.test", "antwort_an": "empfang@example.test",
                           "pro_minute": 100, "pro_stunde": 1000, "pro_tag": 500, "standard": True})
    medium = admin("media", {"filename": "logo.png", "data": base64.b64encode(png(240, 60, (0, 84, 163))).decode()})
    medium_id = str(medium.get("medium", medium)["id"])
    admin("settings", {
        "akzentfarbe": "#0054a3", "ueberschrift": "Neues aus der Beispielpraxis",
        "einleitung": "Einmal im Monat: Sprechzeiten, Impftermine und was sonst wichtig ist.",
        "knopf": "Jetzt eintragen", "datenschutz_url": "https://praxis.example.test/datenschutz",
        "impressum_url": "https://praxis.example.test/impressum", "pruefadressen": "pruefer@example.test",
        "rueckmeldung_an": "empfang@example.test", "signup_page": True, "bestaetigungsmail": True,
        "contact_name": "Beispielpraxis", "contact_street": "Beispielweg 1", "contact_city": "12345 Beispielstadt",
        "contact_email": "empfang@example.test", "logo_media_id": medium_id,
        "share_title": "Newsletter der Beispielpraxis", "share_description": "Neuigkeiten einmal im Monat."})
    if OLD != "0.28.0":
        publish_signup_page()
    tag = admin("tags", {"name": "Kurse"})["id"]
    admin("ways", {"name": "Website", "tag_id": tag, "integration": "php", "confirmation_mail": False})
    admin("ways", {"name": "Herbstkurs", "tag_id": None, "integration": "domain", "confirmation_mail": True})
    admin("roles", {"name": "Lesende", "rights": ["versand.lesen"]})
    admin("users", {"name": "Paul Pflege", "email": "paul.pflege@example.test", "roles": ["Lesende"]})
    rows = "".join(f"alt-{i}@example.test,Alt{i},2024-07-01 12:00:00,2024-07-01 12:05:00\n" for i in (1, 2, 3))
    head = "Email Address,First Name,OPTIN_TIME,CONFIRM_TIME"
    admin("import", {"ausfuehren": True, "dateien": [
        {"art": "angemeldet", "name": "an.csv", "inhalt": f"{head}\n{rows}"},
        {"art": "abgemeldet", "name": "ab.csv", "inhalt":
            f"{head},UNSUB_TIME\nalt-abgemeldet@example.test,Weg,2024-07-01 12:00:00,2024-07-01 12:05:00,"
            "2025-02-01 09:00:00\n"}]})
    signup("neu@example.test")
    status, _ = public("/api/confirm", {"token": token("confirm_token", "neu@example.test")})
    check(status == 200, "confirmation link confirms neu@example.test")
    signup("offen@example.test")
    # Signing up again after unsubscribing keeps the earlier proof in consent_history.
    signup("alt-abgemeldet@example.test")
    status, _ = public("/api/confirm", {"token": token("confirm_token", "alt-abgemeldet@example.test")})
    check(status == 200, "alt-abgemeldet@example.test signs up again")
    check(sql("SELECT COUNT(*) FROM consent_history") != "0", "the earlier consent proof is kept in the history")

    sent = admin("campaigns", {"betreff": "Sommerpause", "text": "Wir sind im September wieder da."})["id"]
    release(sent, "Sommerpause")
    wait_for("first campaign sent", lambda: status_of(sent) == "done")
    admin("templates", {"campaign": sent, "name": "Monatsbrief"})
    planned = admin("campaigns", {"betreff": "Neujahrsgruß", "text": "Ein gutes neues Jahr."})["id"]
    release(planned, "Neujahrsgruß", "2027-01-05T10:00")
    draft = admin("campaigns", {"betreff": "Entwurf zum Frühling", "text": "Noch nicht fertig."})["id"]

    link = re.search(rf"{re.escape(PUBLIC)}(/unsubscribe\?token=[\w-]+)", message("alt-1@example.test", "Sommerpause")["Text"])
    state |= {"sent": sent, "planned": planned, "draft": draft, "unsubscribe": link.group(1),
              "pending": token("confirm_token", "offen@example.test"),
              "logo": sql(f"SELECT CONCAT('/media/', token, '/', filename) FROM media WHERE id={medium_id}")}


SNAPSHOT = {
    "people": "SELECT c.email, c.status, a.status, a.confirm_token, a.unsubscribe_token FROM contacts c "
              "JOIN abos a ON a.contact_id=c.id ORDER BY c.email",
    "consent proofs": "SELECT c.email, a.source, a.consent_text_version, a.consent_wording, a.signup_at, a.signup_ip, "
                      "a.confirmed_at, a.confirm_ip, a.unsubscribed_at FROM abos a JOIN contacts c ON c.id=a.contact_id "
                      "ORDER BY c.email",
    "consent history": "SELECT contact_id, source, consent_text_version, consent_wording, signup_at, signup_ip, "
                       "confirmed_at, confirm_ip, unsubscribed_at FROM consent_history ORDER BY id",
    "campaigns": "SELECT id, subject, status, scheduled_at FROM campaigns ORDER BY id",
    "deliveries": "SELECT campaign_id, status, COUNT(*) FROM deliveries GROUP BY 1, 2 ORDER BY 1, 2",
    "forms": "SELECT name, integration, confirmation_mail, tag_id FROM optin_ways ORDER BY name",
    "tags and roles": "SELECT 'tag', name FROM tags UNION ALL SELECT 'role', name FROM roles UNION ALL "
                      "SELECT 'group', name FROM user_groups ORDER BY 1, 2",
    "people with access": "SELECT email, name FROM users ORDER BY email",
    "mail server and senders": "SELECT 'server', host, port, absender_adresse FROM mailserver UNION ALL "
                               "SELECT 'sender', name, address, NULL FROM senders",
    "templates and media": "SELECT 'template', name FROM mail_templates UNION ALL "
                           "SELECT 'medium', token FROM media ORDER BY 1, 2",
}
SETTINGS_KEYS = ["akzentfarbe", "datenschutz_url", "impressum_url", "pruefadressen", "rueckmeldung_an",
                 "contact_name", "contact_street", "contact_city", "contact_email", "logo_media_id", "share_title",
                 "share_description", "signup_page", "bestaetigungsmail"]


def snapshot():
    data = {name: sql(query) for name, query in SNAPSHOT.items()}
    settings = admin("settings")
    flat = {}

    def walk(node):
        if isinstance(node, dict):
            for key, value in node.items():
                if key in SETTINGS_KEYS:
                    flat.setdefault(key, value)
                walk(value)

    walk(settings)
    data["settings"] = json.dumps(flat, sort_keys=True, ensure_ascii=False)
    return data


def compare(before, step):
    now = snapshot()
    for name, value in before.items():
        check(now[name] == value, f"{step}: {name} unchanged" if now[name] == value
              else f"{step}: {name} changed\nbefore: {value}\nnow:    {now[name]}")


def links_work(state, step):
    check(public("/api/unsubscribe?token=" + state["unsubscribe"].split("=", 1)[1])[0] == 200,
          f"{step}: unsubscribe link from a mail sent before the update is valid")
    check(public("/api/confirm?token=" + state["pending"])[0] == 200,
          f"{step}: confirmation link sent before the update is valid")
    check(public(state["logo"])[0] == 200, f"{step}: logo link in sent mails answers")
    for page in ("/subscribe", state["unsubscribe"], "/admin"):
        check(public(page)[0] == 200, f"{step}: page {page.split('?')[0]} answers")


def send_now(subject, step):
    campaign = admin("campaigns", {"betreff": subject, "text": f"{subject}."})["id"]
    release(campaign, subject)
    wait_for(f"{subject} sent", lambda: status_of(campaign) == "done")
    check(len(mails("alt-2@example.test", subject)) == 1, f"{step}: new campaign reaches alt-2 exactly once")


def signup_texts(step):
    """The heading, introduction and button of the signup page as the reader gets them."""
    _, raw = public("/api/settings")
    text = raw.decode()
    for part in ("Neues aus der Beispielpraxis", "Sprechzeiten, Impftermine", "Jetzt eintragen"):
        check(part in text, f"{step}: signup page shows '{part}'")


def start_swarm(old_tag, arch):
    """A throwaway Swarm in its own container, with the database and Mailpit; returns the node address."""
    global APP, MAILPIT
    subprocess.run(["docker", "rm", "-fv", SWARM_NAME], capture_output=True)
    run("docker", "run", "-d", "--privileged", "--name", SWARM_NAME, "-e", "DOCKER_TLS_CERTDIR=",
        "-p", "127.0.0.1::2375", "-p", "127.0.0.1::8025", "-p", "127.0.0.1::38090", "docker:29-dind")
    port = lambda inner: run("docker", "port", SWARM_NAME, f"{inner}/tcp").splitlines()[0]
    daemon = f"tcp://{port(2375)}"
    MAILPIT, APP = f"http://{port(8025)}", f"http://{port(38090)}"
    wait_for("Docker in the Swarm container", lambda: not subprocess.run(
        ["docker", "-H", daemon, "info"], capture_output=True).returncode)
    for image in (f"{REPO}:{old_tag}", f"{REPO}:{NEW_TAG}", "mariadb:11", "axllent/mailpit:latest"):
        if subprocess.run(["docker", "image", "inspect", image], capture_output=True).returncode:
            run("docker", "pull", "-q", "--platform", f"linux/{arch}", image)
        subprocess.run(f"docker save {image} | docker -H {daemon} load -q", shell=True, check=True,
                       capture_output=True)
    os.environ["DOCKER_HOST"] = daemon
    run("docker", "swarm", "init", "--advertise-addr", "eth0")
    node = run("docker", "info", "--format", "{{.Swarm.NodeAddr}}")
    services = (ROOT / "scripts" / "swarm-smoke-dienste.yaml").read_text().replace("nur-smoke-test", DB_PASSWORD)
    run("docker", "stack", "deploy", "-c", "-", "newsletter-test", input=services)
    wait_for("database service", lambda: run("docker", "service", "ls", "--filter", "name=newsletter-test_db",
                                             "--format", "{{.Replicas}}") == "1/1", 240)
    return node


def install_swarm(install, tmp, node, old_tag):
    global DB_CONTAINER, SMTP_HOST
    password = Path(tmp) / "db-password"
    password.write_text(DB_PASSWORD + "\n")
    install.script("setup.sh", "--yes", "--tag", old_tag, "--public-url", PUBLIC, "--db-host", node,
                   "--db-password-file", str(password), "--backup-command", f"echo backup >> {tmp}/backups")
    DB_CONTAINER, SMTP_HOST = service_container("newsletter-test_db"), node


def main():
    tmp = tempfile.mkdtemp(prefix="update028-")
    install = Install(tmp)
    old_tag = "sha-" + run("git", "-C", ROOT, "rev-parse", "--short=7", f"{OLD_REF}^{{commit}}")
    arch = run("docker", "version", "--format", "{{.Server.Arch}}")
    state = {}
    try:
        run("docker", "tag", NEW_IMAGE, f"{REPO}:{NEW_TAG}")
        log(f"1. Installation of {OLD_REF} (published image {old_tag}, {arch})")
        install.checkout(OLD_REF)
        if SWARM:
            install_swarm(install, tmp, start_swarm(old_tag, arch), old_tag)
        else:
            shutil.copy(install.dir / ".env.example", install.dir / ".env")
            key = base64.b64encode(os.urandom(32)).decode()
            install.env(COMPOSE_PROJECT_NAME=PROJECT, NEWSLETTER_IMAGE_TAG=old_tag,
                        NEWSLETTER_PLATFORM=f"linux/{arch}", NEWSLETTER_PORT=38961, MAILPIT_UI_PORT=38962,
                        MARIADB_PASSWORD=DB_PASSWORD, MARIADB_ROOT_PASSWORD=DB_PASSWORD, NEWSLETTER_PUBLIC_URL=PUBLIC,
                        NEWSLETTER_SEND_POLL_MS=300, NEWSLETTER_ENCRYPTION_KEY=key)
            subprocess.run(["docker", "compose", "-p", PROJECT, "down", "-v"], capture_output=True)
            install.compose("up", "-d")
        install.ready(OLD)
        session()
        seed(state)
        signup_texts(OLD)
        links_work(state, OLD)
        before = snapshot()
        for name, value in before.items():
            log(f"  state {name}: {value}".replace("\n", " | "))

        log("2. Update to 1.0.0: new deployment files and new image, same .env and database")
        install.checkout(None)
        install.switch(NEW_TAG)
        version = install.ready("1.0.0")
        check(version == "1.0.0", "the program reports version 1.0.0")
        compare(before, "after the update")
        signup_texts("after the update")
        links_work(state, "after the update")
        check(sql(f"SELECT CONCAT(status, ' ', scheduled_at IS NOT NULL) FROM campaigns WHERE id={state['planned']}") == "approved 1",
              "after the update: planned campaign is still planned")
        admin(f"campaigns/{state['draft']}/test", {})
        check(message("pruefer@example.test", "Entwurf zum Frühling"), "after the update: test mail of the old draft")
        send_now("Herbst nach dem Update", "after the update")
        updated = snapshot()

        back = ["--rollback", "--yes"] if SWARM else ["--rollback", "--tag", old_tag, "--yes"]
        log(f"3. Way back: deploy/{'swarm' if SWARM else 'compose'}/update.sh {' '.join(back)}")
        install.script("update.sh", *back)
        install.ready("rollback")
        check(install.image().startswith(f"{REPO}:{old_tag}"), f"rollback: the app runs the {OLD} image again")
        compare(updated, "after the rollback")
        signup_texts("after the rollback")
        links_work(state, "after the rollback")
        send_now("Winter nach dem Rückweg", "after the rollback")
        signup("rueckweg@example.test")
        rolled = snapshot()

        log("4. Update to 1.0.0 a second time")
        install.switch(NEW_TAG, NEWSLETTER_MIGRATE_ON_START="an")
        check(install.ready("second update") == "1.0.0", "second update: version 1.0.0")
        compare(rolled, "after the second update")
        signup_texts("after the second update")
        links_work(state, "after the second update")
        send_now("Frühling nach dem zweiten Update", "after the second update")
        log(f"PASSED: update from {OLD}, way back and second update keep data, settings, links and sending")
    except Exception:
        subprocess.run(f"docker logs --tail 20 $(docker ps -aq -f name={'newsletter_app' if SWARM else PROJECT + '-app'} | head -1)",
                       shell=True)
        raise
    finally:
        if not os.environ.get("KEEP"):
            os.environ.pop("DOCKER_HOST", None)
            if SWARM:
                subprocess.run(["docker", "rm", "-fv", SWARM_NAME], capture_output=True)
            else:
                subprocess.run(["docker", "compose", "-p", PROJECT, "down", "-v"], capture_output=True)
            subprocess.run(["docker", "image", "rm", f"{REPO}:{NEW_TAG}"], capture_output=True)
            shutil.rmtree(tmp, ignore_errors=True)


main()
