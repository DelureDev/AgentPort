"""Suggest folders for three synthetic names using an installed AgentPort SDK."""
import asyncio
import sys
from agentport import AgentPort, AgentPortError

PROMPT = "Suggest a folder for each synthetic filename invoice-24.pdf, invoice-25.pdf, beach.jpg. Give one short line per filename. Do not access files or use tools."
NOTICE = """You need your own eligible ChatGPT plan. Workspace and regional restrictions apply.
Continue with ChatGPT in your browser at https://auth.openai.com. Check the name First folder suggestions.
Connecting grants this local app identity, email when available and ongoing access.
The prompt includes three invented filenames. The example never reads or moves those files.
Model use consumes plan allowance and may spend extra credits if enabled.
Review https://chatgpt.com/settings/usage and the linked privacy and revocation guidance in first-chat.md.
Never paste passwords, codes, tokens or callback URLs here.
Closing the client leaves sign-in active. Run again with --sign-out to disconnect."""

def consent(prompt):
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        return False
    try:
        return input(prompt + " [y/N] ").strip().lower() == "y"
    except (EOFError, KeyboardInterrupt):
        return False

async def main():
    if sys.argv[1:] not in ([], ["--sign-out"]):
        print("Usage python examples/first_chat.py [--sign-out]")
        return 2
    print(NOTICE)
    try:
        async with AgentPort("First folder suggestions", profile="first-chat-example") as client:
            if sys.argv[1:] == ["--sign-out"]:
                session = await client.sign_out()
                if session.get("warning"):
                    print(session["warning"])
                print("Session state", session["state"])
                return 0
            session = await client.get_session()
            if session.get("warning"):
                print(session["warning"])
            if session["state"] != "connected":
                if not consent("Open your browser and grant this app ongoing ChatGPT access?"):
                    print("Declined. No sign-in or model request made.")
                    return 0
                session = await client.sign_in()
                if session.get("warning"):
                    print(session["warning"])
            if session["state"] != "connected":
                print("Not connected", session["state"])
                return 1
            print("Request", PROMPT)
            if not consent("Send these synthetic names to OpenAI using plan allowance and possible extra credits?"):
                print("Declined. No model request made.")
                return 0
            client.on_text(lambda delta: print(delta, end="", flush=True))
            await client.chat(PROMPT)
            print()
            return 0
    except AgentPortError as error:
        print("AgentPort error", error.code, file=sys.stderr)
        return 1
    except Exception:
        print("Could not complete the example. Check your SDK installation and connection.", file=sys.stderr)
        return 1

if __name__ == "__main__":
    try:
        sys.exit(asyncio.run(main()))
    except KeyboardInterrupt:
        print("Cancelled.")
        sys.exit(130)
