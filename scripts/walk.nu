# Run via make follow-walk with a disposable profile and simulated gateway.
def review-revision [] {
    ^$env.MJ_BIN directory fetch moist --port $env.MJ_PORT
    let review = (^$env.MJ_BIN directory preview --source moist --json | from json | get result)
    print $review.changes
    ^$env.MJ_BIN directory apply --source moist --expect $review.token
}
^$env.MJ_BIN init
^$env.MJ_BIN directory follow moist 11111111111111111111111111111114 --fingerprint 83561adb398fd87f8e7ed8331bff2fcb945733cc3012879cb9fab07928667062
review-revision
let id = (^$env.MJ_BIN search moist/news --json | from json | get result.0.id)
^$env.MJ_BIN pin $id --as bridge
touch $env.MJ_NEXT
review-revision
^$env.MJ_BIN directory resolve moist/news
^$env.MJ_BIN resolve bridge --offline
