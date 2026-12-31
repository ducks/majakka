# Run via make follow-walk with a disposable profile and simulated gateway.
set -euo pipefail
m=${MJ_BIN:?}
"$m" init
"$m" directory follow moist 11111111111111111111111111111114 --fingerprint 83561adb398fd87f8e7ed8331bff2fcb945733cc3012879cb9fab07928667062
review_revision() {
    "$m" directory fetch moist --port "$MJ_PORT"
    local review token
    review=$("$m" directory preview --source moist --json)
    jq .result.changes <<<"$review"
    token=$(jq -er .result.token <<<"$review")
    "$m" directory apply --source moist --expect "$token"
}
review_revision
id=$("$m" search moist/news --json | jq -er '.result[0].id')
"$m" pin "$id" --as bridge
touch "$MJ_NEXT"
review_revision
"$m" directory resolve moist/news
"$m" resolve bridge --offline
