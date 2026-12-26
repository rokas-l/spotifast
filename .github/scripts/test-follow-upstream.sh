#!/usr/bin/env bash
# Tests follow-upstream.sh with a made-up upstream and custom build in a
# temporary folder. Needs git and bash, no network, no cargo and no gh.
set -euo pipefail
export LC_ALL=C

script=$(cd "$(dirname "$0")" && pwd)/follow-upstream.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export GIT_CONFIG_NOSYSTEM=1 HOME=$work
export GIT_AUTHOR_NAME=Tester GIT_AUTHOR_EMAIL=tester@example.com
export GIT_COMMITTER_NAME=Tester GIT_COMMITTER_EMAIL=tester@example.com
export UPSTREAM_URL=$work/upstream FOLLOW_OUT=$work/out
unset GITHUB_OUTPUT GITHUB_STEP_SUMMARY GITHUB_EVENT_NAME GH_TOKEN GITHUB_TOKEN
git config --global init.defaultBranch main
git config --global core.autocrlf false
git config --global advice.detachedHead false

checks=0
fail() { echo "FAILED: $*" >&2; exit 1; }
same() { [ "$2" = "$3" ] || fail "$1: expected '$3', got '$2'"; checks=$((checks + 1)); }
yes() { local what=$1; shift; "$@" || fail "$what"; checks=$((checks + 1)); }
no() { local what=$1; shift; if "$@"; then fail "$what"; fi; checks=$((checks + 1)); }
value() { sed -n "s/^$1=//p" <<< "$run"; }
up() { git -C "$work/upstream" "$@"; }
build() { git -C "$work/build" "$@"; }
follow() { (cd "$work/build" && bash "$script" "$@"); }
fresh() { build reset --quiet --hard "$start"; }

# A release of the made-up upstream: the version, then what else changed.
release() {
  printf '[package]\nname = "spotifast"\nversion = "%s"\n\n[dependencies]\nother = { version = "9.9.9" }\n' "$1" > "$work/upstream/Cargo.toml"
  mkdir -p "$work/upstream/packaging/release-notes"
  printf 'Words.\n\n## New\n\n- **Feature of %s `rm` @someone.** By @crmne.\n' "$1" > "$work/upstream/packaging/release-notes/v$1.md"
  up add -A
  up commit --quiet -m "Release $1"
  up tag -a "v$1" -m "v$1"
}

# ---- The made-up upstream and the build on top of its 0.9.0 ----
git init --quiet "$work/upstream"
mkdir -p "$work/upstream/src" "$work/upstream/.github/workflows"
printf 'one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\n' > "$work/upstream/src/app.txt"
printf '\000\001binary' > "$work/upstream/picture.bin"
printf 'Spotifast\n' > "$work/upstream/README.md"
printf 'jobs: old\n' > "$work/upstream/.github/workflows/ci.yml"
release 0.8.0
release 0.9.0

git clone --quiet "$work/upstream" "$work/build"
printf 'Spotifast\n\n> based on [Spotifast 0.9.0](https://example.com).\n' > "$work/build/README.md"
printf 'A build, based on 0.9.0, made for Windows.\n' > "$work/build/CUSTOM_BUILD.md"
sed -i 's/^two$/two, custom/' "$work/build/src/app.txt"
printf 'mine\n' > "$work/build/src/custom.txt"
build add -A
build commit --quiet -m "Custom build"
build branch -M main
git clone --quiet --bare "$work/build" "$work/hosted.git"
build remote set-url origin "$work/hosted.git"
start=$(build rev-parse HEAD)

# ---- Nothing new ----
run=$(follow find)
same "nothing new: base" "$(value base)" 0.9.0
same "nothing new" "$(value new)" ""
run=$(follow take)
same "nothing new: take" "$(value status)" none

# ---- Prereleases and odd names are not versions ----
up tag v0.10.0-beta.1
up tag v0.10.0-rc1
up tag 0.99.0
up tag v0.99
up tag v0.99.0.1
up tag v0.099.0
up tag v99999999999.0.0
up tag nightly-v9.9.9
up tag 'v9.9.9;touch${IFS}pwned'
up tag 'v9.9.9$(touch${IFS}pwned)'
up tag 'v9.9.9`touch${IFS}pwned`'
up tag "v9.9.9'&&touch\${IFS}pwned&&'"
up tag 'x/v9.9.9'
run=$(follow find)
same "odd names ignored" "$(value new)" ""
for odd in '0.10.0-beta.1' '9.9.9;touch pwned' '../../x' '--help' '0.8.0' '0.9.0'; do
  no "take refuses $odd" follow take "$odd" 2> /dev/null
done
no "nothing was run" test -e "$work/build/pwned"
same "still untouched" "$(build status --porcelain)" ""

# ---- A clean update, with a change to .github/ that stays out ----
sed -i 's/^seven$/seven, new/' "$work/upstream/src/app.txt"
printf '\000\002other' > "$work/upstream/picture.bin"
printf 'jobs: stolen\n' > "$work/upstream/.github/workflows/ci.yml"
printf 'jobs: more\n' > "$work/upstream/.github/workflows/more.yml"
release 0.10.0
run=$(follow find)
same "0.10.0 is newer than 0.9.0" "$(value new)" 0.10.0
run=$(follow take)
clean=$run
same "clean" "$(value status)" clean
same "clean: commit" "$(value commit)" "$start"
same "upstream's line and ours" "$(sed -n '2p;7p' "$work/build/src/app.txt" | tr '\n' '|')" "two, custom|seven, new|"
same "our file" "$(cat "$work/build/src/custom.txt")" mine
yes "binary file" cmp -s "$work/build/picture.bin" "$work/upstream/picture.bin"
same "workflow kept" "$(cat "$work/build/.github/workflows/ci.yml")" "jobs: old"
no "workflow not added" test -e "$work/build/.github/workflows/more.yml"
yes "left out: ci.yml" grep -q 'workflows/ci.yml' "$work/out/left-out.txt"
yes "left out: more.yml" grep -q 'workflows/more.yml' "$work/out/left-out.txt"
yes "README version" grep -q 'based on \[Spotifast 0.10.0\]' "$work/build/README.md"
yes "CUSTOM_BUILD version" grep -q 'based on 0.10.0, made' "$work/build/CUSTOM_BUILD.md"
same "no reminders" "$(cat "$work/out/reminders.txt")" ""
yes "what is new" grep -q 'Feature of 0.10.0' "$work/out/whats-new.txt"
no "old notes left out" grep -q 'Feature of 0.9.0' "$work/out/whats-new.txt"
same "no leftover refs" "$(build for-each-ref refs/follow-upstream)" ""
no "a changed checkout is refused" follow take 2> /dev/null

# ---- The other jobs: the same tree, or nothing ----
export BASE=0.9.0 NEW=0.10.0 COMMIT=$start
TREE=$(value tree) PATCH=$(value patch)
export TREE PATCH
fresh
follow apply
same "apply gives the tree" "$(build write-tree)" "$TREE"
yes "apply changes the files" grep -q 'seven, new' "$work/build/src/app.txt"
fresh
cp "$work/out/update.patch" "$work/kept.patch"
sed -i 's/seven, new/seven, evil/' "$work/out/update.patch"
no "a changed patch is refused" follow apply 2> /dev/null
no "a changed patch with its own hash is refused" env PATCH="$(sha256sum < "$work/out/update.patch" | cut -d' ' -f1)" \
  bash -c 'cd "$1" && bash "$2" apply' - "$work/build" "$script" 2> /dev/null
same "and changes nothing" "$(build status --porcelain)" ""
cp "$work/kept.patch" "$work/out/update.patch"

# ---- The verdict on a test run ----
cargo() { printf '#!/usr/bin/env bash\ncat <<"LOG"\n%s\nLOG\nexit %s\n' "$2" "$1" > "$work/cargo"; chmod +x "$work/cargo"; }
export CARGO=$work/cargo
verdict() { cargo "$1" "$2"; run=$(follow tests); value verdict; }
same "passed" "$(verdict 0 'test result: ok. 12 passed; 0 failed; 0 ignored
test result: ok. 3 passed; 0 failed')" passed
run=$(follow tests); same "counted" "$(value passed)" 15
same "no tests at all" "$(verdict 0 'test result: ok. 0 passed; 0 failed')" unclear
same "does not compile" "$(verdict 101 'error[E0425]: cannot find value
error: could not compile `spotifast`')" failed
same "no network" "$(verdict 101 'error: failed to download from crates.io')" unclear
same "failed" "$(verdict 101 'test ui::tests::a_page ... FAILED
test result: FAILED. 9 passed; 1 failed
error: test failed, to rerun pass `--lib`')" failed
same "which failed" "$(cat "$work/out/failures.txt")" "ui::tests::a_page"

# ---- Publishing, with a made-up gh that keeps the notes in a file ----
mkdir "$work/bin"
cat > "$work/bin/gh" <<'GH'
#!/usr/bin/env bash
# notes/<number> holds: state, pull request or not, body.
set -euo pipefail
echo "$*" | head -n 1 >> "$GH_DIR/calls"
option() { local want=$1; shift; while [ $# -gt 0 ]; do if [ "$1" = "$want" ]; then echo "$2"; return; fi; shift; done; }
add() {
  local number; number=$(($(ls "$GH_DIR/notes" | wc -l) + 1))
  { echo open; echo "$1"; cat "$2"; } > "$GH_DIR/notes/$number"
}
case "$1 $2" in
  "api --paginate")
    for file in "$GH_DIR"/notes/*; do
      [ -f "$file" ] || continue
      printf '%s\t%s\t%s\t%s\n' "$(basename "$file")" "$(sed -n 1p "$file")" "$(sed -n 2p "$file")" "$(sed -n 3p "$file")"
    done ;;
  "api -X")
    file=$GH_DIR/notes/${4##*/}
    case "$*" in
      *state=closed*) sed -i '1s/.*/closed/' "$file" ;;
      *) body=${8#body=@}; { sed -n 1,2p "$file"; cat "$body"; } > "$file.new"; mv "$file.new" "$file" ;;
    esac ;;
  "pr create")
    [ ! -e "$GH_DIR/no-pull-requests" ] || { echo "Actions is not permitted to create pull requests" >&2; exit 1; }
    add true "$(option --body-file "$@")" ;;
  "issue create") add false "$(option --body-file "$@")" ;;
  *) echo "unexpected: $*" >&2; exit 1 ;;
esac
GH
chmod +x "$work/bin/gh"
export PATH=$work/bin:$PATH GH_DIR=$work/gh GH_TOKEN=none REPO=someone/spotifast RUN_URL=https://example.com/run
notes() { ls "$work/gh/notes" | wc -l | tr -d ' '; }
state() { sed -n 1p "$work/gh/notes/$1"; }
hosted() { git -C "$work/hosted.git" "$@"; }
forget() { rm -rf "$work/gh"; mkdir -p "$work/gh/notes"; hosted update-ref -d refs/heads/update/0.10.0; }

forget
export STATUS=clean PASSED=15 VERDICT=failed
printf 'ui::tests::a_page\n```\n@crmne <img src=x> [x](http://y)\n' > "$work/out/failures.txt"
follow publish > /dev/null
same "failing: one issue" "$(notes) $(sed -n 2p "$work/gh/notes/1")" "1 false"
yes "failing: names the test" grep -q 'ui::tests::a_page' "$work/gh/notes/1"
same "failing: code blocks stay closed" "$(($(grep -c '```' "$work/gh/notes/1") % 2))" 0
no "failing: no branch" hosted rev-parse --quiet --verify refs/heads/update/0.10.0
run=$(follow find 2> /dev/null); same "next day: silent" "$(value new)" ""
run=$(GITHUB_EVENT_NAME=workflow_dispatch follow find); same "by hand: again" "$(value new)" 0.10.0
follow publish > /dev/null
same "again: still one issue" "$(notes)" 1

export VERDICT=passed
follow publish > /dev/null
same "fits: a pull request" "$(notes) $(sed -n 2p "$work/gh/notes/2") $(state 2)" "2 true open"
same "fits: the issue is closed" "$(state 1)" closed
same "fits: the tested tree" "$(hosted rev-parse 'update/0.10.0^{tree}')" "$TREE"
same "fits: one commit on main" "$(hosted rev-parse 'update/0.10.0^')" "$start"
yes "fits: skips upstream's workflows" grep -q '\[skip ci\]' <<< "$(hosted log -1 --format=%s update/0.10.0)"
same "main is untouched" "$(hosted rev-parse main)" "$start"
yes "says what stayed out" grep -q 'workflows/more.yml' "$work/gh/notes/2"
no "names people only in a code block" grep -q '@' <<< "$(awk '/^```/ { code = !code } !code' "$work/gh/notes/2")"
run=$(follow find 2> /dev/null); same "next day: silent about the pull request" "$(value new)" ""
follow publish > /dev/null
same "again: still one pull request" "$(notes)" 2
printf 'closed\n' > "$work/first"; sed -n '2,$p' "$work/gh/notes/2" >> "$work/first"; mv "$work/first" "$work/gh/notes/2"
run=$(follow find 2> /dev/null); same "closed by the person: stays away" "$(value new)" ""

forget
: > "$work/gh/no-pull-requests"
follow publish > /dev/null 2>&1
same "no pull requests allowed: an issue" "$(notes) $(sed -n 2p "$work/gh/notes/1")" "1 false"
yes "with a link" grep -q 'https://github.com/someone/spotifast/compare/main...update/0.10.0?expand=1' "$work/gh/notes/1"

mine=$(hosted commit-tree -m "My fix" -p update/0.10.0 "$TREE")
hosted update-ref refs/heads/update/0.10.0 "$mine"
follow publish > /dev/null 2>&1
same "a person's commits are kept" "$(hosted rev-parse update/0.10.0)" "$mine"
yes "and that is said" grep -q 'commits by someone else' "$work/gh/notes/1"

forget
VERDICT='' follow publish > /dev/null
yes "a broken-off run" grep -q 'did not finish' "$work/gh/notes/1"
run=$(follow find); same "is tried again" "$(value new)" 0.10.0
no "a bad version is refused" env NEW='1.0.0;x' bash -c 'cd "$1" && bash "$2" publish' - "$work/build" "$script" 2> /dev/null

# ---- A clash ----
unset GH_TOKEN
fresh
sed -i 's/^two$/two, upstream/' "$work/upstream/src/app.txt"
release 0.11.0
run=$(follow take 2> /dev/null)
same "clash" "$(value status)" clash
same "clash: the file" "$(cat "$work/out/clashes.txt")" "src/app.txt"
same "clash: nothing to publish" "$(value tree)" ""
fresh
forget
export GH_TOKEN=none
NEW=0.11.0 STATUS=clash VERDICT='' TREE='' PATCH='' follow publish > /dev/null
yes "clash: an issue with the file" grep -q 'src/app.txt' "$work/gh/notes/1"

# A file this build removed: git takes nothing in at all.
build rm --quiet picture.bin
build commit --quiet -m "Drop the picture"
run=$(follow take 0.10.0 2> /dev/null)
same "removed file: clash" "$(value status)" clash
yes "removed file: named" grep -q 'picture.bin' "$work/out/clashes.txt"

echo "follow-upstream: $checks checks passed"
