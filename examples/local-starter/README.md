# Jarforge local starter

This is a small, dependency-free example for proving the managed Node.js toolchain and local full-stack development loop. It is not a production application or an autonomous agent. No account, API key, database, or external server is required.

After installing the Jarforge managed tools, run from this directory:

```bash
export PATH="${XDG_DATA_HOME:-$HOME/.local/share}/jarforge/toolchain/current/bin:$PATH"
npm test
npm start
```

Open the printed loopback URL. On a headless Linux device, use authorized SSH forwarding of the printed port; do not expose the development server directly to the internet. Ctrl+C stops it. For a disposable Git workspace, copy the example into an explicitly selected repository; the registry never clones or pushes on its own.
