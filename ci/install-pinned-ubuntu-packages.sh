#!/usr/bin/env bash
# Install only missing or mismatched Ubuntu packages, with bounded network waits.
set -euo pipefail

if (($# == 0)); then
  echo "usage: $0 package[=version] ..." >&2
  exit 2
fi

log_file="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/protoos-apt-package-setup.log"
: >"$log_file"
exec > >(tee -a "$log_file") 2>&1

declare -a package_names=()
needs_install=0
for specification in "$@"; do
  package="${specification%%=*}"
  package_names+=("$package")
  expected=""
  if [[ "$specification" == *=* ]]; then
    expected="${specification#*=}"
  fi
  installed="$(dpkg-query --show --showformat='${Version}' "$package" 2>/dev/null || true)"
  if [[ -z "$installed" || ( -n "$expected" && "$installed" != "$expected" ) ]]; then
    needs_install=1
    echo "Package needs installation/update: $specification (installed=${installed:-missing})"
  else
    echo "Package already satisfies request: $package $installed"
  fi
done

if ((needs_install)); then
  dns_ready=0
  for attempt in 1 2 3; do
    echo "Ubuntu mirror DNS preflight $attempt/3"
    resolved=0
    for host in azure.archive.ubuntu.com archive.ubuntu.com security.ubuntu.com; do
      if timeout --foreground 10s getent ahosts "$host" >/dev/null; then
        resolved=$((resolved + 1))
      fi
    done
    if ((resolved > 0)); then
      dns_ready=1
      break
    fi
    sleep 5
  done
  if ((dns_ready == 0)); then
    echo "No configured Ubuntu mirror hostname resolved after bounded preflight."
    cat /etc/resolv.conf || true
    for host in azure.archive.ubuntu.com archive.ubuntu.com security.ubuntu.com; do
      echo "DNS probe: $host"
      timeout --foreground 10s getent ahosts "$host" || true
    done
    exit 19
  fi

  apt_update_ok=0
  for attempt in 1 2; do
    echo "APT metadata attempt $attempt/2 (bounded to 180 seconds)"
    attempt_log="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/protoos-apt-update-${attempt}.log"
    if timeout --foreground 180s sudo apt-get \
      -o Acquire::Retries=1 -o Acquire::http::Timeout=15 -o Acquire::https::Timeout=15 \
      update 2>&1 | tee "$attempt_log" | tee -a "$log_file"; then
      if ! grep -Eiq 'Failed to fetch|Temporary failure resolving|Could not resolve|Some index files failed' "$attempt_log"; then
        apt_update_ok=1
        break
      fi
      echo "APT update returned warnings indicating stale/incomplete package indexes."
    else
      echo "APT metadata attempt $attempt failed or timed out."
    fi
    sleep 5
  done
  if ((apt_update_ok == 0)); then
    echo "APT metadata unavailable after bounded retries; network diagnostics follow."
    cat /etc/resolv.conf || true
    for host in azure.archive.ubuntu.com archive.ubuntu.com security.ubuntu.com; do
      echo "DNS probe: $host"
      timeout --foreground 10s getent ahosts "$host" || true
    done
    echo "Recent package setup log:"
    tail -n 120 "$log_file"
    exit 20
  fi

  install_ok=0
  for attempt in 1 2; do
    echo "APT install attempt $attempt/2 (bounded to 360 seconds): $*"
    attempt_log="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/protoos-apt-install-${attempt}.log"
    if timeout --foreground 360s sudo apt-get \
      -o Acquire::Retries=1 -o Acquire::http::Timeout=20 -o Acquire::https::Timeout=20 \
      install --yes --no-install-recommends "$@" 2>&1 | tee "$attempt_log" | tee -a "$log_file"; then
      install_ok=1
      break
    fi
    echo "APT install attempt $attempt failed or timed out."
    sleep 5
  done
  if ((install_ok == 0)); then
    echo "Pinned package installation failed after bounded retries."
    tail -n 120 "$log_file"
    exit 21
  fi
else
  echo "All requested packages are already available; skipped APT network access."
fi

for specification in "$@"; do
  package="${specification%%=*}"
  expected=""
  if [[ "$specification" == *=* ]]; then
    expected="${specification#*=}"
  fi
  installed="$(dpkg-query --show --showformat='${Version}' "$package")"
  if [[ -n "$expected" && "$installed" != "$expected" ]]; then
    echo "Pinned version mismatch for $package: expected $expected, found $installed" >&2
    exit 22
  fi
done

dpkg-query --show --showformat='${Package} ${Version}\n' "${package_names[@]}"
echo "Package setup log: $log_file"
