# agent-probe

Checks whether a sandbox (CI runner, Copilot cloud agent, Claude Code on the web, Codex cloud) can use the shared NativeLink cache. It tests one layer at a time: credentials, proxy, DNS, TCP, CONNECT through a proxy, who presents the TLS certificate (a TLS-intercepting proxy shows its own issuer), a real gRPC call over mTLS, and a two-pass Bazel build.

```sh
NL_CACHE_HOST=<host> NL_CA_CRT_B64=... NL_CLIENT_CRT_B64=... NL_CLIENT_KEY_B64=... scripts/agent-probe/probe.sh
```

Credentials may also be passed as PEM text in `NL_CA_CRT`, `NL_CLIENT_CRT`, `NL_CLIENT_KEY`. Nothing secret is printed.

Bazel 9.3.3's `--remote_proxy` accepts only a Unix socket ("Currently this flag can only be used to configure a Unix domain socket"). When direct TCP is blocked but an HTTP proxy allows CONNECT, the probe starts `relay.py`, which forwards Bazel's Unix socket through the proxy. TLS stays end to end.

Hosts a sandbox must reach for the Bazel layer: the cache host, `github.com` and `objects.githubusercontent.com` (bazelisk), `releases.bazel.build`, `bcr.bazel.build`, `static.rust-lang.org`.
