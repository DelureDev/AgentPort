import { AgentPort, AgentPortError } from '@agentport/connector';
import { createInterface } from 'node:readline/promises';

const prompt = 'Suggest a folder for each synthetic filename invoice-24.pdf, invoice-25.pdf, beach.jpg. Give one short line per filename. Do not access files or use tools.';
console.log(`You need your own eligible ChatGPT plan. Workspace and regional restrictions apply.
Continue with ChatGPT in your browser at https://auth.openai.com. Check the name First folder suggestions.
Connecting grants this local app identity, email when available and ongoing access.
The prompt includes three invented filenames. The example never reads or moves those files.
Model use consumes plan allowance and may spend extra credits if enabled.
Review https://chatgpt.com/settings/usage and the linked privacy and revocation guidance in first-chat.md.
Never paste passwords, codes, tokens or callback URLs here.
Closing the client leaves sign-in active. Run again with --sign-out to disconnect.`);

async function consent(question: string) {
  if (!process.stdin.isTTY || !process.stdout.isTTY) return false;
  const terminal = createInterface({ input: process.stdin, output: process.stdout });
  try { return (await terminal.question(`${question} [y/N] `)).trim().toLowerCase() === 'y'; }
  catch { return false; }
  finally { terminal.close(); }
}

async function main() {
  const args = process.argv.slice(2);
  if (args.length > 1 || (args.length === 1 && args[0] !== '--sign-out')) {
    console.error('Usage node examples/first_chat.mts [--sign-out]');
    process.exitCode = 2;
    return;
  }
  const client = new AgentPort('First folder suggestions', { profile: 'first-chat-example' });
  try {
    if (args[0] === '--sign-out') {
      const session = await client.signOut();
      if (session.warning) console.log(session.warning);
      console.log('Session state', session.state);
      return;
    }
    let session = await client.getSession();
    if (session.warning) console.log(session.warning);
    if (session.state !== 'connected') {
      if (!await consent('Open your browser and grant this app ongoing ChatGPT access?')) {
        console.log('Declined. No sign-in or model request made.');
        return;
      }
      session = await client.signIn();
      if (session.warning) console.log(session.warning);
    }
    if (session.state !== 'connected') {
      console.log('Not connected', session.state);
      process.exitCode = 1;
      return;
    }
    console.log('Request', prompt);
    if (!await consent('Send these synthetic names to OpenAI using plan allowance and possible extra credits?')) {
      console.log('Declined. No model request made.');
      return;
    }
    await client.chat(prompt, { onText: delta => process.stdout.write(delta) });
    console.log();
  } finally { await client.close(); }
}
main().catch(error => {
  console.error(error instanceof AgentPortError ? `AgentPort error ${error.code}` : 'Could not complete the example. Check your SDK installation and connection.');
  process.exitCode = 1;
});
