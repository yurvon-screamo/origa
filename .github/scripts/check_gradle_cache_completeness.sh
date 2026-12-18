#!/usr/bin/env bash
# Gradle cache completeness probe (uwuwu#2730).
#
# The restored Gradle cache must carry the lint-chain coordinates whose
# absence forced every Build Android onto the network (standing
# incomplete archive behind instance #2730). Version-agnostic on
# purpose: an AGP upgrade changes versions, not coordinates — the
# accepted blind spot is that a previous-version archive reads
# "complete" after an AGP bump (see the task plan).
#
# Usage:
#   check_gradle_cache_completeness.sh [--notice] [cache-root]
#
# Default mode prints each missing coordinate on its own line and
# exits 1 when any is missing (seed gate before save). --notice mode
# always exits 0 and reports via ::notice::/::warning:: (Build Android
# right after restore). cache-root defaults to ~/.gradle/caches.
set -u

notice=0
root=""
for arg in "$@"; do
	case "$arg" in
	--notice)
		notice=1
		;;
	-*)
		echo "::error::check_gradle_cache_completeness: unknown argument: $arg" >&2
		exit 2
		;;
	*)
		if [[ -n $root ]]; then
			echo "::error::check_gradle_cache_completeness: unexpected argument: $arg" >&2
			exit 2
		fi
		root="$arg"
		;;
	esac
done
root="${root:-$HOME/.gradle/caches}"

coordinates=(
	"com.android.tools.lint:lint-gradle"
	"org.codehaus.groovy:groovy"
	"com.google.errorprone:error_prone_annotations"
	"org.apache.httpcomponents:httpclient"
)

missing=()
for coord in "${coordinates[@]}"; do
	group="${coord%%:*}"
	artifact="${coord#*:}"
	artifact_dir="$root/modules-2/files-2.1/$group/$artifact"
	present=0
	if [[ -d $artifact_dir ]]; then
		for version_dir in "$artifact_dir"/*/; do
			if [[ -d $version_dir ]]; then
				present=1
				break
			fi
		done
	fi
	if [[ $present -eq 0 ]]; then
		missing+=("$coord")
	fi
done

if [[ $notice -eq 1 ]]; then
	if [[ ${#missing[@]} -eq 0 ]]; then
		echo "::notice::Gradle cache completeness probe: complete (${#coordinates[@]}/${#coordinates[@]} coordinates present)"
	else
		joined="$(
			IFS=,
			echo "${missing[*]}"
		)"
		echo "::warning::Gradle cache completeness probe: incomplete, missing: $joined"
	fi
	exit 0
fi

if [[ ${#missing[@]} -gt 0 ]]; then
	printf '%s\n' "${missing[@]}"
	exit 1
fi
exit 0
