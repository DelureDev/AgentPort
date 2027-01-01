# Optional account tests

[Release checks](RELEASE.md) use the offline path. They work with no profile, browser, model requests or prompts. Use a [verified wheel](SIGNING.md) in `out/packages`. For a trusted local build, add `--packages out/local` to any example.

```console
python scripts/check_live.py
```

The default, `--offline` and `--simulate` all run the same synthetic tests in a fresh temporary profile. The script compares the wheel with `SHA256SUMS` and installs it in an isolated environment. Verify the project signature separately for public downloads.

## Connect once

```console
python scripts/check_live.py --connect
```

If a session is missing, confirm the prompt at an interactive terminal and sign in through the browser. Check the name **AgentPort release check** on the OpenAI authorization page. Never paste credentials or authorization links into a terminal.

The core retains the dedicated `release-check` profile in its [protected store](AUTH.md) and checks that another process can reopen it. The script closes the client after each test. A memory-only storage warning causes sign-out and a failed storage check. A revoked or expired grant may require another explicit `--connect`.

## Check the connection

```console
python scripts/check_live.py --account-check
```

This reads the current catalog without generation or a browser login. It reports a skip when no session is available. A skip does not establish a successful account check.

## Test inference separately

```console
python scripts/check_live.py --inference
python scripts/check_live.py --inference --ultra
```

Choose one command. Both reuse the protected session and ask permission before generation. Add `--connect` to allow sign-in if needed. Redirected stdin cannot authorize login or inference. Review [usage settings](https://chatgpt.com/settings/usage) before authorizing a test.

The basic synthetic test uses up to seven generation requests for arithmetic, conversation and a read-only tool. The Ultra option also checks two concurrent specialists and their final answer, with up to eleven requests in total. Both can consume plan allowance and extra credits. The script omits model output and account details from the report.

## Voluntary 1.0 checks

With a 1.0 candidate wheel, choose the features to exercise explicitly:

```console
python scripts/check_live.py --inference --vision
python scripts/check_live.py --inference --web-search
python scripts/check_live.py --inference --agent-session
python scripts/check_live.py --inference --multimodal-session
```

These flags select only the named checks, replacing the basic arithmetic check for that invocation. They require `--inference`, cannot be combined with `--ultra` or `--offline`, and still require an affirmative interactive consent response before any generation. Add `--connect` only when sign-in is needed. The existing default/offline path uses the 0.8.1 operations and remains usable with an installed 0.8.1 wheel; new checks require the candidate SDK and core.

| Check | Maximum model requests | Synthetic input and verification |
| --- | ---: | --- |
| `--vision` | 1 | Generate a solid red 32 × 32 PNG in memory and verify the returned color. No user image is read. |
| `--web-search` | 1 | Search for the official Python website; require an observed completed search and an HTTPS citation on `python.org` or `www.python.org`. No returned page is opened by the script. |
| `--agent-session` | 4 | Create a persistent synthetic session, read a local constant once, close/open the session, and verify remembered arithmetic in a second turn. |
| `--multimodal-session` | 5 | Inspect the synthetic image, pass its text description as a session observation, and combine a required public search with the synthetic tool and subsequent memory check. |

Flags can be combined; the consent prompt adds their request bounds. Every request can consume ChatGPT plan allowance and extra credits if enabled. A bound counts model requests, not internal hosted-search actions or token charges. There are no automatic inference retries. The first visible model is selected; an unsupported model or account yields a failed check rather than a provider fallback.

Session checks allow only `local.lookup_sample`, a read-only handler returning the constant 173, and send an explicit stable `toolIdentity`. They create a fresh session and fresh turn IDs, then delete only that session in cleanup. A cleanup failure reports `agent_session_cleanup`; inspect the dedicated profile's session list and remove the synthetic check session explicitly. Existing sessions are not selected, modified or deleted. Close/open verifies the session lifecycle in the current core process; it does not establish crash recovery or process-restart durability. The multimodal check passes the image description as text, rather than claiming native image observations inside a session.

Reports contain pass/fail categories, never account information, generated answers, image Base64 or search URLs. Images are generated in memory; session text is subject to the candidate's protected persistent storage and session deletion contract. The tests do not establish remote deletion or privacy guarantees outside AgentPort's control.

The repository's automated tests use fake SDK clients and generated fixtures. They do **not** establish real subscription availability. Real Vision, Web Search, Agent Session and multimodal account checks are **Not run** until the owner runs the selected commands and records their results. CI and release automation must keep using the offline path.

## Disconnect

```console
python scripts/check_live.py --disconnect
```

This signs out the dedicated test profile. You can also revoke **AgentPort release check** in ChatGPT settings. For an automated [offline walkthrough](../examples/README.md#automated-check), no sign-in or disconnection is necessary.
