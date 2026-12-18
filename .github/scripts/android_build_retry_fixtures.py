"""Self-test fixtures for ``android_build_retry.py`` (split out in
uwuwu#2730 review round 1 to keep the wrapper file's complexity at
its pre-change baseline).

Verbatim classifier fixtures: the #2670 one-line 429 pairs and the
#2730 summary-form blocks from the failed attempt-1 log of run
49864568003 (job 153667571639), plus the negative cases around the
summary contract. Importing this module has no side effects beyond
building the fixture lists.
"""

from __future__ import annotations

from android_build_retry_summary import SummaryTransient


MAVEN2 = "https://repo.maven.apache.org/maven2"


def _pair(url: str, code: int, reason: str = "Too Many Requests") -> list[str]:
    return [
        f"Could not GET '{url}'.",
        f"Received status code {code} from server: {reason}",
    ]


# Verbatim lines from the failed attempt-1 log of instance #2670
# (job 153435548282): Gradle prints request and status on ONE line.
VERBATIM_2670 = [
    "> Could not GET 'https://repo.maven.apache.org/maven2/org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom'. Received status code 429 from server: Too Many Requests",
    "> Could not GET 'https://repo.maven.apache.org/maven2/com/google/errorprone/error_prone_annotations/2.28.0/error_prone_annotations-2.28.0.pom'. Received status code 429 from server: Too Many Requests",
    "> Could not GET 'https://repo.maven.apache.org/maven2/org/apache/httpcomponents/httpclient/4.5.6/httpclient-4.5.6.pom'. Received status code 429 from server: Too Many Requests",
]


GOOGLE2 = "https://dl.google.com/dl/android/maven2"


def _summary_block(coord: str, searched: list[str], required_by: str) -> list[str]:
    path = "/".join(
        [
            coord.split(":")[0].replace(".", "/"),
            coord.split(":")[1],
            coord.split(":")[2],
        ]
    )
    lines = [
        f"   > Could not find {coord}.",
        "     Searched in the following locations:",
    ]
    lines += [
        f"       - {base}/{path}/{coord.split(':')[1]}-{coord.split(':')[2]}.pom"
        for base in searched
    ]
    lines += ["     Required by:", f"         {required_by}"]
    return lines


# Verbatim summary-form blocks from the failed attempt-1 log of instance
# #2730 (run 49864568003, job 153667571639): repositories read the lint
# chain as missing, so no GET/status pair exists anywhere in the log.
_GROOVY_2730 = "org.codehaus.groovy:groovy:3.0.22"
_EP_2730 = "com.google.errorprone:error_prone_annotations:2.28.0"
VERBATIM_2730 = (
    _summary_block(
        _GROOVY_2730,
        [GOOGLE2, MAVEN2],
        "project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0",
    )
    + _summary_block(
        _EP_2730,
        [GOOGLE2, MAVEN2],
        "project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0 > com.android.tools:common:31.11.0 > com.google.guava:guava:33.3.1-jre",
    )
    + _summary_block(
        _EP_2730,
        [GOOGLE2, MAVEN2],
        "project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0 > com.android.tools.lint:lint:31.11.0 > com.android.tools.lint:lint-checks:31.11.0 > com.google.code.gson:gson:2.11.0",
    )
    + _summary_block(
        "org.apache.httpcomponents:httpclient:4.5.6",
        [GOOGLE2, MAVEN2],
        "project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0 > com.android.tools.lint:lint:31.11.0 > com.android.tools:sdklib:31.11.0 > org.apache.httpcomponents:httpmime:4.5.6",
    )
)


def _classifier_cases() -> list[
    tuple[str, list[str], tuple[int, str] | SummaryTransient | None]
]:
    host = "repo.maven.apache.org"
    groovy = _pair(f"{MAVEN2}/org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom", 429)
    filler = ["> Task :tauri-plugin-deep-link:extractReleaseAnnotations"]
    groovy_path = "org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom"
    return [
        ("#2670 groovy 429 verbatim one-line", [VERBATIM_2670[0]], (429, host)),
        (
            "#2670 error_prone_annotations 429 verbatim one-line",
            [VERBATIM_2670[1]],
            (429, host),
        ),
        ("#2670 httpclient 429 verbatim one-line", [VERBATIM_2670[2]], (429, host)),
        (
            "same-line 404 pair is permanent",
            [
                f"> Could not GET '{MAVEN2}/org/example/gone/1.0/gone-1.0.pom'. "
                "Received status code 404 from server: Not Found"
            ],
            None,
        ),
        (
            "synthetic 503 maven central",
            _pair(
                f"{MAVEN2}/org/example/lib/1.0/lib-1.0.pom", 503, "Service Unavailable"
            ),
            (503, host),
        ),
        (
            "synthetic 429 plugins.gradle.org",
            _pair(
                "https://plugins.gradle.org/m2/org/example/plugin/1.0/plugin-1.0.pom",
                429,
            ),
            (429, "plugins.gradle.org"),
        ),
        (
            "HEAD 500 dl.google.com",
            [
                "Could not HEAD 'https://dl.google.com/android/repository/addons_list-5.xml'.",
                "Received status code 500 from server: Internal Server Error",
            ],
            (500, "dl.google.com"),
        ),
        (
            "window boundary: status on the 5th line after the request",
            [groovy[0]] + filler * 4 + [groovy[1]],
            (429, host),
        ),
        (
            "kotlin compile error with 429 in the line number",
            ["e: file:///app/src/main/java/Main.kt:429:12 Unresolved reference: foo"],
            None,
        ),
        (
            "404 pair is permanent",
            _pair(f"{MAVEN2}/org/example/gone/1.0/gone-1.0.pom", 404, "Not Found"),
            None,
        ),
        (
            "403 pair is permanent",
            _pair(f"{MAVEN2}/org/example/forbidden/1.0/x.pom", 403, "Forbidden"),
            None,
        ),
        (
            "401 pair is permanent",
            _pair(f"{MAVEN2}/org/example/unauth/1.0/x.pom", 401, "Unauthorized"),
            None,
        ),
        ("429 status without a preceding request", filler + [groovy[1]], None),
        (
            "window boundary: status on the 6th line after the request",
            [groovy[0]] + filler * 5 + [groovy[1]],
            None,
        ),
        (
            "429 from a host outside the allowlist",
            _pair("https://maven.example.com/m2/org/example/lib/1.0/lib-1.0.pom", 429),
            None,
        ),
        (
            "second pair wins after a permanent first pair",
            _pair(f"{MAVEN2}/org/example/gone/1.0/gone-1.0.pom", 404, "Not Found")
            + groovy,
            (429, host),
        ),
        (
            "#2730 all four summary blocks verbatim fragment",
            VERBATIM_2730,
            SummaryTransient("dl.google.com", _GROOVY_2730),
        ),
        (
            "#2730 groovy summary block alone",
            _summary_block(_GROOVY_2730, [GOOGLE2, MAVEN2], "project > lint-gradle"),
            SummaryTransient("dl.google.com", _GROOVY_2730),
        ),
        (
            "#2730 first error_prone summary block alone",
            _summary_block(_EP_2730, [GOOGLE2, MAVEN2], "project > guava"),
            SummaryTransient("dl.google.com", _EP_2730),
        ),
        (
            "#2730 second error_prone summary block alone",
            _summary_block(_EP_2730, [GOOGLE2, MAVEN2], "project > gson"),
            SummaryTransient("dl.google.com", _EP_2730),
        ),
        (
            "#2730 httpclient summary block alone",
            _summary_block(
                "org.apache.httpcomponents:httpclient:4.5.6",
                [GOOGLE2, MAVEN2],
                "project > httpmime",
            ),
            SummaryTransient(
                "dl.google.com", "org.apache.httpcomponents:httpclient:4.5.6"
            ),
        ),
        (
            "summary without the searched-locations header",
            [
                f"   > Could not find {_GROOVY_2730}.",
                f"       - {MAVEN2}/{groovy_path}",
            ],
            None,
        ),
        (
            "summary URL only on a host outside the allowlist",
            _summary_block(
                _GROOVY_2730, ["https://maven.example.com/m2"], "project > x"
            ),
            None,
        ),
        (
            "summary URL carries a foreign coordinate",
            [
                f"   > Could not find {_GROOVY_2730}.",
                "     Searched in the following locations:",
                f"       - {MAVEN2}/org/example/other-lib/9.9/other-lib-9.9.pom",
                "     Required by:",
                "         project > x",
            ],
            None,
        ),
        (
            "summary URL only after the Required by terminator",
            [
                f"   > Could not find {_GROOVY_2730}.",
                "     Searched in the following locations:",
                "     Required by:",
                f"       - {MAVEN2}/{groovy_path}",
            ],
            None,
        ),
        (
            "searched-locations header without a preceding Could not find",
            [
                "     Searched in the following locations:",
                f"       - {MAVEN2}/{groovy_path}",
            ],
            None,
        ),
        (
            "artifact-file summary form is outside the contract",
            [
                f"   > Could not find groovy-3.0.22.jar ({_GROOVY_2730}).",
                "     Searched in the following locations:",
                f"       - {MAVEN2}/{groovy_path}",
            ],
            None,
        ),
    ]
