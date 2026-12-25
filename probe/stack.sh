#!/usr/bin/env bash
# Throwaway stack of the published image to reproduce page switching. usage: stack.sh up <image> | down
set -euo pipefail
NET=newsletter-rs-pageswitch
if [[ $1 == down ]]; then
  docker rm -fv $NET-app $NET-mariadb $NET-mailpit >/dev/null 2>&1 || true
  docker network rm $NET >/dev/null 2>&1 || true
  exit 0
fi
docker network create $NET >/dev/null
docker run -d --name $NET-mariadb --network $NET -e MARIADB_ROOT_PASSWORD=testpw -e MARIADB_DATABASE=newsletter mariadb:11 >/dev/null
docker run -d --name $NET-mailpit --network $NET -p 127.0.0.1::8025 axllent/mailpit >/dev/null
for _ in $(seq 1 120); do docker exec $NET-mariadb healthcheck.sh --connect --innodb_initialized >/dev/null 2>&1 && break; sleep 0.5; done
PORT=18093
docker run -d --name $NET-app --network $NET -p 127.0.0.1:$PORT:8080 \
  -e DATABASE_URL=mysql://root:testpw@$NET-mariadb:3306/newsletter \
  -e NEWSLETTER_ENCRYPTION_KEY="$(openssl rand -base64 32)" \
  -e NEWSLETTER_MAILSERVER_INTERN=an \
  -e NEWSLETTER_PUBLIC_URL=http://localhost:$PORT "$2" >/dev/null
for _ in $(seq 1 120); do python3 -c "import urllib.request;urllib.request.urlopen('http://localhost:$PORT/healthz')" 2>/dev/null && break; sleep 0.5; done
echo "http://localhost:$PORT"
docker exec $NET-app /usr/local/bin/newsletter benutzer anlegen --email chef@example.test --name "Clara Chef"
