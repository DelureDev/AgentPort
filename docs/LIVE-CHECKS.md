# Optional live checks

Release verification is offline and noninteractive by default:

```console
python scripts/check_live.py --packages out/local
```

`--offline` (alias `--simulate`) explicitly selects the same isolated synthetic checks. These use a fresh temporary profile and never open a browser or generate model responses. Wheels and SHA256SUMS are verified before installation in a temporary environment.

Account checks are optional and independent of release acceptance:

```console
python scripts/check_live.py --packages out/local --account-check
python scripts/check_live.py --packages out/local --connect
```

The first command checks an existing session and model catalog without generation or browser sign-in. If access is missing, it reports a skip. The second explicitly permits browser sign-in after interactive y/N consent. No magic words are required. Check the app name **AgentPort release check** in the OpenAI authorization page. The stable profile `release-check` is dedicated to these checks. Credentials are managed only by the AgentPort core vault, never by this script. A memory-only storage warning fails the protected-session check and signs out. Successful checks close the core process and retain the protected session for subsequent runs; expired or revoked access requires another explicit `--connect` invocation. Never paste passwords, tokens or authorization links into this CLI.

Generation is a separate user-operated option:

```console
python scripts/check_live.py --packages out/local --inference
python scripts/check_live.py --packages out/local --inference --ultra
```

These reuse the dedicated session. Add `--connect` if sign-in is also needed. Generation always requires informed interactive y/N consent, even with an existing session. The basic synthetic arithmetic, conversation and read-only tool checks use up to seven generation requests. Ultra adds parallel synthetic delegation and can use substantially more allowance, up to eleven total requests. Requests can consume your ChatGPT plan and extra credits if enabled. Review https://chatgpt.com/settings/usage first. Redirected stdin cannot authorize sign-in or generation. Declining skips the action. `--ultra` alone is rejected.

Disconnect the dedicated profile explicitly:

```console
python scripts/check_live.py --packages out/local --disconnect
```

You can also revoke AgentPort release check in ChatGPT settings. No private account values are printed. Account or generation skips are not evidence of a successful live check. The hidden `--installed` option is reserved for the verified-wheel subprocess.
