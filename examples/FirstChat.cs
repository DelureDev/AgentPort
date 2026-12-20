using AgentPort;

static bool Consent(string prompt)
{
    if (Console.IsInputRedirected || Console.IsOutputRedirected) return false;
    Console.Write($"{prompt} [y/N] ");
    return string.Equals(Console.ReadLine()?.Trim(), "y", StringComparison.OrdinalIgnoreCase);
}

Console.WriteLine("""
You need your own eligible ChatGPT plan. Workspace and regional restrictions apply.
Continue with ChatGPT in your browser at https://auth.openai.com. Check the name First folder suggestions.
Connecting grants this local app identity, email when available and ongoing access.
The prompt includes three invented filenames. The example never reads or moves those files.
Model use consumes plan allowance and may spend extra credits if enabled.
Review https://chatgpt.com/settings/usage and the linked privacy and revocation guidance in first-chat.md.
Never paste passwords, codes, tokens or callback URLs here.
Closing the client leaves sign-in active. Run again with --sign-out to disconnect.
""");
if (args.Length > 1 || (args.Length == 1 && args[0] != "--sign-out"))
{
    Console.Error.WriteLine("Usage dotnet run --project examples/FirstChat.csproj --no-restore -- [--sign-out]");
    return 2;
}
try
{
    await using var client = new AgentPortClient("First folder suggestions", "first-chat-example");
    if (args.Length == 1)
    {
        var signedOut = await client.SignOutAsync();
        if (signedOut?["warning"] is { } signOutWarning) Console.WriteLine(signOutWarning);
        Console.WriteLine($"Session state {signedOut?["state"]}");
        return 0;
    }
    var session = await client.GetSessionAsync();
    if (session?["warning"] is { } warning) Console.WriteLine(warning);
    if (session?["state"]?.GetValue<string>() != "connected")
    {
        if (!Consent("Open your browser and grant this app ongoing ChatGPT access?"))
        {
            Console.WriteLine("Declined. No sign-in or model request made.");
            return 0;
        }
        session = await client.SignInAsync();
        if (session?["warning"] is { } loginWarning) Console.WriteLine(loginWarning);
    }
    if (session?["state"]?.GetValue<string>() != "connected")
    {
        Console.WriteLine($"Not connected {session?["state"]}");
        return 1;
    }
    const string prompt = "Suggest a folder for each synthetic filename invoice-24.pdf, invoice-25.pdf, beach.jpg. Give one short line per filename. Do not access files or use tools.";
    Console.WriteLine($"Request {prompt}");
    if (!Consent("Send these synthetic names to OpenAI using plan allowance and possible extra credits?"))
    {
        Console.WriteLine("Declined. No model request made.");
        return 0;
    }
    client.OnText += delta => Console.Write(delta);
    await client.ChatAsync(prompt);
    Console.WriteLine();
    return 0;
}
catch (AgentPortException error)
{
    Console.Error.WriteLine($"AgentPort error {error.Code}");
    return 1;
}
catch (Exception)
{
    Console.Error.WriteLine("Could not complete the example. Check your SDK installation and connection.");
    return 1;
}
