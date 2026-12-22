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

## Disconnect

```console
python scripts/check_live.py --disconnect
```

This signs out the dedicated test profile. You can also revoke **AgentPort release check** in ChatGPT settings. For an automated [offline walkthrough](../examples/README.md#automated-check), no sign-in or disconnection is necessary.
