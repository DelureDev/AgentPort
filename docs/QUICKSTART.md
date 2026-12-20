# Start your first conversation

Use this page if an AI coding assistant sent you here. You will run a small Python
example, see folder suggestions for three invented filenames, then disconnect.
It never reads or moves files. You do not need to create an app first.

## Check your computer first

Use a desktop with internet access and a browser. Check architecture **before
installing anything**. Architecture means the processor type used by your runtime.

| System | Check in a terminal | Supported result |
| --- | --- | --- |
| Windows PowerShell | `[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture` | `X64` |
| macOS Terminal | `uname -m` and `sw_vers -productVersion` | `arm64` and macOS 11 or newer |
| Linux terminal | `uname -m` and `ldd --version` | `x86_64` or `aarch64`, glibc 2.35 or newer |

Windows ARM64, Intel Macs, 32-bit runtimes and Alpine/musl are unsupported in this
release. On Apple silicon use a native ARM64 terminal and Python, without Rosetta.
Linux needs a desktop browser and an unlocked Secret Service for saved sign-in.
Stop on an unsupported result and ask your assistant to check [platform support](GUIDE.md#install-the-sdk).

## Get Python and the example

Install native Python 3.13 from [Python's official downloads](https://www.python.org/downloads/).
Python 3.10 or newer is supported. Linux users can use their distribution's Python,
`venv` and pip packages. You need no Rust, Node.js or API key for this Python route.

Open PowerShell on Windows or Terminal on macOS/Linux. Check the version and runtime
architecture before continuing.

**Windows PowerShell**

```powershell
py -3.13 --version
py -3.13 -c "import platform, struct; print(platform.machine(), struct.calcsize('P') * 8)"
py -3.13 -m pip --version
```

**macOS or Linux**

```sh
python3 --version
python3 -c "import platform, struct; print(platform.machine(), struct.calcsize('P') * 8)"
python3 -m pip --version
```

Expect Python 3.10+ and `64` bits with a supported architecture from the table.
If a command is missing, finish installing Python and reopen your terminal.

[Download the current example ZIP](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip).
Extract it completely before running commands. The source folder should contain
`examples`, `scripts` and `docs`. Do not run inside the ZIP viewer. The source ZIP
contains example code, while the pinned SDK wheel is downloaded separately below.
The original v0.3.1 source ZIP predates this example.

To open the terminal in that folder, use one of these paths.

- **Windows** — In File Explorer, open the extracted `AgentPort-main` folder.
  Click the address bar, type `powershell`, then press Enter. A typical location is
  `C:\Users\YOUR_NAME\Downloads\AgentPort-main`.
- **macOS** — Open Terminal, type `cd ` with a trailing space, drag the extracted
  `AgentPort-main` folder from Finder into Terminal, then press Return. A typical
  location is `/Users/YOUR_NAME/Downloads/AgentPort-main`.
- **Linux** — Open the extracted `AgentPort-main` folder in your file manager and
  choose **Open in Terminal**, or run `cd ~/Downloads/AgentPort-main` if that is
  where you extracted it. A typical path is `/home/YOUR_NAME/Downloads/AgentPort-main`.

If extraction created another folder inside the first, open the inner folder that
contains `examples`. Paths shown above are examples, not text to paste unchanged.
Run `dir examples` on Windows or `ls examples` on macOS/Linux. You should see
`first_chat.py` and `requirements.txt`.

Git is optional. If you already use it, install it from [Git's official downloads](https://git-scm.com/downloads)
and use `git clone https://github.com/DelureDev/AgentPort.git` followed by
`cd AgentPort` instead of downloading the ZIP. Both routes use the repository root.

## Run the Python example

Continue at [Python setup and the first run](../examples/first-chat.md#python).
That section repeats the download and platform reminders so you can share it
directly. It creates a new virtual environment, a private package folder for this
example. You do not need to activate it or change PowerShell execution policy.

Read the consent notice before approving anything. Only `y` approves. Press Enter
or type `n` to decline safely. You can try the decline path without signing in or
sending a model request. Do not pipe input into the example.

Connecting uses your own eligible ChatGPT plan and gives the local app identity,
email when available and ongoing access. Before any model call it shows the exact
prompt and asks again. The three invented names go to OpenAI. Usage consumes plan
allowance and may use extra credits if enabled. Review [usage settings](https://chatgpt.com/settings/usage),
[privacy](FAQ.md#what-leaves-my-computer) and [disconnect guidance](../SECURITY.md#disconnect-and-recover).
Never paste passwords, codes, tokens or callback URLs into your terminal or assistant.

Success looks like three streamed folder suggestions followed by the terminal
prompt returning. Wording varies. See [the expected output](../examples/first-chat.md#what-to-expect).
Closing the terminal does not sign you out.

## Build your own app next

After the example works, ask your assistant to adapt it using [Install the SDK](GUIDE.md#install-the-sdk)
and [Build with an AI coding assistant](BUILD-WITH-AI.md). Start with synthetic data
and keep the separate approvals and disconnect control.

## Remove the example

Before deleting the virtual environment, disconnect the shared `first-chat-example`
profile from the same repository root and OS account.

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

Close the program. In your file manager delete only `.tmp/first-chat-venv` inside
this checkout to remove the Python installation. If you downloaded a separate copy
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
