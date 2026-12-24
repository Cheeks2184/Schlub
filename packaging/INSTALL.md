# Installing Schlub

Schlub is one program, `bin/schlub`. It drives a Chrome you install yourself and keeps everything it creates in a private temporary folder that it removes when it ends.

## 1. Install Chrome

On Ubuntu 24.04 or Debian, install Google Chrome from Google's signed repository:

```sh
curl -fsSL https://dl.google.com/linux/linux_signing_key.pub | sudo gpg --dearmor -o /usr/share/keyrings/google-chrome.gpg
echo "deb [arch=amd64 signed-by=/usr/share/keyrings/google-chrome.gpg] https://dl.google.com/linux/chrome/deb/ stable main" | sudo tee /etc/apt/sources.list.d/google-chrome.list
sudo apt-get update && sudo apt-get install -y google-chrome-stable
```

## 2. Install Schlub

```sh
tar -xzf schlub-*-linux.tar.gz
install -m 0755 schlub-*-linux/bin/schlub ~/.local/bin/schlub
schlub doctor
```

`schlub doctor` starts the browser once on a blank page with every site blocked, then says whether everything works and how to fix anything that does not. In a container, read the guide's section on containers first: the browser's sandbox needs user namespaces.

## 3. Use it

Schlub opens only the sites you allow. Sites on this machine need nothing else:

```sh
schlub run --json --allow-origin http://127.0.0.1:8400 < examples/job.json
```

- `examples/job.json`: one task for `schlub run --json`.
- `examples/stdio.jsonl`: the same steps over a held-open `schlub stdio` session.
- `examples/mcp.json`: an MCP client entry for `schlub mcp`.
- `examples/rust_client.rs`: the Rust client.

Sites beyond this machine need a host boundary, set up by root with `bin/schlub-boundary` (see `docs/s5.md#host-boundary` in the source). Without one, Schlub refuses them.

## Removing it

Delete `~/.local/bin/schlub` and, if you like, `~/.cache/schlub`. If a Schlub process was killed, `schlub cleanup` removes what it left in the temporary folder.

Schlub is MIT-licensed (`LICENSE`). Use it only with sites and data you control.
