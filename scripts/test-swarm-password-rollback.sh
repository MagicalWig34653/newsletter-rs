#!/usr/bin/env bash
# Exercise a real schema upgrade, image rollback and password change in an isolated Swarm.
set -euo pipefail
cd "$(dirname "$0")/.."

registry=ghcr.io/magicalwig34653/newsletter-rs
stable=${1:-0.10.0}
rolling=${2:-sha-d26f67e}
mkdir -p backups
workspace=$(mktemp -d "$PWD/backups/swarm-password.XXXXXX")
manager="newsletter-rs-${workspace##*/}"
manager_id=
outer_docker() { env -u DOCKER_HOST docker "$@"; }
cleanup() {
  if [[ -n "$manager_id" ]]; then outer_docker rm -fv "$manager_id" >/dev/null; fi
  rm -rf "$workspace"
}
trap cleanup EXIT
wait_for() {
  for _ in $(seq 1 90); do
    "$@" >/dev/null 2>&1 && return 0
    sleep 2
  done
  printf 'Timed out waiting for %s\n' "$1" >&2
  return 1
}
manager_id=$(outer_docker run -d --privileged --name "$manager" -e DOCKER_TLS_CERTDIR= \
  -p 127.0.0.1::2375 -p 127.0.0.1::38090 docker:29-dind)
app="http://$(outer_docker port "$manager" 38090/tcp)"
DOCKER_HOST="tcp://$(outer_docker port "$manager" 2375/tcp)"
export DOCKER_HOST
wait_for docker info
docker swarm init --advertise-addr eth0 >/dev/null
db_host=$(docker info --format '{{.Swarm.NodeAddr}}')
arch=$(docker version --format '{{.Server.Arch}}')
for image in "mariadb:12.3" "$registry:$stable" "$registry:$rolling"; do
  outer_docker image inspect "$image" >/dev/null 2>&1 || outer_docker pull -q --platform "linux/$arch" "$image"
  { outer_docker save --platform "linux/$arch" "$image" 2>/dev/null || outer_docker save "$image"; } |
    docker load -q >/dev/null
done
docker run -d --name db -p 3306:3306 \
  -e MARIADB_ROOT_PASSWORD=fixture-root -e MARIADB_DATABASE=newsletter \
  -e MARIADB_USER=newsletter -e MARIADB_PASSWORD=fixture-db mariadb:12.3 >/dev/null
wait_for docker exec db healthcheck.sh --connect --innodb_initialized

deploy/branch/export.sh "$workspace/deploy"
cd "$workspace/deploy"
git init -q -b deploy
git add -- .gitignore .env.example CHANGELOG.md README.md deploy docs scripts
git -c user.name=Fixture -c user.email=fixture@example.test commit -qm fixture
setup=deploy/swarm/setup.sh
settings=deploy/swarm/settings.sh
update=deploy/swarm/update.sh
sql() { docker exec -e MYSQL_PWD=fixture-root db mariadb -N -uroot newsletter -e "$1"; }
schema_version() { sql 'SELECT MAX(version) FROM _sqlx_migrations'; }
ready() { curl -fsS --max-time 5 "$app/ready"; }
app_image() {
  docker service inspect --format '{{.Spec.TaskTemplate.ContainerSpec.Image}}' newsletter_app
}
app_secret() {
  docker service inspect --format '{{range .Spec.TaskTemplate.ContainerSpec.Secrets}}{{if eq .File.Name "db_password"}}{{.SecretName}}{{end}}{{end}}' newsletter_app
}
running_task() {
  docker service ps --filter desired-state=running --format '{{.ID}} {{.CurrentState}}' newsletter_app |
    awk '$2 == "Running" { print $1 }'
}

SETUP_DB_PASSWORD=fixture-db "$setup" --yes --no-deploy --public-url "$app" --db-host "$db_host"
"$update" --tag "$stable" --yes --skip-backup
wait_for ready
old_schema=$(schema_version)
expected_secret=$(app_secret)
[[ $(curl -sS -o /dev/null -w '%{http_code} %{redirect_url}' "$app/") == "303 $app/subscribe" ]]
[[ $(curl -sS -o /dev/null -w '%{http_code}' "$app/subscribe") == 200 ]]
echo "Start address: / returns 303, /subscribe returns 200"

"$settings" --set NEWSLETTER_RELEASE_CHANNEL=rolling
"$update" --tag "$rolling" --yes --skip-backup
wait_for ready
new_schema=$(schema_version)
[[ "$new_schema" -gt "$old_schema" ]]
echo "Schema migration applied: $old_schema -> $new_schema"

"$settings" --set NEWSLETTER_RELEASE_CHANNEL=stable
"$update" --rollback --yes --skip-backup
[[ $(app_image) == "$registry:$stable"* ]]
wait_for ready
[[ $(schema_version) == "$new_schema" ]]
echo "Rolled back to $stable with schema $new_schema"

printf '%s\n' fixture-wrong | "$settings" --secret DB_PASSWORD
if "$update" --redeploy --yes --skip-backup >"$workspace/invalid.log" 2>&1; then
  echo 'Redeploy accepted an incorrect password' >&2
  exit 1
fi
cat "$workspace/invalid.log"
grep -qF 'Anmeldung an der Datenbank fehlgeschlagen' "$workspace/invalid.log"
grep -qF 'settings.sh --secret DB_PASSWORD' "$workspace/invalid.log"
[[ $(cat "$workspace/invalid.log") != *Migrationsjob* ]]
[[ $(app_secret) == "$expected_secret" ]]
wait_for ready

sql "ALTER USER 'newsletter'@'%' IDENTIFIED BY 'fixture-db-new'"
sleep 1
printf '%s\n' fixture-db-new | "$settings" --secret DB_PASSWORD
"$update" --redeploy --yes --skip-backup | tee "$workspace/redeploy.log"
grep -qF "Das bisherige Datenbank-Secret $expected_secret bleibt" "$workspace/redeploy.log"
[[ $(cat "$workspace/redeploy.log") != *Migrationsjob* ]]
new_secret=$(sed -n 's/^DB_PASSWORD_SECRET=//p' .env)
[[ "$new_secret" != "$expected_secret" && $(app_secret) == "$new_secret" ]]
wait_for ready
[[ $(schema_version) == "$new_schema" ]]
docker secret inspect "$expected_secret" >/dev/null
before_restart=$(running_task)
[[ -n "$before_restart" ]]
docker service update --force --detach newsletter_app >/dev/null
replacement_ready() {
  local task
  task=$(running_task)
  [[ -n "$task" && "$task" != "$before_restart" ]] && ready
}
wait_for replacement_ready
echo "Password changed on $stable with schema $new_schema; restarted task is ready"
