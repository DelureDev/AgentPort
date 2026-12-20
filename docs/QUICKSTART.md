# Try AgentPort on your computer

You will run a small program in a terminal, the window where you type commands. **Start without signing in.** Ask a sample inventory tool how many pencils it has. Then, if you want, connect ChatGPT for a separate folder suggestion example.

[Watch the 31-second example (MP4)](https://github.com/DelureDev/AgentPort/raw/refs/heads/main/docs/assets/try-offline.mp4) · [Read the transcript](../examples/README.md#recording-transcript) · [Build with AI instead](BUILD-WITH-AI.md) · [Remove the example](#remove-the-example)

## Check your computer first

Open **PowerShell** from the Windows Start menu, or **Terminal** from your Mac or Linux app list. Run the check for your system. You can paste each command and press Enter. None of these checks installs software.

| System | Check in your terminal | Supported result |
| --- | --- | --- |
| Windows | `[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture` | `X64` |
| macOS | `uname -m` and `sw_vers -productVersion` | `arm64` and macOS 11 or newer |
| Linux | `uname -m` and `ldd --version` | `x86_64` or `aarch64`, glibc 2.35 or newer |

If the result differs, check [platform support](GUIDE.md#install-the-sdk) before continuing. Windows ARM64, Intel Macs, 32-bit runtimes and Alpine/musl are outside this release. On Apple silicon use native ARM64 software. Internet access is needed for downloads. The optional ChatGPT step needs a browser and an eligible account.

## Get Python and the example

Choose your system. Use a native 64-bit Python 3.10 or newer. The Windows commands below use Python 3.13. This path requires no Node.js, Rust compiler or API key.

### Windows

1. In PowerShell, run `py -3.13 --version` and `py -3.13 -m pip --version`. If either fails, [install Python 3.13 for Windows x64](https://www.python.org/downloads/windows/) with the launcher and pip. Reopen PowerShell and repeat the checks.
2. [Download the project ZIP](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip), right-click it and select **Extract All**. Open the extracted folder that contains `examples` and `scripts`. It may be one level inside `AgentPort-main`.
3. Click the File Explorer address bar, type `powershell` and press Enter. Run `dir examples`. You should see `try_offline.py` and `requirements.txt`. [Continue to installation](#install-and-run-offline).

### macOS

1. In Terminal, run `python3 --version` and `python3 -m pip --version`. If needed, [install Python for macOS](https://www.python.org/downloads/macos/) and reopen Terminal. Run `python3 -c "import platform; print(platform.machine())"` and look for `arm64`.
2. [Download the project ZIP](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip). Double-click it in Finder if it is still compressed. Open the folder containing `examples` and `scripts`.
3. In Terminal, type `cd` followed by a space. Drag that folder into Terminal and press Return. Run `ls examples`. You should see `try_offline.py` and `requirements.txt`. [Continue to installation](#install-and-run-offline).

### Linux

1. In Terminal, run `python3 --version` and `python3 -m pip --version`. If needed, use your distribution's software manager to install Python 3, pip and the venv module. On Ubuntu the packages are `python3`, `python3-pip` and `python3-venv`.
2. [Download the project ZIP](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip) and extract it. Open the folder containing `examples` and `scripts`. Choose **Open in Terminal**, or use `cd ~/Downloads/AgentPort-main` if you extracted it there.
3. Run `ls examples`. You should see `try_offline.py` and `requirements.txt`. An unlocked Secret Service is needed to save a ChatGPT session on Linux.

## Install and run offline

Use a fresh copy. The ZIP contains the examples. The next steps create a private Python environment inside `.tmp/first-chat-venv` and install AgentPort there, including its local executable. If that folder already exists, use a fresh extraction. You do not need to activate the environment or change system settings.

**What gets checked?** pip checks the download against the exact hash in [requirements.txt](../examples/requirements.txt). You still need to trust the checkout and publisher. For an independent check of the project signature, see [Verify downloads](SIGNING.md). Stop on an error or mismatch.

Run each line in order. **Use only the block for your system.** The last line launches the [included program](../examples/try_offline.py) and [sample tool](../examples/mcp_inventory.py) locally. Neither needs a ChatGPT account.

**Windows PowerShell**

```powershell
py -3.13 -m venv .tmp/first-chat-venv
.\.tmp\first-chat-venv\Scripts\python.exe -m pip install --no-deps -r examples/requirements.txt
.\.tmp\first-chat-venv\Scripts\python.exe examples/try_offline.py
```

**macOS or Linux**

```sh
python3 -m venv .tmp/first-chat-venv
.tmp/first-chat-venv/bin/python -m pip install --no-deps -r examples/requirements.txt
.tmp/first-chat-venv/bin/python examples/try_offline.py
```

Look for `Successfully installed agentport-0.3.1` and then `Signed out. No ChatGPT requests.`

1. Type `pencil` and press Enter. Type `n` when asked. You should see `Declined. The tool did not run.`
2. Type `pencil` again. This time type `y` and press Enter. Expect `In stock: 12 pencils.`
3. At the next item prompt, press Enter to disconnect. The tool is closed. No ChatGPT credits were used.

## Optional first ChatGPT request

Check [plan access](../README.md#will-my-plan-work), [what leaves your computer](FAQ.md#what-leaves-my-computer) and [usage settings](https://chatgpt.com/settings/usage). The separate example below sends three invented filenames and instructions to OpenAI only if you approve. A model request uses plan allowance and can spend extra credits if enabled.

From the same folder and environment run **one** command.

**Windows PowerShell**

```powershell
.\.tmp\first-chat-venv\Scripts\python.exe examples/first_chat.py
```

**macOS or Linux**

```sh
.tmp/first-chat-venv/bin/python examples/first_chat.py
```

1. Read the notice. Enter or `n` declines. Only `y` approves. If you connect, check `auth.openai.com`, the name **First folder suggestions**, your account and workspace. The app requests identity, email when available and ongoing access. Never paste passwords, codes or callback links into the terminal or assistant.
2. Return to the program. A previous connection can skip the sign-in step. Review the prompt, then approve or decline the request separately.
3. If approved, expect [three folder suggestions](../examples/first-chat.md#what-to-expect) in your terminal. No files move. Closing the terminal can leave you signed in.

## Build your own app next

[Give a coding assistant your idea](BUILD-WITH-AI.md#start-with-an-empty-folder) or [install AgentPort in an existing project](GUIDE.md#install-the-sdk). To try another language, choose [JavaScript](../examples/first-chat.md#javascript), [TypeScript](../examples/first-chat.md#typescript) or [C#](../examples/first-chat.md#c).

## Remove the example

**Only tried the offline tool?** Press Enter at the item prompt, then skip to the file cleanup below. There is no account to disconnect.

**Used the ChatGPT example?** Before deleting its environment, disconnect the shared `first-chat-example` profile from the same folder and OS account.

**Windows PowerShell**

```powershell
.\.tmp\first-chat-venv\Scripts\python.exe examples/first_chat.py --sign-out
```

**macOS or Linux**

```sh
.tmp/first-chat-venv/bin/python examples/first_chat.py --sign-out
```

Expect `Session state signed-out`. Inspect any warning, which may mean remote
revocation is unconfirmed. Reopen the example and press Enter at the sign-in
question. Expect `Declined. No sign-in or model request made.` This checks that the
example no longer uses a saved connection without sending a model request.
If needed, disconnect **First folder suggestions** in ChatGPT settings using the
[recovery steps](../SECURITY.md#disconnect-and-recover).

**File cleanup.** Close the program. In your file manager delete only `.tmp/first-chat-venv` inside
this checkout to remove the example environment. Your system Python stays installed. If you downloaded a separate copy
solely for this trial, you may delete that extracted folder after saving any work.
Do not delete a checkout that contains your app or other work. Other language
installations have [their own cleanup steps](../examples/first-chat.md#remove-local-example-files).

Sign-out removes the local grant and clears notes for this profile, and attempts
remote revocation. Registration, account binding, protected key and profile files
may remain. Do not delete the whole AgentPort data directory or clear your OS
credential store, which could affect other apps or profiles. Deleting the example
does not erase data already sent to OpenAI. All four language examples share this
profile, so signing it out disconnects all four.

## If something goes wrong

- **File not found** — Check that `examples/first_chat.py` exists from your current
  terminal folder. Extract the ZIP and open the repository root again.
- **Python or pip missing** — Install native Python, reopen the terminal and repeat
  the version checks. On Linux install your distribution's `python3-venv` and pip
  packages if needed. Avoid `sudo pip` and global package installation.
- **No compatible wheel or no module named agentport** — Check OS, architecture,
  Python version and the virtual environment path. Use the environment's Python
  for both installation and execution. Do not build from source as a quick fix.
- **Hash mismatch or download failure** — Stop. Retry a network failure only after
  checking connectivity. For a hash mismatch use a fresh trusted checkout and ask
  for help. Never remove the hash requirement.
- **Not connected, browser error or storage warning** — Check your own plan,
  workspace and region eligibility, desktop browser and Linux Secret Service.
  Read [safe error codes](FAQ.md#troubleshooting). Share only the safe code and OS,
  never account details, profiles, credentials or browser callback URLs.
