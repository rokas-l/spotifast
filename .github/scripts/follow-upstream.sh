#!/usr/bin/env bash
# Takes a newer stable upstream release into this custom build. The logic of
# .github/workflows/follow-upstream.yml, which also runs without GitHub:
#
#   follow-upstream.sh find            Is there a newer stable release?
#   follow-upstream.sh take [VERSION]  Put its changes in this checkout.
#   follow-upstream.sh apply           Test job: check out the tested tree.
#   follow-upstream.sh tests           Test job: run the tests, say how it went.
#   follow-upstream.sh publish         Write job: push the branch, write the note.
#
# Everything upstream writes (tag names, file names, release notes, code) is
# untrusted. Only a version of plain numbers is used in a ref, a file name or
# a command. Other upstream text only reaches a note, as plain characters in a
# code block. Nothing from upstream is run outside `tests`.
set -euo pipefail
shopt -s inherit_errexit
export LC_ALL=C GIT_TERMINAL_PROMPT=0

UPSTREAM_URL=${UPSTREAM_URL:-https://github.com/crmne/spotifast}
UPSTREAM_PAGE=https://github.com/crmne/spotifast
BOT_NAME='github-actions[bot]'
BOT_EMAIL='41898282+github-actions[bot]@users.noreply.github.com'
FEATURES=soloist-native-audio,demo
OUT=${FOLLOW_OUT:-${RUNNER_TEMP:-$(git rev-parse --absolute-git-dir)}/follow-upstream}

die() { echo "follow-upstream: $*" >&2; exit 1; }

# A result for the next step or job. Values are versions, hashes and words.
output() {
  echo "$1=$2"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then echo "$1=$2" >> "$GITHUB_OUTPUT"; fi
}

# ---- Versions --------------------------------------------------------------

# v and three plain numbers, short enough to compare as numbers.
is_tag() {
  local number='(0|[1-9][0-9]{0,8})'
  [[ $1 =~ ^v$number\.$number\.$number$ ]]
}

# Is version $1 newer than version $2? Numerically: 0.10.0 is newer than 0.9.0.
newer() {
  local -a a b
  IFS=. read -r -a a <<< "$1"
  IFS=. read -r -a b <<< "$2"
  local i
  for i in 0 1 2; do
    if ((a[i] != b[i])); then ((a[i] > b[i])); return; fi
  done
  return 1
}

# The version in the Cargo.toml on standard input.
crate_version() {
  awk -F'"' '/^version[ \t]*=/ && !found { print $2; found = 1 }'
}

base_version() {
  local version
  version=$(crate_version < Cargo.toml)
  is_tag "v$version" || die "Cargo.toml has no plain version"
  echo "$version"
}

# Upstream's stable versions, one a line. Prereleases and odd names are left out.
stable_versions() {
  local listing ref
  listing=$(git ls-remote --tags "$UPSTREAM_URL") || die "could not list upstream's tags"
  while IFS=$'\t' read -r _ ref; do
    ref=${ref#refs/tags/}
    if is_tag "$ref"; then echo "${ref#v}"; fi
  done <<< "$listing"
}

# ---- Text from upstream or from a test run ---------------------------------

# Plain printable ASCII without backticks, so it cannot leave a code block,
# name a person or make a link. $1 is the most lines kept.
plain() {
  tr -d '\r`' | tr '\t' ' ' | tr -c '\n -~' '?' | cut -c1-200 | awk -v most="$1" '
    NR <= most { print }
    END { if (NR > most) print "... and " NR - most " more" }'
}

block() {
  echo '```text'
  if [ -f "$1" ] && [ ! -L "$1" ]; then plain "$2" < "$1"; fi
  echo '```'
}

# The bold first sentences of upstream's written notes for $1 < version <= $2.
whats_new() {
  local file version
  git ls-tree --name-only "$3" packaging/release-notes/ | while read -r file; do
    version=${file#packaging/release-notes/v}
    version=${version%.md}
    is_tag "v$version" || continue
    newer "$version" "$1" || continue
    if newer "$version" "$2"; then continue; fi
    echo "$version"
  done | sort -t. -k1,1n -k2,2n -k3,3n | while read -r version; do
    echo "$version"
    git show "$3:packaging/release-notes/v$version.md" |
      sed -n 's/^- \*\*\([^*]*\)\*\*.*/  - \1/p'
  done
}

# ---- What was already said on GitHub ---------------------------------------

# The notes this workflow wrote earlier: number, state, whether it is a pull
# request, and the first line, which says the version, the commit of main and
# the result. Only the bot's own count: anyone may open an issue here.
earlier_notes() {
  gh api --paginate "repos/$REPO/issues?state=all&per_page=100" --jq \
    '.[] | select(.user.login == "github-actions[bot]") | [.number, .state, (.pull_request != null), (.body // "" | split("\n")[0])] | @tsv'
}

MARKER='^<!-- follow-upstream ([0-9.]+) ([0-9a-f]{40}) ([a-z]+) -->'

# Was version $1 already tried on commit $2, or closed by a person?
already_said() {
  local notes number state pull line open='' same='' closed=''
  notes=$(earlier_notes) || die "could not read the earlier notes"
  while IFS=$'\t' read -r number state pull line; do
    [[ $line =~ $MARKER ]] && [ "${BASH_REMATCH[1]}" = "$1" ] || continue
    if [ "$state" = open ]; then
      open=$number
      # A run that broke off for another reason is tried again.
      if [ "${BASH_REMATCH[2]}" = "$2" ] && [ "${BASH_REMATCH[3]}" != unclear ]; then same=$number; fi
    else
      closed=$number
    fi
  done <<< "$notes"
  if [ -n "$same" ]; then echo "$1 is already described in #$same" >&2; return 0; fi
  if [ -z "$open" ] && [ -n "$closed" ]; then echo "#$closed about $1 was closed" >&2; return 0; fi
  return 1
}

# ---- Commands --------------------------------------------------------------

cmd_find() {
  local base newest version versions
  base=$(base_version)
  versions=$(stable_versions)
  newest=$base
  while read -r version; do
    if [ -n "$version" ] && newer "$version" "$newest"; then newest=$version; fi
  done <<< "$versions"
  if [ "$newest" = "$base" ]; then
    echo "Nothing newer than $base" >&2
    newest=''
  # A run started by hand always tries again.
  elif [ -n "${GH_TOKEN:-}" ] && [ "${GITHUB_EVENT_NAME:-}" != workflow_dispatch ] &&
    already_said "$newest" "$(git rev-parse HEAD)"; then
    newest=''
  fi
  output base "$base"
  output new "$newest"
}

clash() {
  output status clash
  echo "Version $1 clashes with this build in:" >&2
  plain 100 < "$OUT/clashes.txt" >&2
}

cmd_take() {
  local base new head old_ref=refs/follow-upstream/old new_ref=refs/follow-upstream/new file
  # shellcheck disable=SC2064
  trap "git update-ref -d $old_ref; git update-ref -d $new_ref" EXIT
  local -a depth=()
  [ -z "$(git status --porcelain --untracked-files=no)" ] || die "this checkout has changes; commit them first"
  cd "$(git rev-parse --show-toplevel)"
  base=$(base_version)
  new=${1:-$(GITHUB_OUTPUT='' GH_TOKEN='' cmd_find | sed -n 's/^new=//p')}
  if [ -z "$new" ]; then output status none; return; fi
  is_tag "v$new" || die "not a stable version"
  newer "$new" "$base" || die "$new is not newer than $base"
  head=$(git rev-parse HEAD)

  rm -rf "$OUT"
  mkdir -p "$OUT"
  # Never make a full clone shallow.
  if [ "$(git rev-parse --is-shallow-repository)" = true ]; then depth=(--depth=1); fi
  git fetch --quiet --no-tags ${depth[@]+"${depth[@]}"} "$UPSTREAM_URL" \
    "+refs/tags/v$base:$old_ref" "+refs/tags/v$new:$new_ref" ||
    die "upstream does not have both v$base and v$new"

  # Workflows decide what may write to this repository, so upstream's changes
  # to .github/ are only listed. A workflow may not push them either.
  git diff --name-status --no-renames "$old_ref" "$new_ref" -- ':(icase).github' > "$OUT/left-out.txt"
  whats_new "$base" "$new" "$new_ref" > "$OUT/whats-new.txt"
  git diff --binary --no-ext-diff --no-textconv --src-prefix=a/ --dst-prefix=b/ \
    "$old_ref" "$new_ref" -- . ':(exclude,icase).github' > "$OUT/upstream.patch"

  output base "$base"
  output new "$new"
  output commit "$head"
  if ! git apply -3 --whitespace=nowarn "$OUT/upstream.patch" 2> "$OUT/apply.log"; then
    git -c core.quotePath=false diff --name-only --diff-filter=U > "$OUT/clashes.txt"
    if [ ! -s "$OUT/clashes.txt" ]; then
      # Git changed nothing, for example because this build removed a file.
      sed -n 's/^error: //p' "$OUT/apply.log" > "$OUT/clashes.txt"
    fi
    clash "$new"
    return
  fi
  if [ "$(git show :Cargo.toml | crate_version)" != "$new" ]; then
    echo "Cargo.toml: the version is not $new" > "$OUT/clashes.txt"
    clash "$new"
    return
  fi

  # The version this build says it is based on.
  : > "$OUT/reminders.txt"
  for file in README.md CUSTOM_BUILD.md; do
    if [ -f "$file" ] && [ ! -L "$file" ]; then
      sed -i -b "s/\\(based on \\(\\[Spotifast \\)\\{0,1\\}\\)${base//./\\.}\\([^0-9]\\|\$\\)/\\1$new\\3/" "$file"
      git add -- "$file" 2>/dev/null
    fi
    if ! git grep --cached -qE "based on (\\[Spotifast )?${new//./\\.}([^0-9]|\$)" -- "$file"; then
      echo "$file does not say it is based on $new" >> "$OUT/reminders.txt"
    fi
  done

  git diff --cached --quiet "$head" -- ':(icase).github' || die ".github/ was changed"
  git diff --cached --binary --full-index --no-ext-diff --no-textconv \
    --src-prefix=a/ --dst-prefix=b/ "$head" > "$OUT/update.patch"
  output tree "$(git write-tree)"
  output patch "$(sha256sum < "$OUT/update.patch" | cut -d' ' -f1)"
  output status clean
}

# Checks the values one job hands to another.
need_values() {
  is_tag "v${BASE:-}" || die "BASE is not a version"
  is_tag "v${NEW:-}" || die "NEW is not a version"
  [[ ${COMMIT:-} =~ ^[0-9a-f]{40}$ ]] || die "COMMIT is not a commit"
}

# The tree that update.patch makes of COMMIT. It has to be the one `take`
# made: another job of the run could have replaced the file.
update_tree() {
  local index=$OUT/index tree
  [[ ${TREE:-} =~ ^[0-9a-f]{40}$ ]] || die "TREE is not a tree"
  [ "$(sha256sum < "$OUT/update.patch" | cut -d' ' -f1)" = "${PATCH:-}" ] || die "the patch is not the one that was made"
  rm -f "$index"
  GIT_INDEX_FILE=$index git read-tree "$COMMIT"
  GIT_INDEX_FILE=$index git apply --cached --whitespace=nowarn "$OUT/update.patch"
  tree=$(GIT_INDEX_FILE=$index git write-tree)
  rm -f "$index"
  [ "$tree" = "$TREE" ] || die "the patch does not give the tree that was made"
  git diff --quiet "$COMMIT" "$tree" -- ':(icase).github' || die ".github/ was changed"
  echo "$tree"
}

cmd_apply() {
  need_values
  local tree
  tree=$(update_tree)
  git read-tree -m -u HEAD "$tree"
}

# Says `passed` only when the tests ran and all passed, `failed` when the code
# does not compile or a test failed, and `unclear` for anything else, such as
# a download that broke off.
cmd_tests() {
  local log=$OUT/tests.log failures=$OUT/failures.txt code=0 passed verdict
  mkdir -p "$OUT"
  "${CARGO:-cargo}" test --locked --no-fail-fast --lib --bins --no-default-features \
    --features "$FEATURES" 2>&1 | tee "$log" || code=$?
  passed=$(awk '/^test result: / { for (i = 2; i <= NF; i++) if ($i ~ /^passed/) sum += $(i - 1) } END { print sum + 0 }' "$log")
  sed -n 's/^test \(.*\) \.\.\. FAILED.*/\1/p' "$log" > "$failures"
  if [ "$code" = 0 ] && [ "$passed" -gt 0 ] && [ ! -s "$failures" ]; then
    verdict=passed
  elif [ -s "$failures" ]; then
    verdict=failed
  elif grep -qE '^error: (could not compile|test failed)' "$log"; then
    verdict=failed
    grep -E '^error|^ +--> ' "$log" > "$failures" || true
  else
    verdict=unclear
    tail -n 20 "$log" > "$failures"
  fi
  output passed "$passed"
  output verdict "$verdict"
}

# The note for a result: ready, held, clash, failed or unclear.
note() {
  echo "<!-- follow-upstream $NEW $COMMIT $1 -->"
  echo "Spotifast $NEW is out. This build is based on $BASE. See [upstream's release notes]($UPSTREAM_PAGE/releases/tag/v$NEW)."
  echo
  case $1 in
    ready | held)
      echo "**It fits this build, and all $PASSED tests passed**, this build's own among them. Nothing is merged, published or installed. That is your decision."
      echo
      if [ "$1" = held ]; then
        echo "The branch \`$BRANCH\` has commits by someone else, so it was left as it is. Delete it to get a fresh one."
      else
        echo "- To take it: look through [the changes](https://github.com/$REPO/compare/main...$BRANCH?expand=1), then squash and merge. Keep \`[skip ci]\` in the message."
        echo "- To get a download: write its notes and push a \`custom-$NEW\` tag, as \`CUSTOM_BUILD.md\` says."
        echo "- To skip this version: close this. It will not come back unless you run the workflow by hand."
      fi
      echo
      echo "Try it before you rely on it. The tests cannot tell how the equalizer sounds, how the backgrounds look, or whether Spotify changed something on its side."
      if [ -s "$OUT/reminders.txt" ]; then
        echo; echo "Still to do by hand:"; echo; block "$OUT/reminders.txt" 10
      fi
      ;;
    clash)
      echo "**It does not fit yet, and nothing was changed.** Upstream and this build changed the same lines in:"
      echo
      block "$OUT/clashes.txt" 60
      echo
      echo "To fix it, run \`bash .github/scripts/follow-upstream.sh take $NEW\` in a clean checkout, sort out the marked places, run the tests and commit."
      ;;
    failed)
      echo "**It fits, but the tests found a problem, and nothing was changed.** What failed:"
      echo
      block "$RESULTS/failures.txt" 60
      ;;
    unclear)
      echo "**The tests did not finish, and nothing was changed.** This says nothing about the new version. It is tried again on the next day. The last lines:"
      echo
      block "$RESULTS/failures.txt" 20
      ;;
  esac
  echo
  echo "Tests: \`cargo test --locked --lib --bins --no-default-features --features $FEATURES\` on Windows. [Log of the run]($RUN_URL)."
  if [ -s "$OUT/whats-new.txt" ]; then
    echo; echo "## What is new"; echo; block "$OUT/whats-new.txt" 80
  fi
  if [ -s "$OUT/left-out.txt" ]; then
    echo; echo "## Left out"; echo
    echo "Upstream also changed these files in \`.github/\`. They are never taken in on their own, because they decide what may write to this repository:"
    echo; block "$OUT/left-out.txt" 40
  fi
}

# Pushes the tested tree as one commit on top of the commit it was tested on.
# Returns 3 when a person has worked on the branch.
push_branch() {
  local tree commit tip
  tree=$(update_tree)
  tip=$(git ls-remote origin "refs/heads/$BRANCH" | cut -f1)
  if [ -n "$tip" ]; then
    git fetch --quiet --no-tags --depth=1 origin "$tip"
    [ "$(git log -1 --format='%ae %ce' "$tip")" = "$BOT_EMAIL $BOT_EMAIL" ] || return 3
  fi
  commit=$(printf 'Take in Spotifast %s [skip ci]\n\nUpstream changes from v%s to v%s, without its .github/ folder.\n' "$NEW" "$BASE" "$NEW" |
    GIT_AUTHOR_NAME=$BOT_NAME GIT_AUTHOR_EMAIL=$BOT_EMAIL GIT_COMMITTER_NAME=$BOT_NAME GIT_COMMITTER_EMAIL=$BOT_EMAIL \
      git commit-tree "$tree" -p "$COMMIT")
  git push --quiet --force-with-lease="refs/heads/$BRANCH:$tip" origin "$commit:refs/heads/$BRANCH" ||
    die "could not push $BRANCH"
}

edit_note() { gh api -X PATCH "repos/$REPO/issues/$1" -f "title=$TITLE" -F "body=@$BODY" > /dev/null; }
close_note() { gh api -X PATCH "repos/$REPO/issues/$1" -f state=closed > /dev/null; }

cmd_publish() {
  need_values
  [[ ${REPO:-} =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || die "REPO is not a repository"
  RESULTS=${RESULTS:-$OUT}
  BRANCH=update/$NEW
  BODY=$OUT/note.md
  local result code notes number state pull line issue='' request='' old=''
  case ${STATUS:-}/${VERDICT:-} in
    clean/passed)
      [[ ${PASSED:-} =~ ^[1-9][0-9]*$ ]] || die "PASSED is not a number"
      result=ready ;;
    clean/failed) result=failed ;;
    clean/*) result=unclear ;;
    clash/*) result=clash ;;
    *) die "nothing to publish" ;;
  esac

  # One open note for a version. A version that fits replaces the older ones.
  notes=$(earlier_notes) || die "could not read the earlier notes"
  while IFS=$'\t' read -r number state pull line; do
    [ "$state" = open ] && [[ $line =~ $MARKER ]] || continue
    if [ "${BASH_REMATCH[1]}" != "$NEW" ]; then old+=" $number"
    elif [ "$pull" = true ]; then request=$number
    else issue=$number; fi
  done <<< "$notes"

  if [ "$result" = ready ]; then
    # Not inside `if`, which would switch off `set -e` in the function.
    set +e
    (set -e; push_branch)
    code=$?
    set -e
    if [ "$code" = 3 ]; then result=held; elif [ "$code" != 0 ]; then exit 1; fi
  fi
  case $result in
    ready | held) TITLE="Take in Spotifast $NEW [skip ci]" ;;
    clash) TITLE="Spotifast $NEW does not fit this build yet" ;;
    failed) TITLE="Spotifast $NEW breaks a test in this build" ;;
    unclear) TITLE="Spotifast $NEW could not be tested yet" ;;
  esac
  note "$result" > "$BODY"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then cat "$BODY" >> "$GITHUB_STEP_SUMMARY"; fi

  if [ -n "$request" ]; then
    edit_note "$request"
  elif [ "$result" = ready ] && gh pr create --repo "$REPO" --base main --head "$BRANCH" --title "$TITLE" --body-file "$BODY"; then
    if [ -n "$issue" ]; then close_note "$issue"; fi
  elif [ -n "$issue" ]; then
    edit_note "$issue"
  else
    # Also when Actions may not open pull requests here: the note has the link.
    gh issue create --repo "$REPO" --title "$TITLE" --body-file "$BODY"
  fi
  if [ "$result" = ready ]; then
    for number in $old; do close_note "$number"; done
  fi
}

case ${1:-} in
  find) cmd_find ;;
  take) cmd_take "${2:-}" ;;
  apply) cmd_apply ;;
  tests) cmd_tests ;;
  publish) cmd_publish ;;
  *) die "use find, take, apply, tests or publish" ;;
esac
