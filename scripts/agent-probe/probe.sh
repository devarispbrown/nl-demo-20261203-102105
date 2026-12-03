#!/usr/bin/env bash
# Can this sandbox use the shared NativeLink cache? Tests one layer at a time
# so a failure says where it broke: DNS, TCP, proxy, TLS interception, mTLS,
# gRPC, and finally a Bazel build that reads and writes the cache.
#
# Inputs (environment):
#   PROBE_FORCE_PROXY=1                use the proxy path even if direct TCP works (testing)
#   NL_CACHE_HOST                      e.g. nativelink-shared-cache-dpb.fly.dev
#   NL_CACHE_PORT                      default 443 (the Fly app also serves 8443)
#   NL_CA_CRT, NL_CLIENT_CRT, NL_CLIENT_KEY              PEM text, or
#   NL_CA_CRT_B64, NL_CLIENT_CRT_B64, NL_CLIENT_KEY_B64  base64 of the PEM files
#   PROBE_SKIP_BAZEL=1                 network layers only
#   PROBE_OUT                          result file (default: probe-result.txt here)
#
# Output: one line per layer, PASS/FAIL/SKIP, then a verdict. Nothing secret
# is printed: only certificate subjects/issuers and status codes.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
host=${NL_CACHE_HOST:?set NL_CACHE_HOST}
port=${NL_CACHE_PORT:-443}
out=${PROBE_OUT:-$here/probe-result.txt}
work=$(mktemp -d)
creds="$work/creds"
mkdir -p "$creds"
chmod 700 "$creds"
: >"$out"

say() { printf '%s\n' "$*" | tee -a "$out"; }
result() { say "$(printf '[%-4s] %-22s %s' "$1" "$2" "$3")"; }

materialize() { # name pem-var b64-var
  local f="$creds/$1" pem="${!2:-}" b64="${!3:-}"
  if [[ -n "$pem" ]]; then printf '%s\n' "$pem" >"$f"
  elif [[ -n "$b64" ]]; then printf '%s' "$b64" | base64 -d >"$f" 2>/dev/null
  fi
  chmod 600 "$f" 2>/dev/null
  [[ -s "$f" ]]
}

say "agent-probe $(date -u +%FT%TZ) host=$host port=$port"
say "sandbox: $(uname -sm); user=$(id -un 2>/dev/null); hostname=$(hostname 2>/dev/null)"

# 0. credentials
missing=()
materialize ca.crt NL_CA_CRT NL_CA_CRT_B64 || missing+=(CA)
materialize client.crt NL_CLIENT_CRT NL_CLIENT_CRT_B64 || missing+=(client-cert)
materialize client.key NL_CLIENT_KEY NL_CLIENT_KEY_B64 || missing+=(client-key)
if ((${#missing[@]})); then
  result FAIL credentials "missing: ${missing[*]} (env vars not visible in this phase?)"
else
  result PASS credentials "client $(openssl x509 -in "$creds/client.crt" -noout -subject 2>/dev/null | sed 's/^subject=//'), expires $(openssl x509 -in "$creds/client.crt" -noout -enddate 2>/dev/null | sed 's/^notAfter=//')"
fi

# 1. proxy environment (names and proxy host only)
proxy=${HTTPS_PROXY:-${https_proxy:-${HTTP_PROXY:-${http_proxy:-}}}}
proxy_hostport=""
if [[ -n "$proxy" ]]; then
  proxy_hostport=$(python3 -c 'import sys,urllib.parse as u;p=u.urlparse(sys.argv[1] if "://" in sys.argv[1] else "http://"+sys.argv[1]);print(f"{p.hostname}:{p.port or 80}")' "$proxy")
  result INFO proxy "HTTPS/HTTP proxy set: $proxy_hostport; NO_PROXY=${NO_PROXY:-${no_proxy:-}}"
else
  result INFO proxy "no proxy variables set"
fi

# 2. DNS
if addrs=$(python3 -c 'import socket,sys;print(" ".join(sorted({a[4][0] for a in socket.getaddrinfo(sys.argv[1],443,proto=socket.IPPROTO_TCP)})))' "$host" 2>&1); then
  result PASS dns "$addrs"
else
  result FAIL dns "${addrs##*: }"
fi

# 3. direct TCP
direct=0
if msg=$(python3 -c 'import socket,sys,time;t=time.time();socket.create_connection((sys.argv[1],int(sys.argv[2])),timeout=8).close();print(f"{(time.time()-t)*1000:.1f} ms")' "$host" "$port" 2>&1); then
  direct=1; result PASS tcp-direct "connected in $msg"
  if [[ "${PROBE_FORCE_PROXY:-}" == "1" && -n "$proxy" ]]; then direct=0; result INFO tcp-direct "ignored (PROBE_FORCE_PROXY=1)"; fi
else
  result FAIL tcp-direct "${msg##*: }"
fi

# 4. CONNECT through proxy
via_proxy=0
if [[ -n "$proxy" ]]; then
  if msg=$(python3 - "$proxy" "$host" "$port" <<'PY' 2>&1
import socket, sys, urllib.parse as u
p = u.urlparse(sys.argv[1] if "://" in sys.argv[1] else "http://" + sys.argv[1])
s = socket.create_connection((p.hostname, p.port or 80), timeout=8)
s.sendall(f"CONNECT {sys.argv[2]}:{sys.argv[3]} HTTP/1.1\r\nHost: {sys.argv[2]}:{sys.argv[3]}\r\n\r\n".encode())
line = s.recv(4096).split(b"\r\n", 1)[0].decode(errors="replace")
print(line)
sys.exit(0 if " 200" in line else 1)
PY
  ); then via_proxy=1; result PASS tcp-via-proxy "$msg"; else result FAIL tcp-via-proxy "$msg"; fi
else
  result SKIP tcp-via-proxy "no proxy"
fi

# 5. Who presents the server certificate? A TLS-intercepting proxy shows its own issuer.
s_client_route=()
if ((direct == 0 && via_proxy == 1)); then s_client_route=(-proxy "$proxy_hostport"); fi
if ((direct == 1 || via_proxy == 1)); then
  tls=$(timeout 20 openssl s_client -connect "$host:$port" -servername "$host" "${s_client_route[@]}" \
    -CAfile "$creds/ca.crt" -cert "$creds/client.crt" -key "$creds/client.key" -alpn h2 </dev/null 2>&1)
  issuer=$(printf '%s\n' "$tls" | sed -n 's/^ *i:\(.*\)/\1/p' | head -1)
  verify=$(printf '%s\n' "$tls" | sed -n 's/^ *Verify return code: \(.*\)/\1/p' | tail -1)
  alpn=$(printf '%s\n' "$tls" | sed -n 's/^ALPN protocol: \(.*\)/\1/p' | head -1)
  if printf '%s' "$issuer" | grep -q 'nativelink-shared-cache'; then
    result PASS tls-end-to-end "issuer=$issuer; verify=$verify; alpn=${alpn:-none}"
  elif [[ -n "$issuer" ]]; then
    result FAIL tls-end-to-end "INTERCEPTED: issuer=$issuer (not the cache CA)"
  else
    result FAIL tls-end-to-end "no certificate seen: $(printf '%s\n' "$tls" | grep -iE 'error|errno|refused|timeout' | head -1)"
  fi
else
  result SKIP tls-end-to-end "no TCP path"
fi

# 6. Real gRPC call over mTLS: Capabilities/GetCapabilities with an empty request.
grpc_ok=0
if ((direct == 1 || via_proxy == 1)); then
  printf '\x00\x00\x00\x00\x00' >"$work/req.bin"
  curl_proxy=()
  ((direct == 1)) && curl_proxy=(--noproxy '*')
  hdrs=$(curl -sS --http2 --max-time 20 "${curl_proxy[@]}" \
    --cacert "$creds/ca.crt" --cert "$creds/client.crt" --key "$creds/client.key" \
    -H 'content-type: application/grpc' -H 'te: trailers' \
    --data-binary @"$work/req.bin" -o "$work/resp.bin" -D - \
    "https://$host:$port/build.bazel.remote.execution.v2.Capabilities/GetCapabilities" 2>&1)
  gs=$(printf '%s\n' "$hdrs" | tr -d '\r' | sed -n 's/^grpc-status: *//p' | tail -1)
  proto=$(printf '%s\n' "$hdrs" | head -1 | tr -d '\r')
  if [[ "$gs" == "0" ]]; then
    grpc_ok=1; result PASS grpc-mtls "GetCapabilities grpc-status=0 ($proto, $(wc -c <"$work/resp.bin" | tr -d ' ') bytes)"
  else
    result FAIL grpc-mtls "grpc-status=${gs:-none}; $(printf '%s\n' "$hdrs" | tr -d '\r' | grep -iE '^HTTP|curl:|grpc-message' | head -2 | tr '\n' ' ')"
  fi
else
  result SKIP grpc-mtls "no TCP path"
fi

# 7. Bazel build against the cache (two passes).
if [[ "${PROBE_SKIP_BAZEL:-}" == "1" ]]; then
  result SKIP bazel "PROBE_SKIP_BAZEL=1"
elif ((grpc_ok == 0)); then
  result SKIP bazel "gRPC layer failed"
else
  bz=$(command -v bazelisk || command -v bazel || true)
  if [[ -z "$bz" ]]; then
    arch=$(uname -m); [[ "$arch" == "x86_64" ]] && arch=amd64; [[ "$arch" == "aarch64" ]] && arch=arm64
    if curl -fsSL --max-time 60 -o "$work/bazelisk" \
      "https://github.com/bazelbuild/bazelisk/releases/download/v1.31.0/bazelisk-linux-$arch"; then
      chmod +x "$work/bazelisk"; bz="$work/bazelisk"
    fi
  fi
  if [[ -z "$bz" ]]; then
    result FAIL bazel "no bazel/bazelisk and download from github.com failed"
  else
    flags=(--remote_cache="grpcs://$host:$port" --tls_certificate="$creds/ca.crt"
      --tls_client_certificate="$creds/client.crt" --tls_client_key="$creds/client.key"
      --remote_timeout=60 --disk_cache=)
    route=direct
    if ((direct == 0 && via_proxy == 1)); then
      sock="$work/nl.sock"
      python3 "$here/relay.py" "$sock" "$host" "$port" "$proxy" 2>>"$work/relay.log" &
      relay_pid=$!
      sleep 1
      flags+=(--remote_proxy="unix:$sock")
      route="unix-socket relay via $proxy_hostport"
    fi
    cd "$here/ws"
    "$bz" shutdown >/dev/null 2>&1
    summary=()
    ok=1
    for pass in 1 2; do
      "$bz" clean >/dev/null 2>&1
      if "$bz" test //... "${flags[@]}" --build_event_json_file="$work/bep$pass.json" >"$work/bazel$pass.log" 2>&1; then
        counts=$(jq -r 'select(.buildMetrics) | .buildMetrics.actionSummary.runnerCount
          | (map({(.name): (.count|tonumber)}) | add) as $c
          | ([$c | to_entries[] | select(.key != "total" and .key != "internal") | .value] | add // 0) as $n
          | "\($c["remote cache hit"] // 0)/\($n)"' "$work/bep$pass.json" 2>/dev/null)
        summary+=("pass$pass hits=${counts:-?}")
      else
        ok=0
        summary+=("pass$pass FAILED: $(grep -E '^ERROR' "$work/bazel$pass.log" | head -1 | cut -c1-160)")
        break
      fi
    done
    [[ -n "${relay_pid:-}" ]] && kill "$relay_pid" 2>/dev/null
    if ((ok)); then result PASS bazel "$route; ${summary[*]}"; else result FAIL bazel "$route; ${summary[*]}"; fi
  fi
fi

say "result file: $out"
if grep -q '^\[FAIL' "$out"; then say "VERDICT: FAIL (see first FAIL line)"; exit 1; fi
say "VERDICT: PASS"
